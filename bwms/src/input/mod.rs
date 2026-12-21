//! `bwms input` — merge de keybinds do Cyberpunk 2077 no macOS, 100% Rust nativo.
//!
//! Merge offline das binds de mods. No macOS não há carregador de binds rodando
//! pra honrar um `input_loader.ini`; então mesclamos os mods DIRETO nos arquivos loose que o engine lê em
//! `r6/config/` (com backup do pristino, reversível e idempotente).
//!
//! Mods põem suas binds em `r6/input/*.xml` ou trazem essa árvore em `Mods/` (cada XML é um `<bindings>` com filhos
//! por tipo de node). Roteamos por tag:
//!   inputUserMappings.xml ← mapping, buttonGroup, pairedAxes, preset
//!   inputContexts.xml     ← blend, context, hold, multitap, repeat, toggle,
//!                           acceptedEvents
//!
//! Comandos: `merge` · `restore` · `status`  (`--game <dir>` ou CP77_DIR).

use bwms_primitives::instalacao::{apply::ler_pasta_mods, input::{self, Bindings, Problema, Tipo}};
use std::path::{Path, PathBuf};
use std::process::ExitCode;


/// `args` é o argv depois do `input`: o subcomando e o `--game` vêm em qualquer ordem.
pub fn run(args: &[String]) -> ExitCode {
    match despachar(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("erro: {e}");
            ExitCode::FAILURE
        }
    }
}

fn despachar(args: &[String]) -> Result<(), String> {
    let mut cmd = None;
    let mut game: Option<PathBuf> = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--game" => game = Some(PathBuf::from(it.next().ok_or("--game exige <dir>")?)),
            "-h" | "--help" => {
                print!("{USAGE}");
                return Ok(());
            }
            other if cmd.is_none() => cmd = Some(other.to_string()),
            other => return Err(format!("argumento inesperado: '{other}'")),
        }
    }
    let game = game
        .or_else(|| std::env::var_os("CP77_DIR").map(PathBuf::from))
        .or_else(|| {
            std::env::var_os("HOME").map(|h| {
                PathBuf::from(h)
                    .join("Library/Application Support/Steam/steamapps/common/Cyberpunk 2077")
            })
        })
        .unwrap_or_else(|| PathBuf::from("."));

    match cmd.as_deref() {
        Some("merge") => cmd_merge(&game),
        Some("restore") => cmd_restore(&game),
        Some("status") => cmd_status(&game),
        None => {
            print!("{USAGE}");
            Ok(())
        }
        Some(o) => Err(format!("comando desconhecido '{o}'. Use --help.")),
    }
}

const USAGE: &str = "\
bwms input — merge de keybinds (.xml) do Cyberpunk 2077 no macOS

USO:
    bwms input merge   [--game <dir>]   mescla os XML de atalhos nos config base
    bwms input restore [--game <dir>]   volta os config ao pristino
    bwms input status  [--game <dir>]   mostra estado + mods detectados

Lê <game>/r6/input/*.xml e a árvore r6/input dos pacotes em <game>/Mods/.
O merge parte sempre da cópia original e é reversível. Sem <dir>, usa
CP77_DIR ou o caminho padrão.
";

struct Target {
    base: PathBuf,
    orig: PathBuf,
    tipo: Tipo,
    label: &'static str,
}

fn targets(game: &Path) -> [Target; 2] {
    let cfg = game.join("r6/config");
    [
        Target {
            base: cfg.join("inputUserMappings.xml"),
            orig: cfg.join("inputUserMappings.xml.input-loader-orig"),
            tipo: Tipo::Mapeamentos,
            label: "inputUserMappings",
        },
        Target {
            base: cfg.join("inputContexts.xml"),
            orig: cfg.join("inputContexts.xml.input-loader-orig"),
            tipo: Tipo::Contextos,
            label: "inputContexts",
        },
    ]
}

fn cmd_merge(game: &Path) -> Result<(), String> {
    let mods = input::arquivos(game, &ler_pasta_mods(game))?;
    if mods.is_empty() {
        return Err(format!(
            "nenhum XML de atalhos em {}/r6/input ou nos pacotes da pasta Mods/",
            game.display()
        ));
    }

    let mut bindings = Bindings::default();
    for mf in &mods {
        match bindings.incluir(mf).map_err(|e| format!("{}: {e}", mf.display()))? {
            Some(Problema::Parcial(tags)) | Some(Problema::SemAtalhos(tags)) if !tags.is_empty() => {
                eprintln!("{}: tags ignoradas (não roteáveis): {}", mf.display(), tags.join(", "));
            }
            Some(Problema::SemAtalhos(_)) => eprintln!("{}: nenhum atalho no XML", mf.display()),
            _ => {}
        }
    }

    let mut outputs = Vec::new();
    for t in targets(game) {
        if !t.base.is_file() {
            return Err(format!("config base não existe: {}", t.base.display()));
        }
        // Snapshot do pristino na 1ª vez; merge SEMPRE parte dele (idempotente).
        if !t.orig.exists() {
            std::fs::copy(&t.base, &t.orig)
                .map_err(|e| format!("salvando pristino {}: {e}", t.orig.display()))?;
        }
        let base = std::fs::read_to_string(&t.orig)
            .map_err(|e| format!("lendo pristino {}: {e}", t.orig.display()))?;

        let (merged, count) = bindings.mesclar(&base, t.tipo).map_err(|e| format!("{}: {e}", t.base.display()))?;
        outputs.push((t, merged, count));
    }
    for (t, merged, n) in outputs {
        std::fs::write(&t.base, merged.as_bytes())
            .map_err(|e| format!("gravando {}: {e}", t.base.display()))?;
        println!("{}: +{n} node(s) → {}", t.label, t.base.display());
    }
    println!("merge de {} mod(s) ok. (restore volta ao pristino)", mods.len());
    Ok(())
}

fn cmd_restore(game: &Path) -> Result<(), String> {
    let mut restored = 0;
    for t in targets(game) {
        if t.orig.is_file() {
            std::fs::copy(&t.orig, &t.base)
                .map_err(|e| format!("restaurando {}: {e}", t.base.display()))?;
            println!("restaurado: {}", t.label);
            restored += 1;
        }
    }
    if restored == 0 {
        return Err("sem pristino (.input-loader-orig) — nada a restaurar".into());
    }
    Ok(())
}

fn cmd_status(game: &Path) -> Result<(), String> {
    let mods = input::arquivos(game, &ler_pasta_mods(game))?;
    println!("# bwms input — {}", game.display());
    println!("arquivos XML de atalhos: {}", mods.len());
    for m in &mods {
        println!("  {}", m.strip_prefix(game).unwrap_or(m).display());
    }
    for t in targets(game) {
        let merged = t.base.is_file()
            && std::fs::read_to_string(&t.base)
                .map(|s| s.contains("<!-- input-loader:"))
                .unwrap_or(false);
        println!(
            "{}: base {} · pristino {} · {}",
            t.label,
            if t.base.is_file() { "ok" } else { "AUSENTE" },
            if t.orig.is_file() { "ok" } else { "—" },
            if merged { "MESCLADO" } else { "vanilla" }
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{cmd_merge, cmd_restore};
    /// O disco de quem mesclou com o binário `input-loader`: pristino em `<config>.input-loader-orig` e a marca
    /// `<!-- input-loader:` no config. Os nomes ficam literais aqui, e não vindos de `targets`, porque são contrato com
    /// instalações já feitas: trocar um deles no código tem de quebrar este teste, não o restore de quem já mesclou.
    #[test]
    fn pristino_do_binario_antigo_vale_no_restore_e_no_merge() {
        let game = std::env::temp_dir().join(format!("bwms-input-test-{}", std::process::id()));
        let cfg = game.join("r6/config");
        std::fs::create_dir_all(&cfg).unwrap();
        std::fs::create_dir_all(game.join("r6/input")).unwrap();
        let vanilla = "<bindings>\n\t<mapping name=\"V\"/>\n</bindings>\n";
        let mesclado =
            "<bindings>\n\t<mapping name=\"V\"/>\n\t<!-- input-loader: 1 node(s) de mods -->\n\t<preset name=\"M\"/>\n</bindings>\n";
        for nome in ["inputUserMappings.xml", "inputContexts.xml"] {
            std::fs::write(cfg.join(nome), mesclado).unwrap();
            std::fs::write(cfg.join(format!("{nome}.input-loader-orig")), vanilla).unwrap();
        }
        cmd_restore(&game).unwrap();
        for nome in ["inputUserMappings.xml", "inputContexts.xml"] {
            assert_eq!(std::fs::read_to_string(cfg.join(nome)).unwrap(), vanilla);
        }
        // O merge parte do pristino que o input-loader guardou: uma marca só, o mod M do config mesclado some e o pristino fica intacto.
        std::fs::write(cfg.join("inputUserMappings.xml"), mesclado).unwrap();
        let mod_input = game.join("Mods/Teste/Kit/R6/Input");
        std::fs::create_dir_all(&mod_input).unwrap();
        std::fs::write(mod_input.join("m.XML"), "<bindings><preset name=\"N\"/></bindings>").unwrap();
        std::fs::write(game.join("Mods/Teste/config.xml"), "<bindings><preset name=\"IGNORAR\"/></bindings>").unwrap();
        cmd_merge(&game).unwrap();
        let depois = std::fs::read_to_string(cfg.join("inputUserMappings.xml")).unwrap();
        assert_eq!(depois.matches("<!-- input-loader:").count(), 1);
        assert!(depois.contains("name=\"N\"") && !depois.contains("name=\"M\"") && !depois.contains("IGNORAR"));
        assert_eq!(std::fs::read_to_string(cfg.join("inputUserMappings.xml.input-loader-orig")).unwrap(), vanilla);
        let _ = std::fs::remove_dir_all(&game);
    }
}
