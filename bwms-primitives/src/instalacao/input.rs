//! Descoberta dos XML de atalhos e mescla compartilhada pelo boot e pela CLI.
use super::apply::PastaMods;
use super::theme::gravar_atomico;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const INI: &str = "engine/config/platform/mac/bwms-input.ini";
const MARCA: &str = "; BWMS input (generated)";
const PASTA_CACHE: &str = "r6/cache/BWMS-Input";
const MAPPING_TAGS: &[&str] = &["mapping", "buttonGroup", "pairedAxes", "preset"];
const CONTEXT_TAGS: &[&str] = &[
    "blend",
    "context",
    "hold",
    "multitap",
    "repeat",
    "toggle",
    "acceptedEvents",
];

pub fn arquivos(jogo: &Path, mods: &PastaMods) -> Result<Vec<PathBuf>, String> {
    let dir = jogo.join("r6/input");
    let is_xml = |p: &Path| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("xml"));
    let mut files = Vec::new();
    if dir.is_dir() {
        for entry in std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))? {
            let path = entry.map_err(|e| format!("{}: {e}", dir.display()))?.path();
            if is_xml(&path) && path.is_file() {
                files.push(path);
            }
        }
    }
    files.sort();
    files.extend(
        mods.arquivos
            .iter()
            .filter(|path| path.strip_prefix(&mods.raiz).is_ok_and(eh_xml_de_mod))
            .cloned(),
    );
    Ok(files)
}

pub fn eh_xml_de_mod(rel: &Path) -> bool {
    if !rel
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("xml"))
    {
        return false;
    }
    let Some(pasta) = rel.parent() else {
        return false;
    };
    let mut dirs = pasta
        .components()
        .skip(1)
        .map(|part| part.as_os_str())
        .peekable();
    while let Some(part) = dirs.next() {
        if part.eq_ignore_ascii_case("r6")
            && dirs
                .peek()
                .is_some_and(|dir| dir.eq_ignore_ascii_case("input"))
        {
            return true;
        }
    }
    false
}

#[derive(Clone, Copy)]
pub enum Tipo {
    Contextos,
    Mapeamentos,
}

#[derive(Default)]
pub struct Bindings {
    contextos: Vec<String>,
    mapeamentos: Vec<String>,
}

#[derive(Debug)]
pub enum Problema {
    Recusado(String),
    SemAtalhos(Vec<String>),
    Parcial(Vec<String>),
}

impl Bindings {
    pub fn incluir(&mut self, caminho: &Path) -> Result<Option<Problema>, String> {
        let texto = std::fs::read_to_string(caminho).map_err(|e| e.to_string())?;
        let mut elementos = extract_elements(&texto)?;
        if let [root] = elementos.as_slice() {
            if root.tag == "bindings" {
                elementos = extract_elements(root.children())?;
            }
        }
        let anterior = self.contextos.len() + self.mapeamentos.len();
        let mut ignorados = Vec::new();
        for node in elementos {
            if MAPPING_TAGS.contains(&node.tag) {
                self.mapeamentos.push(node.text.to_owned());
            } else if CONTEXT_TAGS.contains(&node.tag) {
                self.contextos.push(node.text.to_owned());
            } else if !ignorados.iter().any(|t| t == node.tag) {
                ignorados.push(node.tag.to_owned());
            }
        }
        if self.contextos.len() + self.mapeamentos.len() == anterior {
            Ok(Some(Problema::SemAtalhos(ignorados)))
        } else if ignorados.is_empty() {
            Ok(None)
        } else {
            Ok(Some(Problema::Parcial(ignorados)))
        }
    }

    pub fn mesclar(&self, base: &str, tipo: Tipo) -> Result<(String, usize), String> {
        let lista = match tipo {
            Tipo::Contextos => &self.contextos,
            Tipo::Mapeamentos => &self.mapeamentos,
        };
        let selected: Vec<&str> = lista.iter().map(String::as_str).collect();
        Ok((merge_into(base, &selected)?, selected.len()))
    }

    fn aplicar_teclas_configuradas(&mut self, teclas: &BTreeMap<String, String>) -> Result<(), String> {
        if teclas.is_empty() {
            return Ok(());
        }
        for xml in &mut self.mapeamentos {
            let [mapa] = extract_elements(xml)?[..] else { continue };
            if mapa.tag != "mapping" {
                continue;
            }
            let mut trocas = Vec::new();
            for botao in extract_elements(mapa.children())?.into_iter().filter(|node| node.tag == "button") {
                let Some(nome) = botao.attribute("overridableUI") else { continue };
                let Some(id) = botao.attribute("id") else { continue };
                let Some(tecla) = teclas.get(nome).filter(|tecla| {
                    tecla.strip_prefix("IK_").is_some_and(|resto| !resto.is_empty() && resto.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'))
                }) else { continue };
                let inicio = id.as_ptr() as usize - xml.as_ptr() as usize;
                trocas.push((inicio..inicio + id.len(), tecla));
            }
            for (faixa, tecla) in trocas.into_iter().rev() {
                xml.replace_range(faixa, tecla);
            }
        }
        Ok(())
    }

    pub fn vazio(&self) -> bool {
        self.contextos.is_empty() && self.mapeamentos.is_empty()
    }
}
fn bindings(xml: &str) -> Result<Element<'_>, String> {
    match extract_elements(xml)?.as_slice() {
        [root] if root.tag == "bindings" && root.open_end < root.text.len() => Ok(*root),
        _ => Err("config sem raiz <bindings>...</bindings>".into()),
    }
}

pub struct Sincronia {
    pub usados: usize,
    pub problemas: BTreeMap<PathBuf, Problema>,
}

/// O construtor da dylib chama antes de o jogo ler os INIs. As duas saídas ficam prontas antes de trocar o INI.
pub fn sincronizar(jogo: &Path, mods: &PastaMods) -> Result<Sincronia, String> {
    sincronizar_com_teclas(jogo, mods, BTreeMap::new)
}

pub fn sincronizar_com_teclas(
    jogo: &Path,
    mods: &PastaMods,
    teclas: impl FnOnce() -> BTreeMap<String, String>,
) -> Result<Sincronia, String> {
    match preparar_saida(jogo, mods, teclas) {
        Ok(r) => Ok(r),
        Err(e) => {
            if let Err(limpeza) = desativar_ini(jogo) {
                return Err(format!("{e}; {limpeza}"));
            }
            Err(e)
        }
    }
}

fn preparar_saida(
    jogo: &Path,
    mods: &PastaMods,
    teclas: impl FnOnce() -> BTreeMap<String, String>,
) -> Result<Sincronia, String> {
    let arquivos = arquivos(jogo, mods)?;
    let mut resultado = Sincronia {
        usados: 0,
        problemas: BTreeMap::new(),
    };
    if arquivos.is_empty() {
        desativar_ini(jogo)?;
        return Ok(resultado);
    }

    let ini_path = jogo.join(INI);
    let anterior = ler_ini_proprio(jogo)?;
    if ini_path.exists() && anterior.is_none() {
        return Err(format!(
            "{INI}: nome já usado por um arquivo do usuário / path already in use"
        ));
    }
    if let Some(concorrente) = ini_de_terceiro(&ini_path)? {
        return Err(format!("outro INI já define os arquivos de atalhos / another INI already sets the input files: {}", concorrente.display()));
    }
    let mut bindings = Bindings::default();
    for arquivo in arquivos {
        let problema = match bindings.incluir(&arquivo) {
            Ok(None) => {
                resultado.usados += 1;
                continue;
            }
            Ok(Some(problema)) => problema,
            Err(e) => Problema::Recusado(e),
        };
        if matches!(problema, Problema::Parcial(_)) {
            resultado.usados += 1;
        }
        resultado.problemas.insert(arquivo, problema);
    }
    if bindings.vazio() {
        resultado.usados = 0;
        desativar_ini(jogo)?;
        return Ok(resultado);
    }

    if !bindings.mapeamentos.is_empty() {
        bindings.aplicar_teclas_configuradas(&teclas())?;
    }

    let configs = jogo.join("r6/config");
    let contexto_mac = configs.join("inputContexts_mac.xml");
    let contexto = if contexto_mac.is_file() {
        contexto_mac
    } else {
        configs.join("inputContexts.xml")
    };
    let ler_base = |p: &Path| -> Result<String, String> {
        let texto = std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?;
        if texto.contains("<!-- input-loader:") {
            return Err(format!("{}: XML já mesclado na pasta original / input XML already merged in the original folder", p.display()));
        }
        Ok(texto)
    };
    let gerar = |p: &Path, tipo| {
        bindings
            .mesclar(&ler_base(p)?, tipo)
            .map(|(xml, _)| xml)
            .map_err(|e| format!("{}: {e}", p.display()))
    };
    let contextos = gerar(&contexto, Tipo::Contextos)?;
    let mapeamentos = gerar(&configs.join("inputUserMappings.xml"), Tipo::Mapeamentos)?;

    let ini = |slot| {
        format!("{MARCA}\n[Player/Input]\nInputContextFile = \"cache/BWMS-Input/{slot}/inputContexts.xml\"\nInputMappingFile = \"cache/BWMS-Input/{slot}/inputUserMappings.xml\"\n")
    };
    let atual = ['a', 'b']
        .into_iter()
        .find(|&slot| anterior.as_deref() == Some(ini(slot).as_str()));
    let arquivos_no_slot = |slot| {
        let pasta = jogo.join(PASTA_CACHE).join(format!("{slot}"));
        [
            (pasta.join("inputContexts.xml"), contextos.as_bytes()),
            (pasta.join("inputUserMappings.xml"), mapeamentos.as_bytes()),
        ]
    };
    if atual.is_some_and(|slot| {
        arquivos_no_slot(slot)
            .iter()
            .all(|(p, conteudo)| std::fs::read(p).is_ok_and(|lido| lido == *conteudo))
    }) {
        return Ok(resultado);
    }
    let destino = if atual == Some('a') { 'b' } else { 'a' };
    for (p, conteudo) in arquivos_no_slot(destino) {
        gravar_atomico(&p, conteudo).map_err(|e| format!("{}: {e}", p.display()))?;
    }
    gravar_atomico(&ini_path, ini(destino).as_bytes()).map_err(|e| format!("{INI}: {e}"))?;
    Ok(resultado)
}

fn ler_ini_proprio(jogo: &Path) -> Result<Option<String>, String> {
    match std::fs::read(jogo.join(INI)) {
        Ok(bytes) if bytes.starts_with(MARCA.as_bytes()) => {
            Ok(Some(String::from_utf8_lossy(&bytes).into_owned()))
        }
        Ok(_) => Ok(None),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{INI}: {e}")),
    }
}

fn desativar_ini(jogo: &Path) -> Result<(), String> {
    if ler_ini_proprio(jogo)?.is_some() {
        std::fs::remove_file(jogo.join(INI)).map_err(|e| format!("{INI}: {e}"))?;
    }
    Ok(())
}

fn ini_de_terceiro(ini: &Path) -> Result<Option<PathBuf>, String> {
    let Some(pasta) = ini.parent() else {
        return Ok(None);
    };
    let entradas = match std::fs::read_dir(pasta) {
        Ok(dir) => dir,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{}: {e}", pasta.display())),
    };
    let mut caminhos: Vec<PathBuf> = entradas
        .map(|e| e.map(|e| e.path()))
        .collect::<std::io::Result<_>>()
        .map_err(|e| format!("{}: {e}", pasta.display()))?;
    caminhos.sort();
    for caminho in caminhos {
        if caminho == ini
            || !caminho
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("ini"))
            || !caminho.is_file()
        {
            continue;
        }
        let bytes = std::fs::read(&caminho).map_err(|e| format!("{}: {e}", caminho.display()))?;
        let mut player_input = false;
        for linha in String::from_utf8_lossy(&bytes)
            .trim_start_matches('\u{feff}')
            .lines()
            .map(str::trim)
        {
            if let Some(secao) = linha.strip_prefix('[').and_then(|l| l.split(']').next()) {
                player_input = secao.trim().eq_ignore_ascii_case("Player/Input");
            } else if player_input
                && linha.split_once('=').is_some_and(|(chave, _)| {
                    ["InputContextFile", "InputMappingFile"]
                        .iter()
                        .any(|k| k.eq_ignore_ascii_case(chave.trim()))
                })
            {
                return Ok(Some(caminho));
            }
        }
    }
    Ok(None)
}

#[derive(Clone, Copy)]
struct Element<'a> {
    tag: &'a str,
    text: &'a str,
    start: usize,
    open_end: usize,
    close_start: usize,
}

impl<'a> Element<'a> {
    fn attribute(self, wanted: &str) -> Option<&'a str> {
        let mut rest = self.text[1 + self.tag.len()..self.open_end - 1].trim_start();
        while !rest.is_empty() && rest != "/" {
            let end = rest.find(|c: char| c.is_ascii_whitespace() || c == '=')?;
            let name = &rest[..end];
            rest = rest[end..].trim_start().strip_prefix('=')?.trim_start();
            let quote = rest.chars().next().filter(|q| matches!(q, '"' | '\''))?;
            rest = &rest[1..];
            let end = rest.find(quote)?;
            if name == wanted {
                return Some(&rest[..end]);
            }
            rest = rest[end + 1..].trim_start();
        }
        None
    }

    fn key(self) -> Option<&'a str> {
        self.attribute(match self.tag {
            "blend" => return None,
            "buttonGroup" => "id",
            "hold" | "multitap" | "repeat" | "toggle" | "acceptedEvents" => "action",
            _ => "name",
        })
    }

    fn children(self) -> &'a str {
        &self.text[self.open_end..self.close_start]
    }
}

/// Aplica em ordem de arquivo. O mesmo identificador recebe os filhos de append ou é substituído.
fn merge_into(base: &str, additions: &[&str]) -> Result<String, String> {
    let mut output = base.to_owned();
    for &text in additions {
        let nodes = extract_elements(text)?;
        let node = nodes.first().copied().ok_or("nó de entrada vazio")?;
        let root = bindings(&output)?;
        let offset = root.start + root.open_end;
        let mut end = root.start + root.close_start;
        let existing = match node.key() {
            Some(key) => extract_elements(root.children())?
                .into_iter()
                .find(|e| e.tag == node.tag && e.key() == Some(key)),
            None => None,
        };
        if let Some(previous) = existing {
            let start = offset + previous.start;
            if node
                .attribute("append")
                .is_some_and(|a| a.eq_ignore_ascii_case("true") || a == "1")
            {
                let children = node.children().trim();
                if !children.is_empty() {
                    if previous.open_end == previous.text.len() {
                        let tail = format!(">\n\t\t{children}\n\t</{}>", previous.tag);
                        output.replace_range(
                            start + previous.open_end - 2..start + previous.open_end,
                            &tail,
                        );
                    } else {
                        output.insert_str(
                            start + previous.close_start,
                            &format!("\n\t\t{children}\n\t"),
                        );
                    }
                }
                continue;
            }
            end -= previous.text.len();
            output.replace_range(start..start + previous.text.len(), "");
        }
        output.insert_str(end, &format!("\t{text}\n"));
    }
    let root = bindings(&output)?;
    let end = root.start + root.close_start;
    output.insert_str(
        end,
        &format!(
            "\t<!-- input-loader: {} node(s) de mods -->\n",
            additions.len()
        ),
    );
    Ok(output)
}

/// Elementos de topo e suas posições no texto original, ignorando comentários e instruções XML.
fn extract_elements(xml: &str) -> Result<Vec<Element<'_>>, String> {
    let mut cursor = 0;
    let mut output = Vec::new();
    let mut stack = Vec::new();
    while let Some(pos) = xml[cursor..].find('<') {
        let start = cursor + pos;
        let rest = &xml[start..];
        if let Some(end) = [("<!--", "-->"), ("<?", "?>"), ("<![CDATA[", "]]>")]
            .into_iter()
            .find_map(|(open, close)| rest.starts_with(open).then_some(close))
        {
            cursor = start
                + rest
                    .find(end)
                    .ok_or("comentário ou declaração XML incompleta")?
                + end.len();
            continue;
        }
        let mut quote = None;
        let end = rest
            .char_indices()
            .find_map(|(i, c)| {
                if let Some(q) = quote {
                    if c == q {
                        quote = None;
                    }
                } else if matches!(c, '"' | '\'') {
                    quote = Some(c);
                } else if c == '>' {
                    return Some(start + i + 1);
                }
                None
            })
            .ok_or("tag XML incompleta")?;
        cursor = end;
        let header = &xml[start + 1..end - 1];
        let name = header.trim_start_matches('/');
        let name_end = name
            .find(|c: char| c.is_ascii_whitespace() || c == '/')
            .unwrap_or(name.len());
        let tag = &name[..name_end];
        if tag.is_empty() || tag.starts_with('!') {
            return Err(format!("tag XML inválida: <{header}>"));
        }
        if header.starts_with('/') {
            let (expected, open, open_end) = stack
                .pop()
                .ok_or_else(|| format!("fechamento </{tag}> sem abertura"))?;
            if tag != expected {
                return Err(format!("esperava </{expected}>, encontrou </{tag}>"));
            }
            if stack.is_empty() {
                output.push(Element {
                    tag,
                    text: &xml[open..end],
                    start: open,
                    open_end: open_end - open,
                    close_start: start - open,
                });
            }
        } else if header.ends_with('/') {
            if stack.is_empty() {
                output.push(Element {
                    tag,
                    text: &xml[start..end],
                    start,
                    open_end: end - start,
                    close_start: end - start,
                });
            }
        } else {
            stack.push((tag, start, end));
        }
    }
    if let Some((tag, _, _)) = stack.last() {
        return Err(format!("falta </{tag}>"));
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ajuste_da_tecla_preserva_os_outros_botoes_e_atributos() {
        let mut bindings = Bindings {
            mapeamentos: vec![r#"<mapping name="Camera" type="Button">
  <button id='IK_J' overridableUI="CameraKey" />
  <button id="IK_K" overridableUI="OtherKey" />
  <button id="IK_A" />
  <button id="IK_X" overridableUI="CameraKey" />
</mapping>"#.into()],
            ..Bindings::default()
        };
        let teclas = BTreeMap::from([("CameraKey".into(), "IK_F8".into()), ("OtherKey".into(), r#"IK_bad""#.into())]);
        bindings.aplicar_teclas_configuradas(&teclas).unwrap();
        let xml = &bindings.mapeamentos[0];
        assert!(xml.contains(r#"id='IK_F8' overridableUI="CameraKey""#));
        assert!(xml.contains(r#"id="IK_F8" overridableUI="CameraKey""#));
        assert!(xml.contains(r#"id="IK_K" overridableUI="OtherKey""#));
        assert!(xml.contains(r#"id="IK_A""#));
    }

    #[test]
    fn boot_publica_os_dois_xml_preserva_os_originais_e_desativa_se_ficarem_sem_mod() {
        let jogo = std::env::temp_dir().join(format!("bwms-input-boot-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&jogo);
        let escrever = |arquivo: &str, texto: &str| {
            let p = jogo.join(arquivo);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, texto).unwrap();
            p
        };
        let ler = |p: &Path| std::fs::read_to_string(p).unwrap();
        let ler_cache =
            |slot: &str, arquivo: &str| ler(&jogo.join(PASTA_CACHE).join(slot).join(arquivo));
        let boot = || sincronizar_com_teclas(&jogo, &super::super::apply::ler_pasta_mods(&jogo), || {
            BTreeMap::from([("CameraKey".into(), "IK_F8".into())])
        });
        let orig =
            r#"<bindings><context name="Base"><include name="ConsoleBase"/></context></bindings>"#;
        let contextos_mac = escrever("r6/config/inputContexts_mac.xml", orig);
        let contextos = escrever("r6/config/inputContexts.xml", "<bindings/>");
        let mapeamentos = escrever("r6/config/inputUserMappings.xml", "<bindings></bindings>");
        let mod_arquivo = "Mods/Demo/kit/r6/input/demo.xml";
        let bom = escrever(
            mod_arquivo,
            r#"<bindings><context name="Base" append="true"><action name="A"/></context><mapping name="KeyA"><button id="IK_J" overridableUI="CameraKey"/></mapping></bindings>"#,
        );
        let quebrado = escrever("r6/input/ruim.xml", "<bindings><context></bindings>");
        let ini = jogo.join(INI);
        let r = boot().unwrap();
        assert_eq!(r.usados, 1);
        assert!(matches!(
            r.problemas.get(&quebrado),
            Some(Problema::Recusado(_))
        ));
        assert!(ler(&ini).contains("cache/BWMS-Input/a/inputContexts.xml"));
        let primeiro = ler_cache("a", "inputContexts.xml");
        assert!(primeiro.contains("ConsoleBase") && primeiro.contains("name=\"A\""));
        assert!(ler_cache("a", "inputUserMappings.xml").contains(r#"id="IK_F8" overridableUI="CameraKey""#));
        assert!(ler(&bom).contains(r#"id="IK_J" overridableUI="CameraKey""#));
        assert_eq!(ler(&contextos_mac), orig);
        assert_eq!(ler(&contextos), "<bindings/>");
        assert_eq!(ler(&mapeamentos), "<bindings></bindings>");
        boot().unwrap();
        assert!(ler(&ini).contains("cache/BWMS-Input/a/"));
        assert!(!jogo.join(PASTA_CACHE).join("b").exists());

        escrever(
            mod_arquivo,
            r#"<bindings><context name="Base" append="true"><action name="B"/></context></bindings>"#,
        );
        boot().unwrap();
        assert!(ler(&ini).contains("cache/BWMS-Input/b/"));
        assert_eq!(ler_cache("a", "inputContexts.xml"), primeiro);
        assert!(ler_cache("b", "inputContexts.xml").contains("name=\"B\""));
        assert!(!ler_cache("b", "inputUserMappings.xml").contains("KeyA"));

        let bloqueado = jogo.join(PASTA_CACHE).join("a/inputUserMappings.xml");
        std::fs::remove_file(&bloqueado).unwrap();
        std::fs::create_dir(&bloqueado).unwrap();
        escrever(
            mod_arquivo,
            r#"<bindings><context name="Base" append="true"><action name="C"/></context></bindings>"#,
        );
        assert!(boot().is_err());
        assert!(!ini.exists());
        assert!(ler_cache("b", "inputContexts.xml").contains("name=\"B\""));
        std::fs::remove_dir(bloqueado).unwrap();
        assert_eq!(boot().unwrap().usados, 1);
        assert!(ler_cache("a", "inputContexts.xml").contains("name=\"C\""));

        let terceiro = escrever(
            "engine/config/platform/mac/input_loader.ini",
            "[Player/Input]\nInputContextFile = \"cache/inputContexts.xml\"\n",
        );
        assert!(boot().err().unwrap().contains("input_loader.ini"));
        assert!(!ini.exists());
        assert!(ler(&terceiro).contains("cache/inputContexts.xml"));
        std::fs::remove_file(terceiro).unwrap();
        boot().unwrap();
        assert!(ini.exists());
        std::fs::remove_file(bom).unwrap();
        std::fs::remove_file(quebrado).unwrap();
        assert_eq!(boot().unwrap().usados, 0);
        assert!(!ini.exists());
        std::fs::remove_dir_all(jogo).unwrap();
    }

    #[test]
    fn extrai_self_closing_e_aninhado() {
        let xml = r#"
            <mapping name="A" type="Axis">
                <button id="IK_W"/>
            </mapping>
            <!-- c -->
            <preset name="P"/>
            <context name="C"><action/></context>
        "#;
        let els = extract_elements(xml).unwrap();
        let tags: Vec<&str> = els.iter().map(|e| e.tag).collect();
        assert_eq!(tags, vec!["mapping", "preset", "context"]);
        assert!(els[0].text.contains("IK_W"));
        assert!(els[1].text.ends_with("/>"));
    }

    #[test]
    fn merge_insere_antes_do_fecho() {
        let base = "<bindings>\n\t<mapping name=\"X\"/>\n</bindings>\n";
        let out = merge_into(base, &["<mapping name=\"Y\"/>"]).unwrap();
        assert!(out.find("name=\"Y\"").unwrap() < out.find("</bindings>").unwrap());
        assert!(out.find("name=\"X\"").unwrap() < out.find("name=\"Y\"").unwrap());
    }

    #[test]
    fn append_preserva_contexto_e_replacement_troca_somente_a_chave() {
        let base = r#"<bindings>
            <context name="VehicleDriveBase" test=">">
                <!-- <context name="ignore"/> </context> -->
                <include name="CameraMovement"/>
            </context>
            <context name="Other"/>
            <hold action="Keep"><old/></hold>
            <hold action="Change"><old/></hold>
        </bindings>"#;
        let additions = [
            r#"<context append = 'true' name='VehicleDriveBase'><action name="First"/></context>"#,
            r#"<context name="VehicleDriveBase" append="true"><action name="Second"/></context>"#,
            r#"<context name="Other" append="1"><action name="Third"/></context>"#,
            r#"<hold action="Change"><new/></hold>"#,
        ];
        let merged = merge_into(base, &additions).unwrap();
        let nodes = extract_elements(bindings(&merged).unwrap().children()).unwrap();
        let by_key = |key| {
            nodes
                .iter()
                .filter(|node| node.key() == Some(key))
                .map(|n| n.text)
                .collect::<Vec<_>>()
        };
        let vehicle = by_key("VehicleDriveBase");
        assert_eq!(vehicle.len(), 1);
        for expected in ["test=\">\"", "CameraMovement", "First", "Second"] {
            assert!(vehicle[0].contains(expected), "{vehicle:?}");
        }
        assert!(vehicle[0].find("First").unwrap() < vehicle[0].find("Second").unwrap());
        assert!(by_key("Other")[0].contains("Third"));
        assert!(by_key("Keep")[0].contains("<old/>"));
        assert_eq!(by_key("Change"), [r#"<hold action="Change"><new/></hold>"#]);
    }

    #[test]
    fn bindings_inner_pega_miolo() {
        let xml = "<?xml?>\n<bindings>\nMEIO\n</bindings>\n";
        assert_eq!(bindings(xml).unwrap().children().trim(), "MEIO");
    }
}
