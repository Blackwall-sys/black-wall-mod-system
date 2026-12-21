//! Carregador de plugin NATIVO em Rust — 100% nosso, sem injetor de terceiro.
//!
//! Escaneia `<jogo>/red4ext/plugins/*.dylib`, faz `dlopen` e chama o entry
//! `bwms_plugin_main(*const BwmsApi) -> i32`. Um "mod em Rust" = um cdylib com esse
//! entry, dropado nessa pasta.
//!
//! Filosofia de segurança (pra NÃO afetar o Lua/jogo do usuário comum):
//!  - OPT-IN: se a pasta `plugins/` não existe ou está vazia, não faz NADA.
//!  - ISOLADO: dlopen/entry com guarda — plugin que falha/panica é logado e
//!    ignorado; o core (console/cheats/Lua) segue intacto.
//!
//! O plugin recebe um `*const BwmsApi` (vtable C-ABI, ver `api.rs`): `log` + hook de vtable
//! (motor de hook do BWMS) + reflection (`field_ptr`/`call_method`) + inline hook,
//! `register_native`, janela no terminal e o resto listado em `BWMS_PLUGIN_API` (campos novos só no FIM da
//! struct, `abi_version` cresce).

use crate::mods_do_usuario::api::BwmsApi;
use crate::GameBuild;
use super::{ModStatus, MotivoLocalizado};
use bwms_primitives::instalacao::classify::{incompatibilidade_de_plugin, plugin_de_framework, IncompatibilidadeDePlugin};
use std::ffi::{CStr, CString};
use std::os::raw::c_int;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use crate::macos::{dlerror, dlopen, dlsym};
const RTLD_NOW: c_int = 2;

/// Versão da ABI passada pro plugin (cresce quando a struct `BwmsApi` crescer).
/// v4: + register_native_argful (nativa COM ARGS) + fire_event (emitir evento do CallbackSystem).
/// v5: + prop_get_f32/prop_set_f32/prop_get_i32 (Reflection tipada por nome, sem ponteiro cru).
/// v6: + call_method_args (call de método COM ARGS tipados, parity com o callf interno).
/// v7: + register_method (método novo numa classe EXISTENTE, @addMethod-style — até aqui só
/// register_native/função-global era exposto).
/// v8: + tweakdb_get_flat/tweakdb_set_flat/tweakdb_clone_record (TweakDB — expõe SetFlat escalar
/// + clone-com-herança, já provados internamente, como API C-ABI pra plugins/mods de 3os).
/// v9: + log_level (logger por-nível) + semver_satisfies (comparação de versão). O resto do gap (`PluginInfo` via `bwms_plugin_query`, entry OPCIONAL
/// e ADITIVO — não muda `BwmsApi`/`abi_version`) fechado logo abaixo, mesma versão v9.
/// v10: + register_draw_callback/janela_abrir/janela_texto/janela_fechar — plugin desenha a
/// PRÓPRIA janela no terminal, sem linkar nada. Callback chamado 1x/quadro com o terminal BWMS
/// aberto (`overlay::desenhar_terminal`); os slots `janela_*` abrem, escrevem e fecham a janela nos
/// widgets do terminal (`api::api_janela_*`).
/// v12: + add_game_state — callbacks de ciclo de vida (Running.OnEnter/Update/Exit + Shutdown.OnEnter)
/// mapeados nos sinais de presença do player já detectados.
/// v13: + `my_handle`/`inline_hook_owned`/`inline_detach`/`vtable_hook_owned`/`vtable_detach` —
/// handle de plugin e posse de hook. Cada plugin recebe uma CÓPIA
/// pessoal da API (`load_one` clona `BWMS_API` com um `my_handle` sequencial único) e as versões
/// `_owned`/`_detach` registram+checam o dono antes de desfazer: um plugin não derruba o hook de
/// outro. `inline_hook`/`inline_revert`/`trocar_slot_da_vtable`/`restaurar_slot_da_vtable` (sem
/// dono) seguem idênticos ao lado, pra compat.
/// v14: + `compare_semver_prerelease` (precedência SemVer 2.0 completa).
/// v15: + `launch_arg` — argumentos de lançamento do processo.
/// v16: + valor de campo de qualquer tipo pelo IType (`prop_type_name`, `prop_to_string`, `prop_get_string`, `prop_set_string`, `prop_copy`,
/// `prop_is_equal`) e genealogia e nome dos records de mod (`tweak_is_original`, `tweak_original_parent`,
/// `tweak_descendants`, `tweak_name`, `tweak_register_name`).
/// v17: + `class_create` e `class_add_property` — classe e propriedade nativas novas no carregamento do plugin, antes do bind; + `take_screenshot`.
pub const BWMS_PLUGIN_API: u32 = 17;
type PluginEntry = unsafe extern "C" fn(api: *const BwmsApi) -> i32;

/// Descarga do plugin — plugin recebe sinal ANTES do processo morrer.
/// Entry OPCIONAL `bwms_plugin_unload() -> Void`: se exportada, o handle+ponteiro são persistidos
/// aqui e `unload_all_plugins()` (chamada de `selfboot::exit_replacement`, ANTES do exit syscall —
/// motor ainda intacto, mesmo timing de `Session/End`/`BwmsOnGameShutdown`) invoca cada um, isolado
/// (`catch_unwind` por plugin, mesma filosofia de `load_one`). Plugins sem essa export carregam e rodam igual
/// (checagem `is_null` antes de registrar).
type PluginUnload = unsafe extern "C" fn();
static PLUGIN_UNLOAD_FNS: std::sync::Mutex<Vec<(String, PluginUnload)>> = std::sync::Mutex::new(Vec::new());

/// Chamado 1x de `exit_replacement`, ANTES do exit syscall. Isolado por plugin (um `unload` que
/// panica não impede os outros nem a saída limpa, que é o objetivo #1 daquele hook).
pub fn unload_all_plugins() {
    let fns = match PLUGIN_UNLOAD_FNS.lock() {
        Ok(g) => g.clone(),
        Err(_) => return,
    };
    for (name, f) in fns {
        let ok = std::panic::catch_unwind(|| unsafe { f() }).is_ok();
        crate::log_dev!("[plugins] '{name}' bwms_plugin_unload() -> {}", if ok { "OK" } else { "panic (isolado)" });
    }
}

/// Descrição do plugin (nome/autor/versão), preenchida pelo PRÓPRIO plugin via
/// `bwms_plugin_query` (OPCIONAL — a parte "PluginInfo" que faltava do v9). Buffers de tamanho fixo (não C-string
/// alocada) — evita qualquer questão de ownership/free cruzando a fronteira do ABI; o
/// plugin escreve os bytes UTF-8 + `\0` final, o loader lê até o primeiro `\0`.
///
/// `runtime` (PENDENCIAS-UNIFICADAS.md,
/// 2026-08-09): versão do JOGO que o plugin foi escrito pra suportar (`[major,minor,build,
/// revision]`) — campo NOVO no FIM da struct (aditivo,
/// mesma convenção já usada em `BwmsApi`/`abi_version`). `[0,0,0,0]` = não declarado (plugins
/// v9-anteriores continuam carregando idêntico, `PluginInfo::zeroed()` já garante isso antes
/// da `query()` escrever só os campos que conhece). Comparação via `compare_file_ver`, log
/// de AVISO em divergência — nunca bloqueia o carregamento (mesma filosofia "isolado" de todo
/// o mecanismo de `PluginInfo`, um mismatch de versão declarada não é motivo suficiente pra
/// negar a um usuário um plugin que pode funcionar mesmo assim).
#[repr(C)]
pub struct PluginInfo {
    pub name: [u8; 64],
    pub author: [u8; 64],
    pub version: [u8; 32],
    pub runtime: [u32; 4],
}

fn versao_do_jogo(build: GameBuild) -> Option<[u32; 4]> {
    match build {
        GameBuild::Steam | GameBuild::Gog => Some([2, 5, 0, 0]),
        GameBuild::Steam251 => Some([2, 5, 1, 0]),
        GameBuild::Unknown => None,
    }
}

/// `compare_file_ver(lhs,rhs) -> int32`: comparação lexicográfica major→minor→build→revision.
/// -1 = lhs < rhs, 0 = igual, 1 = lhs > rhs (convenção padrão de comparador 3-way).
fn compare_file_ver(lhs: [u32; 4], rhs: [u32; 4]) -> i32 {
    for i in 0..4 {
        if lhs[i] < rhs[i] {
            return -1;
        }
        if lhs[i] > rhs[i] {
            return 1;
        }
    }
    0
}

impl PluginInfo {
    fn zeroed() -> Self {
        PluginInfo { name: [0; 64], author: [0; 64], version: [0; 32], runtime: [0; 4] }
    }
    fn field_str(buf: &[u8]) -> String {
        let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
        String::from_utf8_lossy(&buf[..end]).into_owned()
    }
}

/// Entry OPCIONAL: se o plugin exportar `bwms_plugin_query`, o loader chama ANTES de
/// `bwms_plugin_main`, preenchendo `info` — puramente informativo (log), não bloqueia o
/// carregamento se ausente ou se devolver false. Plugins v3-v9 SEM essa export continuam
/// carregando exatamente igual (checagem `is_null` antes de chamar).
type PluginQuery = unsafe extern "C" fn(info: *mut PluginInfo) -> bool;

/// `.dylib`s já carregados: a carga (`pipeline::carregar_plugins`) roda antes da validação de classes, no bind dos scripts (pra native de
/// plugin existir quando o `.reds` dela é ligado) e no 1º tick; cada chamada só pega o que ainda não veio.
static CARREGADOS: std::sync::Mutex<Vec<std::path::PathBuf>> = std::sync::Mutex::new(Vec::new());

pub(crate) struct EstadoDePlugin {
    pub(super) caminho: PathBuf,
    pub(super) luz: ModStatus,
    pub(super) motivos: Vec<MotivoLocalizado>,
}

fn estado_incompativel(dir: &Path, caminho: &Path) -> Option<EstadoDePlugin> {
    let relativo = caminho.strip_prefix(dir).unwrap_or(caminho);
    let contexto = format!("red4ext/plugins/{}", relativo.display());
    let (luz, motivo) = match incompatibilidade_de_plugin(caminho)? {
        IncompatibilidadeDePlugin::Intel => (ModStatus::Error, [
            "O plugin é para Intel (x86_64). Esta versão do jogo requer arm64 para Apple Silicon.",
            "This plugin targets Intel (x86_64). This game build requires arm64 for Apple Silicon.",
            "此插件面向 Intel（x86_64）。此游戏版本需要适用于 Apple 芯片的 arm64 插件。",
        ]),
        IncompatibilidadeDePlugin::Red4ext => (ModStatus::Warning, [
            "O plugin usa a API nativa do RED4ext e ficou desativado no BWMS. Para mods compatíveis, abra Configurações de mods no menu do jogo.",
            "This plugin uses the native RED4ext API and was left inactive in BWMS. For compatible mods, open Mod Settings from the game menu.",
            "此插件使用 RED4ext 原生接口，BWMS 未启用此插件。请在游戏菜单的“模组设置”中配置兼容的模组。",
        ]),
    };
    Some(EstadoDePlugin { caminho: caminho.to_path_buf(), luz, motivos: vec![MotivoLocalizado::com_contexto(&contexto, motivo)] })
}

fn registrar_caminho(caminho: &Path) -> bool {
    match CARREGADOS.lock() {
        Ok(mut c) if !c.iter().any(|p| p == caminho) => {
            c.push(caminho.to_owned());
            true
        }
        _ => false,
    }
}

/// No primeiro nível ficam os plugins carregáveis pelo BWMS. As subpastas de
/// outras instalações entram na inspeção para explicar o estado ao usuário.
fn caminhos_dos_plugins(dir: &Path) -> Vec<(PathBuf, bool)> {
    let mut caminhos = Vec::new();
    for entrada in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let caminho = entrada.path();
        if entrada.file_type().is_ok_and(|tipo| tipo.is_dir()) {
            caminhos.extend(std::fs::read_dir(caminho).into_iter().flatten().flatten()
                .filter(|arquivo| arquivo.file_type().is_ok_and(|tipo| tipo.is_file()))
                .map(|arquivo| arquivo.path())
                .filter(|caminho| caminho.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("dylib")))
                .map(|caminho| (caminho, false)));
        } else if caminho.extension().is_some_and(|ext| ext == "dylib") {
            caminhos.push((caminho, true));
        }
    }
    caminhos.retain(|(caminho, _)| !plugin_de_framework(caminho));
    caminhos
}

pub(super) fn plugins_incompativeis(dir: &Path) -> Vec<EstadoDePlugin> {
    caminhos_dos_plugins(dir).into_iter().filter_map(|(caminho, _)| estado_incompativel(dir, &caminho)).collect()
}

/// Carrega os plugins Rust (.dylib) da pasta que ainda não estão em `CARREGADOS`.
pub fn load_plugins(dir: &Path) {
    let mut estados = Vec::new();
    let mut n = 0;
    for (caminho, principal) in caminhos_dos_plugins(dir) {
        if principal && !registrar_caminho(&caminho) {
            continue;
        }
        if let Some(estado) = estado_incompativel(dir, &caminho) {
            if principal || registrar_caminho(&caminho) {
                estados.push(estado);
            }
        } else if principal {
            let (luz, motivos) = load_one(&caminho);
            n += usize::from(luz != ModStatus::Error);
            estados.push(EstadoDePlugin { caminho, luz, motivos });
        }
    }
    if n > 0 {
        crate::log_dev!("[plugins] {n} plugin(s) Rust carregado(s) de {}", dir.display());
    }
    if !estados.is_empty() {
        super::pasta_mods::publicar_plugins(estados);
    }
}

fn load_one(path: &Path) -> (ModStatus, Vec<MotivoLocalizado>) {
    let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("?").to_string();
    let cpath = match CString::new(path.as_os_str().as_bytes()) {
        Ok(c) => c,
        Err(_) => return (ModStatus::Error, vec![MotivoLocalizado::bilingue([
            "O caminho do plugin é inválido.".into(), "The plugin path is invalid.".into(), "插件路径无效。".into(),
        ])]),
    };
    // ISOLADO: qualquer falha/panic aqui é contida — o core não cai.
    let result = std::panic::catch_unwind(|| unsafe {
        let h = dlopen(cpath.as_ptr(), RTLD_NOW);
        if h.is_null() {
            let e = dlerror();
            let msg = if e.is_null() {
                "erro desconhecido".to_string()
            } else {
                CStr::from_ptr(e).to_string_lossy().into_owned()
            };
            crate::log_dev!("[plugins] dlopen falhou em '{name}': {msg}");
            return Err(msg);
        }
        // Query OPCIONAL (PluginInfo — nome/autor/versão), só log, nunca bloqueia o carregamento.
        let qsym = CString::new("bwms_plugin_query").unwrap();
        let qp = dlsym(h, qsym.as_ptr());
        let mut runtime = None;
        if !qp.is_null() {
            let query: PluginQuery = std::mem::transmute(qp);
            let mut info = PluginInfo::zeroed();
            if query(&mut info) {
                crate::log_dev!(
                    "[plugins] '{name}' info: nome='{}' autor='{}' versao='{}'",
                    PluginInfo::field_str(&info.name),
                    PluginInfo::field_str(&info.author),
                    PluginInfo::field_str(&info.version),
                );
                if let Some(atual) = versao_do_jogo(crate::game_build()) {
                    if info.runtime != [0, 0, 0, 0] && compare_file_ver(info.runtime, atual) != 0 {
                        runtime = Some((info.runtime, atual));
                        crate::log_dev!(
                            "[plugins] '{name}' AVISO: declara suportar o jogo v{}.{}.{}.{} — BWMS roda contra v{}.{}.{}.{} (não bloqueado, só avisado)",
                            info.runtime[0], info.runtime[1], info.runtime[2], info.runtime[3],
                            atual[0], atual[1], atual[2], atual[3],
                        );
                    }
                }
            }
        }
        // `bwms_plugin_unload` OPCIONAL — resolvido/persistido AQUI (não só localmente) pra
        // `unload_all_plugins()` conseguir chamar depois, no exit real.
        let usym = CString::new("bwms_plugin_unload").unwrap();
        let up = dlsym(h, usym.as_ptr());
        if !up.is_null() {
            let unload: PluginUnload = std::mem::transmute(up);
            if let Ok(mut fns) = PLUGIN_UNLOAD_FNS.lock() {
                fns.push((name.clone(), unload));
            }
            crate::log_dev!("[plugins] '{name}' exporta 'bwms_plugin_unload' — registrado pro exit real");
        }
        let sym = CString::new("bwms_plugin_main").unwrap();
        let p = dlsym(h, sym.as_ptr());
        if p.is_null() {
            crate::log_dev!("[plugins] '{name}' carregado (sem entry 'bwms_plugin_main')");
            return Ok((0, runtime));
        }
        let entry: PluginEntry = std::mem::transmute(p);
        // Posse de hook: cada plugin recebe uma CÓPIA PESSOAL da API,
        // idêntica em tudo exceto `my_handle` (sequencial, único) — a peça que faltava pra
        // `inline_hook_owned`/`vtable_hook_owned` saberem de quem é cada hook instalado, e
        // `inline_detach`/`vtable_detach` recusarem um plugin tentando soltar o hook de outro.
        // `Box::leak`: vive o processo inteiro (mesmo espírito de `BWMS_API` — ponteiro sempre
        // válido, mesmo se o plugin guardá-lo além desta chamada síncrona).
        let handle = crate::mods_do_usuario::api::next_plugin_handle();
        let my_api: &'static crate::mods_do_usuario::api::BwmsApi =
            Box::leak(Box::new(crate::mods_do_usuario::api::BwmsApi { my_handle: handle, ..crate::mods_do_usuario::api::BWMS_API }));
        // `PENDENCIAS-UNIFICADAS.md`: janela de registro restrita ao load —
        // as funções de registro do BwmsApi (register_native/register_method/
        // register_native_argful/add_game_state/register_draw_callback) só aceitam chamadas
        // DENTRO desta chamada síncrona. RAII (não par manual abre/fecha): fecha na saída do
        // escopo mesmo se `entry()` panicar (o panic é pego pelo `catch_unwind` de fora, mas o
        // Drop já rodou durante o desenrolamento — a janela nunca fica presa aberta).
        let _window = crate::mods_do_usuario::api::open_registration_window();
        let rc = entry(my_api);
        crate::log_dev!("[plugins] '{name}' bwms_plugin_main(BwmsApi, handle={handle}) -> {rc}");
        Ok((rc, runtime))
    });
    match result {
        Ok(Ok((rc, runtime))) => {
            let mut motivos = Vec::new();
            if rc != 0 {
                motivos.push(MotivoLocalizado::bilingue([
                    format!("bwms_plugin_main retornou o código {rc}."),
                    format!("bwms_plugin_main returned code {rc}."),
                    format!("bwms_plugin_main 返回了代码 {rc}。"),
                ]));
            }
            if let Some(([a, b, c, d], [x, y, z, w])) = runtime {
                motivos.push(MotivoLocalizado::bilingue([
                    format!("O plugin declara o jogo {a}.{b}.{c}.{d}. O jogo atual é {x}.{y}.{z}.{w}."),
                    format!("The plugin declares game version {a}.{b}.{c}.{d}. The current game is {x}.{y}.{z}.{w}."),
                    format!("此插件声明支持游戏版本 {a}.{b}.{c}.{d}，当前游戏版本为 {x}.{y}.{z}.{w}。"),
                ]));
            }
            (if motivos.is_empty() { ModStatus::Ok } else { ModStatus::Warning }, motivos)
        }
        Ok(Err(msg)) => {
            let msg = msg.split_whitespace().collect::<Vec<_>>().join(" ");
            (ModStatus::Error, vec![MotivoLocalizado::com_contexto("dlopen", [
                &format!("Não foi possível carregar o plugin. {msg}"),
                &format!("Could not load the plugin. {msg}"),
                &format!("无法加载插件。{msg}"),
            ])])
        }
        Err(_) => {
            crate::log_dev!("[plugins] '{name}' PANIC no carregamento (isolado — core ok)");
            (ModStatus::Error, vec![MotivoLocalizado::bilingue([
                "Falha interna durante a inicialização do plugin.".into(),
                "Internal error during plugin initialization.".into(),
                "插件初始化期间发生内部错误。".into(),
            ])])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{compare_file_ver, PluginInfo};

    #[test]
    fn versao_do_plugin_usa_a_build_identificada() {
        use super::{versao_do_jogo, GameBuild};
        assert_eq!(versao_do_jogo(GameBuild::Steam251), Some([2, 5, 1, 0]));
        assert_eq!(versao_do_jogo(GameBuild::Steam), Some([2, 5, 0, 0]));
        assert_eq!(versao_do_jogo(GameBuild::Gog), Some([2, 5, 0, 0]));
        assert_eq!(versao_do_jogo(GameBuild::Unknown), None);
    }

    #[test]
    #[ignore = "requer o ModMenu.dylib da distribuição oficial do RED4ext para macOS"]
    fn modmenu_em_subpasta_e_na_raiz_aparece_com_aviso() {
        use super::{load_plugins, ModStatus};
        use bwms_primitives::instalacao::classify::usa_abi_red4ext;
        use crate::localizacao::IdiomaDaInterface;
        use crate::mods_do_usuario::lista_dos_mods::com_a_lista;
        use crate::scripts::carregador::{barrados, binarios, ModDeScripts};
        use std::path::PathBuf;

        let binario = PathBuf::from(std::env::var_os("BWMS_PROVA_MODMENU").expect("informe o dylib oficial"));
        assert_eq!(usa_abi_red4ext(&binario), Some(true));
        let jogo = std::env::temp_dir().join(format!("bwms-prova-modmenu-{}", std::process::id()));
        let dir = jogo.join("red4ext/plugins");
        let subpasta = dir.join("ModMenu");
        std::fs::create_dir_all(&subpasta).expect("criar instalação isolada");
        let encontrados = [dir.join("renomeado.dylib"), subpasta.join("ModMenu.dylib")];
        for caminho in &encontrados {
            std::fs::copy(&binario, caminho).expect("copiar plugin da fixture");
        }
        let red4 = jogo.join("red4ext");
        std::fs::write(red4.join("libcp77_console.dylib"), b"BWMS da prova").expect("criar runtime da fixture");
        let reds = jogo.join("dependente.reds");
        std::fs::write(&reds, "native func ModMenu_GetModCount() -> Int32\n").expect("escrever consumidor");
        let mod_dependente = ModDeScripts { raiz: jogo.clone(), reds: vec![reds] };
        let disponiveis = binarios(&red4);
        let sem_registro = barrados(&[mod_dependente], &disponiveis).expect("conferir natives do consumidor");
        assert_eq!(sem_registro.first().map(|m| m.nomes.as_slice()), Some(["ModMenu_GetModCount".to_owned()].as_slice()));

        load_plugins(&dir);
        load_plugins(&dir);
        com_a_lista(|lista| {
            for caminho in &encontrados {
                let indices: Vec<_> = lista.pastas.iter().enumerate().filter_map(|(i, p)| (p == caminho).then_some(i)).collect();
                assert_eq!(indices.len(), 1);
                let i = indices[0];
                assert_eq!(lista.luzes[i], ModStatus::Warning);
                assert!(lista.indices_mais_novos(true).contains(&i));
                let detalhe = &lista.motivos[i];
                for (idioma, trecho) in [
                    (IdiomaDaInterface::Portugues, "usa a API nativa do RED4ext"),
                    (IdiomaDaInterface::Ingles, "uses the native RED4ext API"),
                    (IdiomaDaInterface::ChinesSimplificado, "使用 RED4ext 原生接口"),
                ] {
                    assert!(lista.motivo_no_idioma(detalhe, idioma).contains(trecho));
                }
                assert!(detalhe.contains(&format!("red4ext/plugins/{}", caminho.strip_prefix(&dir).unwrap().display())));
                eprintln!("{}", lista.motivo_no_idioma(detalhe, IdiomaDaInterface::Portugues));
            }
        });
        std::fs::remove_dir_all(jogo).expect("limpar instalação isolada");
    }

    #[test]
    fn erro_real_de_dlopen_aparece_na_lista_de_problemas() {
        use super::{load_one, EstadoDePlugin, ModStatus};
        use crate::localizacao::IdiomaDaInterface;
        use crate::mods_do_usuario::{lista_dos_mods::montar, mod_io::ModsDoModIo, pasta_mods::{Caminho, CorDoMod, EstadosDosMods}};

        let jogo = std::env::temp_dir().join(format!("bwms-plugin-da-lista-{}", std::process::id()));
        let caminho = jogo.join("red4ext/plugins/Quebrado.dylib");
        std::fs::create_dir_all(caminho.parent().expect("pasta do plugin")).expect("criar pasta");
        std::fs::write(&caminho, b"nenhum Mach-O aqui").expect("criar plugin inválido");
        let (luz, motivos) = load_one(&caminho);
        let mut outros = EstadosDosMods::default();
        outros.marcar(&caminho, CorDoMod::Amarelo, "O script que acompanha o plugin pede atenção.");
        let plugins = [
            EstadoDePlugin { caminho: caminho.clone(), luz, motivos },
            EstadoDePlugin { caminho: caminho.with_file_name("Funciona.dylib"), luz: ModStatus::Ok, motivos: Vec::new() },
        ];
        let mut lista = montar(Some(&jogo.join("Mods")), &outros, &ModsDoModIo::vazio(), &[], &plugins);
        assert_eq!(lista.caminhos, [Caminho::Plugin; 2]);
        assert_eq!(lista.nomes, ["Quebrado.dylib", "Funciona.dylib"]);
        assert_eq!(lista.contagem, [1, 0, 1, 0]);
        assert_eq!(lista.grupos[3].indices_da_visao(true), [0]);
        assert_eq!(lista.indices_mais_novos(true), [0]);
        let mut linhas = lista.motivos[0].lines();
        let erro = linhas.next().expect("erro de carregamento");
        assert!(lista.motivo_no_idioma(erro, IdiomaDaInterface::Ingles).starts_with("dlopen: Could not load the plugin."));
        assert!(lista.motivo_no_idioma(erro, IdiomaDaInterface::ChinesSimplificado).starts_with("dlopen: 无法加载插件。"));
        assert_eq!(linhas.next(), Some("O script que acompanha o plugin pede atenção."));
        lista.preparar_cabecalho(IdiomaDaInterface::Portugues);
        assert_eq!(lista.grupos[3].titulo, "Plugins nativos: 2 mod(s)");
        assert_eq!(lista.cabecalho, "Mods no jogo: 2 (Mods/ 0, mod.io 0, plugins 2)");
        std::fs::remove_dir_all(jogo).expect("limpar pasta de teste");
    }

    #[test]
    fn compare_file_ver_igual() {
        assert_eq!(compare_file_ver([2, 31, 0, 0], [2, 31, 0, 0]), 0);
    }

    #[test]
    fn compare_file_ver_menor_no_minor() {
        assert_eq!(compare_file_ver([2, 30, 9, 9], [2, 31, 0, 0]), -1);
    }

    #[test]
    fn compare_file_ver_maior_no_major() {
        assert_eq!(compare_file_ver([3, 0, 0, 0], [2, 31, 0, 0]), 1);
    }

    #[test]
    fn compare_file_ver_desempata_por_build_depois_revision() {
        assert_eq!(compare_file_ver([2, 31, 1, 0], [2, 31, 0, 5]), 1);
        assert_eq!(compare_file_ver([2, 31, 0, 4], [2, 31, 0, 5]), -1);
    }

    #[test]
    fn field_str_para_no_primeiro_nulo() {
        let mut buf = [0u8; 64];
        buf[..11].copy_from_slice(b"example-mod");
        assert_eq!(PluginInfo::field_str(&buf), "example-mod");
    }

    #[test]
    fn field_str_buffer_vazio() {
        let buf = [0u8; 32];
        assert_eq!(PluginInfo::field_str(&buf), "");
    }

    #[test]
    fn field_str_buffer_totalmente_cheio_sem_nulo() {
        // pior caso: string preenche o buffer inteiro, sem terminador — não deve travar/panicar.
        let buf = [b'x'; 16];
        assert_eq!(PluginInfo::field_str(&buf), "x".repeat(16));
    }
}
