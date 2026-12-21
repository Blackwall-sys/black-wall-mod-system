//! Mods do usuário: achar, carregar, versão e log dos mods instalados, API de plugin e compatibilidade de script.

#![allow(dead_code)]

pub(crate) mod log_de_mod;

pub(crate) mod api;

pub(crate) mod plugins;

pub(crate) mod pipeline;

pub(crate) mod pasta_mods;

pub(crate) mod guarda_roupa;

pub(crate) mod mod_io;

pub(crate) mod lista_dos_mods;

pub(crate) mod pasta_nativa;

pub(crate) mod trocas_de_cabelo;


use crate::dylib_dir;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::ffi::c_void;
use crate::rtti::{self};
use crate::register::*;

pub(crate) type TraducoesDosMotivos = std::collections::BTreeMap<String, [String; 3]>;

/// A mensagem do relatório e as três versões que a aba Mods usa.
#[derive(Clone)]
pub(crate) struct MotivoLocalizado {
    pub(crate) original: String,
    pub(crate) interface: [String; 3],
}

impl MotivoLocalizado {
    pub(crate) fn novo(original: String, interface: [String; 3]) -> Self {
        Self { original, interface }
    }

    pub(crate) fn bilingue(interface: [String; 3]) -> Self {
        let original = format!("{} / {}", interface[0], interface[1]);
        Self { original, interface }
    }

    pub(crate) fn com_contexto(contexto: &str, [pt, en, zh]: [&str; 3]) -> Self {
        Self::novo(format!("{contexto}: {pt} / {en}"), [pt, en, zh].map(|texto| format!("{contexto}: {texto}")))
    }
}

/// Os plugues de framework que o BWMS atende pela porta `<classe>.Version()`/`<classe>.Require(v)`, cada um com a versão
/// contra a qual o catálogo dele fechou. `Version()` devolve a versão do
/// BWMS, que é quem responde; `Require(v)` aceita v ≤ a versão coberta, e acima disso o mod pede mais do que o BWMS cobre e o
/// BWMS precisa ser atualizado (decisão do dono de 2026-10-03, `proofs/20261003-refino-r33-plugues-respondem-pelo-bwms.log`).
/// TweakXL 1.12.2 tem as mesmas árvores `src/App`, `scripts` e `data` que 1.12.0. A ponte resolve os endereços e tipos pelo motor do Mac.
/// A cobertura 1.12.0 inclui os flats da 2.5, o hash do tipo de record e o mapa de herança (`red4ext/bwms-heranca.yaml`).
/// `PLUGUE_VERSAO` 1.21.1 e `PLUGUE_RECURSOS` 1.28.1 pelo delta
/// dos commits até elas, provado nas lanes H, I e G de 2026-10-27/28 (`proofs/20261028-lane-I-*`, `proofs/20261028-lane-G-2-*`).
pub(crate) const VERSOES_COBERTAS: [(&str, &str); 3] = [("Codeware", "1.21.1"), ("ArchiveXL", "1.28.6"), ("TweakXL", "1.12.2")];

/// A chave de cada plugue em `VERSOES_COBERTAS`. O registro da fachada a passa para `tramp_version`/`tramp_require`, porque o
/// handler de native recebe só o frame e não sabe de qual classe foi chamado.
pub(crate) const PLUGUE_VERSAO: usize = 0;
pub(crate) const PLUGUE_RECURSOS: usize = 1;
pub(crate) const PLUGUE_TWEAKS: usize = 2;

/// Resposta do `Require`: a versão coberta alcança a pedida pela precedência SemVer 2.0 completa (`api::semver_precedence`).
pub(crate) fn cobertura_atende(coberta: &str, pedida: &str) -> bool {
    crate::mods_do_usuario::api::semver_precedence(coberta, pedida) != std::cmp::Ordering::Less
}

/// `<classe>.Version() -> String` do plugue `PLUGUE`: a versão do BWMS.
pub(crate) unsafe extern "C" fn tramp_version<const PLUGUE: usize>(_c: *mut c_void, _f: *mut c_void, out: *mut c_void, _rt: i64) {
    // `const`: uma chave fora da tabela para o build (E0080 na monomorfização; o `cargo check` não pega), em vez de virar
    // pânico dentro de um handler `extern "C"`.
    let (classe, _) = const { VERSOES_COBERTAS[PLUGUE] };
    crate::log_dev!("[reg] >>> {classe}.Version chamado");
    if !out.is_null() {
        std::ptr::write_bytes(out as *mut u8, 0, 0x20);
        rtti::red_string_write_inline(out as *mut u8, crate::BWMS_VERSION);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct OrigemDaChamada {
    arquivo: u32,
    linha: u32,
    funcao: u64,
}

type RequisitoRecusado = (&'static str, String, &'static str, Option<OrigemDaChamada>);

static REQUISITOS_RECUSADOS: Mutex<BTreeSet<RequisitoRecusado>> = Mutex::new(BTreeSet::new());
static REQUISITOS_MUDARAM: AtomicBool = AtomicBool::new(false);
static PUBLICANDO_REQUISITOS: AtomicBool = AtomicBool::new(false);

fn guardar_requisito_recusado(recusas: &mut BTreeSet<RequisitoRecusado>, classe: &'static str, pedida: &str, coberta: &'static str, origem: Option<OrigemDaChamada>) -> bool {
    // Require recebe uma string do mod. O relatório usa apenas texto que cabe em uma linha e parece uma versão.
    if recusas.len() >= 64 || pedida.is_empty() || pedida.len() > 96
        || !pedida.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'+'))
    {
        return false;
    }
    recusas.insert((classe, pedida.into(), coberta, origem))
}

fn motivo_do_requisito((classe, pedida, coberta, _): &RequisitoRecusado) -> MotivoLocalizado {
    MotivoLocalizado::bilingue([
        format!("{classe} {pedida} foi solicitado por um script. Cobertura do BWMS: {coberta}."),
        format!("A script requested {classe} {pedida}. BWMS covers {coberta}."),
        format!("脚本要求 {classe} {pedida}。BWMS 支持至 {coberta}。"),
    ])
}

unsafe fn origem_da_chamada(frame: *mut c_void) -> Option<OrigemDaChamada> {
    // A chamada nativa recebe o frame do script que executa Require. O pai é quem
    // chamou esse script (por exemplo, o menu que abriu o guarda-roupa).
    if frame.is_null() { return None; }
    let funcao = crate::memoria::read_u64((frame as usize).checked_add(0x08)?)? as usize;
    if funcao == 0 { return None; }
    // CBaseFunction: nome completo no RTTI e ID/linha de origem copiados pelo carregador da 2.5.
    let nome = crate::memoria::read_u64(funcao.checked_add(0x08)?)?;
    let fonte = crate::memoria::read_u64(funcao.checked_add(0x78)?)?;
    let arquivo = fonte as u32;
    let linha = (fonte >> 32) as u32;
    (nome != 0 && arquivo >= 0xcafe_babe && linha > 0).then_some(OrigemDaChamada { arquivo, linha, funcao: nome })
}

fn nome_no_motor(blob: &crate::scripts::blob::Blob, indice: usize) -> Option<u64> {
    // No RTTI, só o método estático leva o prefixo Classe::. A função global não tem pai.
    let d = blob.defs.get(indice)?;
    if blob.funcao(indice).ok()?.estatica() {
        Some(crate::cname::cname(&blob.nome_da_funcao(indice)?))
    } else {
        Some(crate::cname::cname(blob.nome(d.nome)))
    }
}

fn localizar_origens(
    blob: &crate::scripts::blob::Blob,
    procuradas: &BTreeSet<OrigemDaChamada>,
    fontes_adaptadas: &BTreeMap<PathBuf, PathBuf>,
) -> BTreeMap<OrigemDaChamada, PathBuf> {
    let mut achadas = BTreeMap::new();
    let mut ambiguas = BTreeSet::new();
    for (indice, d) in blob.defs.iter().enumerate() {
        let Some((arquivo, linha, caminho)) = blob.origem_da_funcao(d) else { continue };
        if !procuradas.iter().any(|p| p.arquivo == arquivo && p.linha == linha) { continue; }
        let Some(funcao) = nome_no_motor(blob, indice) else { continue };
        let origem = OrigemDaChamada { arquivo, linha, funcao };
        if procuradas.contains(&origem) {
            let caminho = PathBuf::from(caminho.replace('\\', "/"));
            let caminho = fontes_adaptadas.get(&caminho).cloned().unwrap_or(caminho);
            if achadas.insert(origem, caminho.clone()).is_some_and(|outro| outro != caminho) {
                ambiguas.insert(origem);
            }
        }
    }
    achadas.retain(|origem, _| !ambiguas.contains(origem));
    achadas
}

pub(crate) fn publicar_requisitos_tick() {
    if !REQUISITOS_MUDARAM.load(Ordering::Acquire) || PUBLICANDO_REQUISITOS.swap(true, Ordering::AcqRel) {
        return;
    }
    REQUISITOS_MUDARAM.store(false, Ordering::Release);
    if std::thread::Builder::new().name("bwms-dependencias".into()).spawn(|| {
        publicar_requisitos(true);
        PUBLICANDO_REQUISITOS.store(false, Ordering::Release);
    }).is_err() {
        publicar_requisitos(false);
        PUBLICANDO_REQUISITOS.store(false, Ordering::Release);
    }
}

fn publicar_requisitos(localizar: bool) {
    let recusas = match REQUISITOS_RECUSADOS.lock() {
        Ok(lidas) => lidas.clone(),
        Err(_) => return,
    };
    let procuradas: BTreeSet<_> = recusas.iter().filter_map(|r| r.3).collect();
    let origens = if !localizar || procuradas.is_empty() {
        Default::default()
    } else {
        crate::arquivos_do_jogo::game_dir_from_dylib().and_then(|jogo| {
            let jogo = PathBuf::from(jogo);
            let cache = jogo.join("r6/cache/final.redscripts");
            let fontes_adaptadas = crate::scripts::compilacao_no_lancamento::origens_das_fontes_adaptadas(&jogo, &cache);
            let blob = crate::scripts::blob::ler(&cache).ok()?;
            Some(localizar_origens(&blob, &procuradas, &fontes_adaptadas))
        }).unwrap_or_default()
    };
    pasta_mods::publicar_requisitos(recusas.iter().map(|r| {
        let fonte = r.3.and_then(|origem| origens.get(&origem).cloned());
        (fonte, motivo_do_requisito(r))
    }).collect());
}

/// `<classe>.Require(version: String) -> Bool` do plugue `PLUGUE`: lê o argumento por `read_params_consuming_with_strings` e
/// responde `cobertura_atende` contra a versão coberta. Sem argumento legível, a pedida é vazia e conta como 0.0.0.
pub(crate) unsafe extern "C" fn tramp_require<const PLUGUE: usize>(_c: *mut c_void, frame: *mut c_void, out: *mut c_void, _rt: i64) {
    let (classe, geral) = const { VERSOES_COBERTAS[PLUGUE] };
    let func = current_native_func();
    let (_args, strings) = rtti::read_params_consuming_with_strings(func, frame);
    let requested = strings.first().cloned().flatten().unwrap_or_default();
    if cobertura_atende(geral, &requested) {
        crate::log_dev!("[reg] >>> {classe}.Require('{requested}') vs nosso '{geral}' -> true");
        return write_bool_ret(out, true);
    }
    let origem = origem_da_chamada(frame);
    let coberta = guarda_roupa::cobertura_da_chamada(PLUGUE, &requested, origem);
    let ok = cobertura_atende(coberta, &requested);
    if !ok {
        if let Ok(mut recusas) = REQUISITOS_RECUSADOS.lock() {
            if guardar_requisito_recusado(&mut recusas, classe, &requested, coberta, origem) {
                REQUISITOS_MUDARAM.store(true, Ordering::Release);
            }
        }
    }
    crate::veredito_dev!("[reg] {classe}.Require('{requested}') cobertura='{coberta}' origem={origem:?} -> {ok}");
    write_bool_ret(out, ok);
}

pub(crate) unsafe extern "C" fn tramp_print(_c: *mut c_void, frame: *mut c_void, _out: *mut c_void, _rt: i64) {
    let func = current_native_func();
    let (_args, strings) = rtti::read_params_consuming_with_strings(func, frame);
    let text = strings.first().cloned().flatten().unwrap_or_default();
    crate::mods_do_usuario::log_de_mod::gravar("DEBUG", &text);
}

pub(crate) unsafe extern "C" fn tramp_modlog(_c: *mut c_void, frame: *mut c_void, _out: *mut c_void, _rt: i64) {
    let func = current_native_func();
    let (args, strings) = rtti::read_params_consuming_with_strings(func, frame);
    let mod_hash = args.first().map(|(v, _)| *v).unwrap_or(0);
    let mod_name = crate::cname::resolve_cname(mod_hash);
    let text = strings.get(1).cloned().flatten().unwrap_or_default();
    crate::mods_do_usuario::log_de_mod::gravar(&mod_name, &text);
}


/// A luz de um mod no selo do canto, na aba Mods e no relatório: verde entrou inteiro, amarelo entrou em parte, vermelho não funciona, cinza
/// fora do jogo (plugin inativo, mod do mod.io desligado no menu ou sem estado legível). O discriminante é a posição na tupla de `mod_counts` e a da cor no selo (`inicio::splash::CORES_DAS_LUZES`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ModStatus {
    Ok = 0,
    Warning = 1,
    Error = 2,
    Inactive = 3,
}

impl ModStatus {
    /// O nome da luz no relatório, em PT-BR e inglês.
    pub(crate) fn nome_da_luz(self) -> &'static str {
        match self {
            ModStatus::Ok => "verde / green",
            ModStatus::Warning => "amarelo / yellow (entrou em parte / partly loaded)",
            ModStatus::Error => "vermelho / red (não funciona / does not work)",
            ModStatus::Inactive => "cinza / gray (fora do jogo / not loaded)",
        }
    }
}

impl From<pasta_mods::CorDoMod> for ModStatus {
    fn from(c: pasta_mods::CorDoMod) -> Self {
        match c {
            pasta_mods::CorDoMod::Verde => ModStatus::Ok,
            pasta_mods::CorDoMod::Amarelo => ModStatus::Warning,
            pasta_mods::CorDoMod::Vermelho => ModStatus::Error,
        }
    }
}

/// A mesma contagem da aba Mods, publicada em contadores atômicos para o selo.
pub(crate) fn mod_counts() -> (usize, usize, usize, usize) {
    let [ok, aviso, erro, inativo] = lista_dos_mods::contagem();
    (ok, aviso, erro, inativo)
}

/// Pasta de mods.
pub(crate) fn mods_dir() -> String {
    // 1) PORTÁVEL: <pasta da nossa dylib>/blackwall-mods (a dylib mora em <jogo>/red4ext/ ao lado
    //    de blackwall-mods/). Funciona em qualquer máquina. Se o subdir existir, usa direto; senão
    //    CONFIA na localização mesmo assim (a dylib SEMPRE carrega de red4ext/) — evita embutir um
    //    literal de path do jogo no binário (TRACELESS).
    if let Some(dir) = dylib_dir() {
        return format!("{dir}/blackwall-mods");
    }
    // 2) dladdr falhou (não deveria acontecer): caminho relativo ao cwd, sem embutir path do jogo.
    "red4ext/blackwall-mods".to_string()
}

#[cfg(test)]
mod testes_dos_plugues {
    use super::*;

    #[test]
    fn require_identifica_quem_pediu_e_nao_o_menu_que_abriu_o_mod() {
        let origem = OrigemDaChamada { arquivo: 0xcafe_bb17, linha: 8, funcao: 4_314_827_443_357_513_934 };
        let mut script = [0u64; 16];
        script[1] = origem.funcao;
        script[15] = u64::from(origem.arquivo) | (u64::from(origem.linha) << 32);
        let mut menu = [0u64; 16];
        menu[1] = 99;
        menu[15] = 0xcafe_bb18 | (41 << 32);
        let mut pai = [0u64; 16];
        pai[1] = menu.as_ptr() as u64;
        let mut frame = [0u64; 16];
        frame[1] = script.as_ptr() as u64;
        frame[9] = pai.as_ptr() as u64;
        unsafe {
            assert_eq!(origem_da_chamada(frame.as_mut_ptr().cast()), Some(origem));
            frame[1] = 0;
            assert_eq!(origem_da_chamada(frame.as_mut_ptr().cast()), None);
            assert_eq!(origem_da_chamada(std::ptr::null_mut()), None);
        }
        std::hint::black_box((&script, &menu, &pai));
    }

    #[test]
    fn chave_de_cada_plugue_aponta_a_classe_e_a_versao_decididas() {
        assert_eq!(VERSOES_COBERTAS[PLUGUE_VERSAO], ("Codeware", "1.21.1"));
        assert_eq!(VERSOES_COBERTAS[PLUGUE_RECURSOS], ("ArchiveXL", "1.28.6"));
        assert_eq!(VERSOES_COBERTAS[PLUGUE_TWEAKS], ("TweakXL", "1.12.2"));
    }

    /// Os pares que o R33 mediu ao vivo (`proofs/20261003-refino-r33-plugues-respondem-pelo-bwms.log`); os de `PLUGUE_TWEAKS` andaram com a cobertura.
    #[test]
    fn require_responde_pela_cobertura_como_no_r33() {
        let casos = [
            (PLUGUE_RECURSOS, "1.26.0", true),
            (PLUGUE_RECURSOS, "1.28.6", true),
            (PLUGUE_RECURSOS, "1.28.7", false),
            (PLUGUE_TWEAKS, "1.12.0", true),
            (PLUGUE_TWEAKS, "1.12.1", true),
            (PLUGUE_TWEAKS, "1.12.2", true),
            (PLUGUE_TWEAKS, "1.12.3", false),
            (PLUGUE_VERSAO, "1.20.2", true),
            (PLUGUE_VERSAO, "1.21.1", true),
            (PLUGUE_VERSAO, "1.22.0", false),
        ];
        for (plugue, pedida, esperado) in casos {
            let (classe, coberta) = VERSOES_COBERTAS[plugue];
            assert_eq!(cobertura_atende(coberta, pedida), esperado, "{classe}.Require('{pedida}') contra '{coberta}'");
        }
    }

    #[test]
    fn requisito_recusado_retem_versoes_exatas_sem_duplicar_a_linha() {
        let mut recusas = BTreeSet::new();
        let (classe, coberta) = VERSOES_COBERTAS[PLUGUE_VERSAO];
        assert!(guardar_requisito_recusado(&mut recusas, classe, "1.21.4", coberta, None));
        assert!(!guardar_requisito_recusado(&mut recusas, classe, "1.21.4", coberta, None));
        assert!(!guardar_requisito_recusado(&mut recusas, classe, "1.21.4\nOutro mod", coberta, None));
        let linhas: Vec<_> = recusas.iter().map(|r| motivo_do_requisito(r).original).collect();
        assert_eq!(linhas.len(), 1);
        assert!(linhas[0].contains("Codeware 1.21.4"));
        assert!(linhas[0].contains("Cobertura do BWMS: 1.21.1."));
    }

    #[test]
    fn require_segue_a_precedencia_semver_completa() {
        assert!(cobertura_atende("1.20.2", "1.20.2-rc.1"), "release alcança o próprio pre-release");
        assert!(!cobertura_atende("1.20.2-rc.1", "1.20.2"));
        assert!(cobertura_atende("1.20.2", "v1.20.2+build.7"), "prefixo v e metadado de build não pesam");
        assert!(cobertura_atende("1.20.2", ""), "pedida vazia conta como 0.0.0");
    }

    // Fora do `devlog`: lá o handler grava `[reg] >>> <classe>.Version chamado` no /tmp/cp77-console.log, o mesmo arquivo do
    // jogo, e um `cargo test` durante um boot poria depois do marcador uma linha que o jogo não emitiu.
    #[cfg(not(feature = "devlog"))]
    #[test]
    fn version_dos_tres_plugues_devolve_a_versao_do_bwms() {
        unsafe fn versao_por(handler: crate::register::NativeHandler) -> String {
            let mut slot = [0xAAu8; 0x20];
            handler(std::ptr::null_mut(), std::ptr::null_mut(), slot.as_mut_ptr() as *mut c_void, 0);
            rtti::red_string_read(slot.as_ptr())
        }
        unsafe {
            assert_eq!(versao_por(tramp_version::<PLUGUE_VERSAO>), crate::BWMS_VERSION);
            assert_eq!(versao_por(tramp_version::<PLUGUE_RECURSOS>), crate::BWMS_VERSION);
            assert_eq!(versao_por(tramp_version::<PLUGUE_TWEAKS>), crate::BWMS_VERSION);
            tramp_version::<PLUGUE_VERSAO>(std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), 0);
        }
    }
}


