//! runtime.rs — acha o compilador de scripts (`scc`) do pacote e checa os `.reds` do jogo com ele (`bwms mods checar`), sem tocar no cache
//! do jogo.

use bwms_primitives::instalacao::apply::{ler_mods_da_raiz, ler_pasta_mods};
use bwms_primitives::instalacao::classify::{ler_plugin_arm64, plugins_candidatos_a_natives, script_de_framework_windows, FrameworksIsolados, ScriptsInstalados};
use std::collections::HashSet;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

/// O relatório estruturado abre a biblioteca ao lado do executável escolhido.
fn scc_com_biblioteca(caminho: PathBuf) -> Option<PathBuf> {
    let meta = caminho.metadata().ok()?;
    if !meta.is_file() || meta.permissions().mode() & 0o111 == 0 {
        return None;
    }
    let absoluto = if caminho.is_absolute() { caminho } else { std::env::current_dir().ok()?.join(caminho) };
    if absoluto.with_file_name("libscc_lib.dylib").is_file() {
        return Some(absoluto);
    }
    let real = absoluto.canonicalize().ok()?;
    real.with_file_name("libscc_lib.dylib").is_file().then_some(real)
}

/// Primeiro o compilador instalado com o BWMS daquele jogo. A CLI também roda
/// com o compilador do pacote, do checkout de desenvolvimento ou do PATH.
fn achar_scc(jogo: &Path) -> Option<PathBuf> {
    if let Some(scc) = scc_com_biblioteca(jogo.join(bwms_primitives::PASTA_DO_RUNTIME).join("scc")) {
        return Some(scc);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            if let Some(scc) = scc_com_biblioteca(dir.join("scc")) {
                return Some(scc);
            }
        }
        // mods-research = .../bwms/target/release/<exe> → 4 pais acima
        if let Some(root) = exe.ancestors().nth(4) {
            for c in [
                root.join("scc/target/release/scc"),
                root.join("redscript/target/release/scc"),
                // o mesmo scc dos roteiros da raiz (bwms-fastboot.sh, bwms-scc-rascunho.sh, bwms-only-redscript.sh)
                root.join("redscript/dist/redscript-macos/engine/tools/scc"),
            ] {
                if let Some(scc) = scc_com_biblioteca(c) {
                    return Some(scc);
                }
            }
        }
    }
    std::env::split_paths(&std::env::var_os("PATH")?)
        .find_map(|dir| scc_com_biblioteca(dir.join("scc")))
}

/// Checa os scripts do jogo sem tocar no cache: compila as fontes selecionadas numa saída temporária (`-outputCacheFile`) e devolve
/// `(passou, relatório)`, com os erros do compilador e as dicas do BWMS pra mod feito pro Windows (`r6/config/redsUserHints/bwms-dicas.toml`). É o
/// "checar meus .reds" antes de abrir o jogo: um erro aqui é o mod que faria a aba do BWMS sumir ou o jogo cair no carregamento.
/// `<temp>/r6` com o cache vanilla do jogo (o backup que o BWMS guarda, ou o do compilador) com `scripts` vazio e `config` apontando pro do jogo. O
/// compilador, pela CLI com `-outputCacheFile` ou pela `libscc`, restaura o cache original em `<r6>/cache` antes de compilar — medido em
/// 2026-09-19: o `final.redscripts` compilado do jogo voltava ao vanilla, e o jogo abriria sem os scripts dos mods até a próxima compilação.
/// O vanilla da build instalada agora: o 1º blob sem a marca do `scc`, a começar pelo do jogo (depois de uma atualização ele é o vanilla
/// novo, e o `.bk`/`.bwms-bak` podem ser da build anterior).
fn vanilla_dos_scripts(cache: &Path) -> Option<PathBuf> {
    ["final.redscripts", "final.redscripts.bk", "final.redscripts.redscripts.bk", "final.redscripts.bwms-bak"]
        .iter()
        .map(|n| cache.join(n))
        .find(|p| std::fs::read(p).is_ok_and(|b| !b.is_empty() && !bwms_primitives::blob_compilado_pelo_scc(&b)))
}

fn r6_temporario(game: &Path, temp: &Path) -> Result<PathBuf, String> {
    use bwms_primitives::macho::{build_conhecida, identidade_do_executavel, TAMANHO_DO_CABECALHO};
    use std::io::Read;
    let cache = game.join("r6/cache");
    let executavel = game.join("Cyberpunk2077.app/Contents/MacOS/Cyberpunk2077");
    let base = match std::fs::File::open(&executavel) {
        Ok(mut arquivo) => {
            let mut cabecalho = [0; TAMANHO_DO_CABECALHO];
            arquivo.read_exact(&mut cabecalho).map_err(|e| e.to_string())?;
            let tamanho = u32::from_le_bytes([cabecalho[20], cabecalho[21], cabecalho[22], cabecalho[23]]) as usize;
            if tamanho > 1024 * 1024 {
                return Err("cabeçalho do Cyberpunk inválido".into());
            }
            let mut bytes = cabecalho.to_vec();
            bytes.resize(TAMANHO_DO_CABECALHO + tamanho, 0);
            arquivo.read_exact(&mut bytes[TAMANHO_DO_CABECALHO..]).map_err(|e| e.to_string())?;
            let build = identidade_do_executavel(&bytes).and_then(build_conhecida)
                .ok_or("build do Cyberpunk desconhecida. Confira a versão instalada antes de validar os scripts.")?;
            let hash: String = build.sha256_cache_original().iter().map(|byte| format!("{byte:02x}")).collect();
            ["final.redscripts", "final.redscripts.bk", "final.redscripts.redscripts.bk", "final.redscripts.bwms-bak"]
                .map(|nome| cache.join(nome))
                .into_iter()
                .filter(|path| path.is_file())
                .find(|path| {
                    Command::new("shasum").args(["-a", "256"]).arg(path).output().is_ok_and(|resultado| {
                        resultado.status.success() && resultado.stdout.get(..64) == Some(hash.as_bytes())
                    })
                })
        }
        // A análise também recebe um r6 isolado, sem um executável da loja.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => vanilla_dos_scripts(&cache),
        Err(e) => return Err(format!("não foi possível ler {}: {e}", executavel.display())),
    }.ok_or("sem cache original da build. Verifique a integridade do jogo pela loja.")?;
    let r6 = temp.join("r6");
    std::fs::create_dir_all(r6.join("cache")).map_err(|e| e.to_string())?;
    std::fs::copy(&base, r6.join("cache/final.redscripts")).map_err(|e| e.to_string())?;
    std::fs::create_dir(r6.join("scripts")).map_err(|e| e.to_string())?;
    if game.join("r6/config").is_dir() {
        std::os::unix::fs::symlink(game.join("r6/config"), r6.join("config")).map_err(|e| e.to_string())?;
    }
    Ok(r6)
}

pub fn checar_redscript(game: &Path, extra: Option<&Path>) -> (bool, String) {
    let game = match game.canonicalize() {
        Ok(jogo) => jogo,
        Err(e) => return (false, format!("não abriu a pasta do jogo: {e}")),
    };
    let Some(bin) = achar_scc(&game) else {
        return (false, "scc não encontrado com a biblioteca libscc_lib.dylib ao lado.".into());
    };
    let frameworks = FrameworksIsolados::detectar(&game);
    let (fontes, ignorados, copias) = fontes_do_jogo(&game, extra, &frameworks);
    let temp = std::env::temp_dir().join(format!("cp77-mods-checar-r6-{}", std::process::id()));
    if let Err(e) = std::fs::create_dir(&temp) {
        return (false, format!("não criou a pasta temporária: {e}"));
    }
    let r6 = match r6_temporario(&game, &temp) {
        Ok(r) => r,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&temp);
            return (false, format!("não montou o r6 temporário: {e}"));
        }
    };
    let (passou, mut resumo) = checar_em(&bin, &game, &r6, &fontes);
    let _ = std::fs::remove_dir_all(&temp);
    if !ignorados.is_empty() {
        let caminhos: Vec<_> = ignorados.iter().map(|p| p.display().to_string()).collect();
        resumo.push_str(&format!("\nFrameworks ignorados: {}", caminhos.join(", ")));
    }
    for (copia, original) in copias {
        let copia = copia.strip_prefix(&game).unwrap_or(&copia);
        let original = original.strip_prefix(&game).unwrap_or(&original);
        resumo.push_str(&format!("\nCópia de script ignorada: {} → {}", copia.display(), original.display()));
    }
    (passou, resumo)
}

/// A compilação e a conferência das natives usam as mesmas fontes e informam quais bundles foram descartados.
fn fontes_do_jogo(
    game: &Path,
    extra: Option<&Path>,
    frameworks: &FrameworksIsolados,
) -> (Vec<PathBuf>, Vec<PathBuf>, Vec<(PathBuf, PathBuf)>) {
    let scripts = game.join("r6/scripts");
    let de_r6 = frameworks.fontes(&scripts).map(|(p, _)| p);
    let da_pasta_mods = ler_pasta_mods(game);
    let mut externos = Default::default();
    let adicionais = match extra {
        Some(pasta) if pasta.is_dir() => {
            let raiz = pasta.canonicalize().unwrap_or_else(|_| pasta.to_path_buf());
            let pasta = ler_mods_da_raiz(&raiz);
            externos = pasta.frameworks_windows;
            pasta.arquivos
        }
        Some(arquivo) if arquivo.is_file() => {
            let caminho = arquivo.canonicalize().unwrap_or_else(|_| arquivo.to_path_buf());
            if let Some(nome) = script_de_framework_windows(arquivo).or_else(|| script_de_framework_windows(&caminho)) {
                if !da_pasta_mods.frameworks_windows.keys().any(|p| caminho.starts_with(p)) {
                    externos.insert(caminho, nome);
                }
                Vec::new()
            } else {
                vec![caminho]
            }
        },
        _ => Vec::new(),
    };
    let mut ignorados: Vec<_> = frameworks.relativos(game).map(Path::to_path_buf)
        .chain(da_pasta_mods.frameworks_windows.keys().chain(externos.keys())
            .map(|p| p.strip_prefix(game).unwrap_or(p).to_path_buf()))
        .collect();
    ignorados.sort();
    ignorados.dedup();
    let mut vistos = HashSet::new();
    let mut validar = |p: PathBuf| {
        if p.extension().is_none_or(|x| x != "reds") || frameworks.caminho_excluido(&p) {
            return None;
        }
        let p = p.canonicalize().ok()?;
        (!da_pasta_mods.frameworks_windows.keys().any(|raiz| p.starts_with(raiz)) && vistos.insert(p.clone())).then_some(p)
    };
    let mut fontes: Vec<_> = de_r6.filter_map(&mut validar).collect();
    let mut instalados = ScriptsInstalados::default();
    for fonte in &fontes {
        if let Ok(meta) = fonte.metadata() {
            instalados.inserir(fonte.clone(), &meta);
        }
    }
    let mut copias = Vec::new();
    for fonte in da_pasta_mods.arquivos.into_iter().chain(adicionais).filter_map(validar) {
        if let Some(original) = fonte.metadata().ok().and_then(|meta| instalados.original_de(&fonte, &meta)) {
            copias.push((fonte, original.to_path_buf()));
        } else {
            fontes.push(fonte);
        }
    }
    (fontes, ignorados, copias)
}

fn checar_em(bin: &Path, jogo: &Path, r6: &Path, fontes: &[PathBuf]) -> (bool, String) {
    let temp = r6.parent().unwrap_or(r6);
    let saida = temp.join("saida-cli.redscripts");
    let log = r6.join("logs/redscript_rCURRENT.log");
    let lista = temp.join("fontes.txt");
    let mut caminhos = String::new();
    for fonte in fontes {
        let Some(fonte) = fonte.to_str().filter(|p| !p.contains(['\n', '\r'])) else {
            return (false, format!("caminho de script incompatível com o compilador: {}", fonte.display()));
        };
        caminhos.push_str(fonte);
        caminhos.push('\n');
    }
    if let Err(e) = std::fs::write(&lista, caminhos) {
        return (false, format!("não gravou a lista de scripts: {e}"));
    }
    let rodou = Command::new(bin).arg("-compile").arg(r6.join("scripts"))
        .arg("-compilePathsFile").arg(lista)
        .arg("-outputCacheFile").arg(saida)
        .output();
    let texto = std::fs::read_to_string(&log).unwrap_or_default();
    // Só os erros, com a linha e o trecho que o compilador mostra, e o bloco das soluções conhecidas.
    let mut relatorio: Vec<&str> = Vec::new();
    let mut contexto = 0;
    for l in texto.lines() {
        if l.contains("[ERROR") || l.contains("known solution") {
            contexto = 4;
        }
        if contexto > 0 {
            relatorio.push(l);
            contexto -= 1;
        } else if l.starts_with("- ") && relatorio.last().is_some_and(|u| u.starts_with("- ") || u.contains("known solution")) {
            relatorio.push(l);
        }
    }
    let compilou = matches!(&rodou, Ok(o) if o.status.success()) && !texto.contains("[ERROR");
    let resumo = match &rodou {
        Err(e) => format!("erro ao rodar o scc: {e}"),
        Ok(_) if compilou => format!("scripts OK ({} aviso(s)); o cache do jogo não foi tocado", texto.matches("[WARN").count()),
        Ok(_) => relatorio.join("\n"),
    };
    if !compilou {
        return (false, resumo);
    }
    // A native declarada que ninguém registra compila, mas derruba o bind dos scripts no jogo (SIGTRAP): o relatório do compilador diz o
    // arquivo e a linha de cada `native func`, e o nome tem que estar no dylib do BWMS ou num plugin de `red4ext/plugins/`.
    let lib = bin.with_file_name("libscc_lib.dylib");
    let defs = super::scc_api::definicoes(&lib, r6, fontes, &temp.join("saida-api.redscripts"));
    let defs = match defs {
        Ok(d) => d,
        Err(e) => return (false, format!("{resumo}\nrelatório do compilador indisponível: {e}")),
    };
    let red4 = jogo.join(bwms_primitives::PASTA_DO_RUNTIME);
    let binarios: Vec<Vec<u8>> = std::fs::read(red4.join("libcp77_console.dylib")).into_iter()
        .chain(plugins_candidatos_a_natives(&red4.join("plugins")).iter().filter_map(|caminho| ler_plugin_arm64(caminho)))
        .collect();
    let natives = defs.iter().filter(|d| d.tipo == super::scc_api::FUNCAO && d.native && !d.arquivo.is_empty()).count();
    let mut faltam = super::scc_api::natives_sem_registro(&defs, &binarios);
    // O que nenhum binário do BWMS registra pode ser native do próprio jogo que a ponte declara de novo (`registrada_no_jogo`): o
    // executável só é lido nesse caso.
    if !faltam.is_empty() {
        let exe = std::fs::read(jogo.join("Cyberpunk2077.app/Contents/MacOS/Cyberpunk2077")).unwrap_or_default();
        faltam.retain(|f| {
            let qualificado = f.split_whitespace().last().unwrap_or_default();
            let (dono, nome) = qualificado.rsplit_once('.').map_or((None, qualificado), |(d, n)| (d.rsplit('.').next(), n));
            !bwms_primitives::native_registrada::dono_e_nome_no_jogo(dono, nome, &exe)
        });
    }
    if faltam.is_empty() {
        return (true, format!("{resumo}; {natives} native func dos .reds, todas registradas pelo jogo, pelo BWMS ou por um plugin"));
    }
    let lista: Vec<String> = faltam.iter().map(|f| format!("  {f}")).collect();
    (
        false,
        format!("{resumo}\n{} native func sem registro — o jogo cai ao ligar os scripts; tire a declaração ou instale quem registra:\n{}", faltam.len(), lista.join("\n")),
    )
}

#[cfg(test)]
mod testes {
    use super::*;

    fn jogo(nome: &str) -> PathBuf {
        let g = std::env::temp_dir().join(format!("bwms-runtime-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&g);
        std::fs::create_dir_all(g.join("r6/cache")).unwrap();
        g
    }

    #[test]
    fn checagem_inclui_mods_e_exclui_copias_de_frameworks() {
        let g = jogo("frameworks").canonicalize().unwrap();
        let escrever = |rel: &str| {
            let p = g.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, rel).unwrap();
            p
        };
        let ponte = escrever("r6/scripts/blackwall-mods/Ponte.reds");
        let mod_da_pasta = escrever("Mods/Equipment-EX/r6/scripts/Outfit.reds");
        let excluido = escrever("r6/scripts/Codeware.Global.reds");
        let copiado = "Mods/Equipment-EX/r6/scripts/Frameworks/Codeware.Global.reds";
        let excluido_copiado = escrever(copiado);
        let bundle = "Mods/Frameworks/red4ext/plugins/ArchiveXL";
        escrever(&format!("{bundle}/ArchiveXL.dll"));
        let excluido_de_mods = escrever(&format!("{bundle}/Scripts/ArchiveXL.Global.reds"));
        let frameworks = FrameworksIsolados::detectar(&g);
        for extra in [Some(&g.join("Mods")), Some(&excluido), Some(&excluido_de_mods), Some(&excluido_copiado), None] {
            let (fontes, ignorados, _) = fontes_do_jogo(&g, extra.map(PathBuf::as_path), &frameworks);
            assert_eq!(fontes, [ponte.clone(), mod_da_pasta.clone()]);
            assert_eq!(ignorados, [PathBuf::from(copiado), PathBuf::from(bundle), PathBuf::from("r6/scripts/Codeware.Global.reds")]);
        }
        let adicional = escrever("Outros/Adicional.reds");
        let bundle_extra = "Outros/Teste/red4ext/plugins/TweakXL";
        escrever(&format!("{bundle_extra}/TweakXL.dll"));
        escrever(&format!("{bundle_extra}/Scripts/TweakXL.Global.reds"));
        let copiado_extra = "Outros/Teste/r6/scripts/ArchiveXL.Global.reds";
        let arquivo_extra = escrever(copiado_extra);
        let (fontes, ignorados, _) = fontes_do_jogo(&g, Some(&g.join("Outros")), &frameworks);
        assert_eq!(fontes, [ponte.clone(), mod_da_pasta.clone(), adicional]);
        assert_eq!(ignorados, [
            PathBuf::from(copiado),
            PathBuf::from(bundle),
            PathBuf::from(copiado_extra),
            PathBuf::from(bundle_extra),
            PathBuf::from("r6/scripts/Codeware.Global.reds"),
        ]);
        let (fontes, ignorados, _) = fontes_do_jogo(&g, Some(&arquivo_extra), &frameworks);
        assert_eq!(fontes, [ponte.clone(), mod_da_pasta.clone()]);
        assert!(ignorados.contains(&PathBuf::from(copiado_extra)));

        let pasta_exata = "Avulso/red4ext/plugins/ArchiveXL/Scripts";
        let oficial = format!("{pasta_exata}/ArchiveXL.Global.reds");
        let red = escrever(&oficial);
        let integracao = escrever(&format!("{pasta_exata}/Integracao.reds"));
        let (fontes, ignorados, _) = fontes_do_jogo(&g, Some(red.parent().unwrap()), &frameworks);
        assert_eq!(fontes, [ponte.clone(), mod_da_pasta.clone(), integracao]);
        assert!(ignorados.contains(&PathBuf::from(&oficial)));
        let (fontes, ignorados, _) = fontes_do_jogo(&g, Some(&red), &frameworks);
        assert_eq!(fontes, [ponte, mod_da_pasta]);
        assert!(ignorados.contains(&PathBuf::from(oficial)));
        let _ = std::fs::remove_dir_all(&g);
    }

    #[test]
    fn checagem_ignora_copias_identicas_e_preserva_scripts_de_mesmo_tamanho() {
        let g = jogo("copias-de-scripts").canonicalize().unwrap();
        let original = g.join("r6/scripts/Mod/Mod.reds");
        let copia = g.join("Mods/Copia/r6/scripts/Mod/Renomeado.reds");
        let diferente = g.join("Mods/Versao2/r6/scripts/Mod/Mod.reds");
        for (p, texto) in [(&original, "public class A {}"), (&copia, "public class A {}"), (&diferente, "public class B {}")] {
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, texto).unwrap();
        }
        let (fontes, _, copias) = fontes_do_jogo(&g, None, &FrameworksIsolados::default());
        assert_eq!(fontes, [original.clone(), diferente.clone()]);
        assert_eq!(copias, [(copia.clone(), original)]);
        assert_eq!(std::fs::read_to_string(copia).unwrap(), "public class A {}");
        assert_eq!(std::fs::read_to_string(diferente).unwrap(), "public class B {}");
        let _ = std::fs::remove_dir_all(&g);
    }

    #[test]
    fn vanilla_dos_scripts_prefere_o_blob_do_jogo_sem_a_marca() {
        let g = jogo("vanilla");
        let c = g.join("r6/cache");
        std::fs::write(c.join("final.redscripts.bwms-bak"), "vanilla-velho").unwrap();
        std::fs::write(c.join("final.redscripts"), "vanilla-novo").unwrap();
        assert_eq!(vanilla_dos_scripts(&c), Some(c.join("final.redscripts")), "depois da atualização o blob do jogo é o vanilla novo");
        std::fs::write(c.join("final.redscripts"), "x$REDSCRIPT_SIGNATUREx").unwrap();
        std::fs::write(c.join("final.redscripts.bk"), "vanilla-do-scc").unwrap();
        assert_eq!(vanilla_dos_scripts(&c), Some(c.join("final.redscripts.bk")), "blob compilado fica de fora");
        std::fs::write(c.join("final.redscripts.bk"), "").unwrap();
        assert_eq!(vanilla_dos_scripts(&c), Some(c.join("final.redscripts.bwms-bak")), "vazio fica de fora");
        let _ = std::fs::remove_dir_all(&g);
    }
}
