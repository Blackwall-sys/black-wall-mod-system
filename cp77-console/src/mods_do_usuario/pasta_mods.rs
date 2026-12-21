//! A pasta `Mods/` ao lado do `Cyberpunk2077.app`: o usuário joga ali o que baixou (a pasta do mod como vem no zip, com ou sem a árvore do
//! Windows, ou arquivos soltos) e o BWMS acha as peças ao abrir o jogo: o `.archive` vai como clone APFS para a pasta que o próprio jogo
//! monta, `archive/Mac/mod/BWMS-Mods/` (`pasta_nativa`, scope 6, acima de `patch`/`ep1`/`content`), e o gancho do `InitializeArchives`
//! confere o que o jogo montou (`conferir_montagem`); o `.xl` nas tabelas de runtime de `red4ext/` (`preparar_no_boot`, pelo
//! escritor único do motor, `apply::gravar_tabelas_de_runtime`), o tweak no pipeline de tweaks (`pipeline::apply_mod_tweaks`, pela lista de
//! `tweaks`) e o `.reds` na compilação do lançamento (`reds`). O que entrou e o que ficou de fora vai para `Mods/BWMS-RELATORIO.txt`,
//! regravado a cada boot.
//!
//! Quando dois trazem a mesma coisa: a `Mods/` vence o jogo. Entre mods da `Mods/`, no `.archive`
//! e no `.xl` vence o que vem primeiro em ordem de caminho (o motor serve o archive carregado primeiro, e o `.xl` entra nas tabelas de trás para
//! frente porque nelas vence o que vem depois); para inverter, renomeia-se a pasta ou o arquivo solto. No tweak, os arquivos são aplicados
//! em ordem de caminho, cada um na vez da chamada (`tweakdb::FilaDeVez`), e no mesmo flat vale o aplicado por
//! último: a ordem de aplicação é a que deixa um mod usar o record que outro criou antes dele.
//!
//! Com o mod.io (`mod_io`): no `.archive` a `Mods/` vence o mod.io (o jogo monta o mod.io no fim do mesmo set de `archive/Mac/mod`, e o 1º
//! que tem o hash serve), e entre dois do mod.io vence o de `modID` menor. Os conflitos dos 2 caminhos saem pelo índice dos archives
//! (`conflitos`) no relatório, na aba Mods e no selo (quem perde recurso fica amarelo).

use crate::arquivos_do_jogo::MotivoDeAvisoPatchApp;
use super::mod_io::ModsDoModIo;
use super::pipeline::{AvisoDeVariante, ProblemaDaVariante};
use super::{ModStatus, MotivoLocalizado, TraducoesDosMotivos};
use crate::arquivos_do_jogo::Recusa;
use bwms_primitives::instalacao::apply::{self, PastaMods, TabelasDosXl, PASTA_MODS};
use bwms_primitives::instalacao::input::{self, Problema as ProblemaDeAtalho};
use bwms_primitives::instalacao::xl_no_jogo::{ConflitoDeTag, Motivo, PlanoDoJogo, CONFIG_TAGS_DE_ROUPA};
use bwms_primitives::slots_cabelo::{self, AlvoDeCabelo, Corpo};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Component, Path, PathBuf};
use std::sync::{Mutex, PoisonError};

/// O relatório para o usuário, na raiz da `Mods/`. A varredura não o conta como mod.
const RELATORIO: &str = "BWMS-RELATORIO.txt";

/// Pastas da árvore do jogo em que um `.yaml` solto não é tweak (configuração de plugin, de mod Lua, do motor).
const ARVORES_DO_JOGO: [&str; 5] = ["archive", "bin", "engine", "r6", "red4ext"];

/// A pasta `Mods/` do jogo.
pub(crate) fn pasta(jogo: impl AsRef<Path>) -> PathBuf {
    jogo.as_ref().join(PASTA_MODS)
}

/// O que o BWMS faz com um arquivo da `Mods/`. Os outros tipos ficam onde estão, sem linha no relatório.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tipo {
    Archive,
    Xl,
    Tweak,
    Reds,
    Input,
    Lua,
    Dll,
}

/// O tipo de um arquivo da `Mods/` pelo caminho dentro dela. O `.reds` compara a extensão exata, como o `scc` ao andar uma pasta: `X.REDS` não
/// compila no Windows e não entra aqui. O tweak (a regra única de extensão, `bwms_primitives::formato_tweak`) conta debaixo de `r6/tweaks/`
/// ou solto fora das árvores do jogo (`ARVORES_DO_JOGO`): um `.yaml` de `bin/` ou `red4ext/` é configuração de outro programa, e o parser de
/// tweak o leria como record.
fn tipo(rel: &Path) -> Option<Tipo> {
    let ext = rel.extension()?.to_str()?;
    let e = |x: &str| ext.eq_ignore_ascii_case(x);
    if e("archive") {
        Some(Tipo::Archive)
    } else if e("xl") {
        Some(Tipo::Xl)
    } else if ext == "reds" {
        Some(Tipo::Reds)
    } else if e("xml") && input::eh_xml_de_mod(rel) {
        Some(Tipo::Input)
    } else if e("lua") {
        Some(Tipo::Lua)
    } else if e("dll") {
        Some(Tipo::Dll)
    } else if bwms_primitives::formato_tweak(ext).is_some() && tweak_no_lugar(rel) {
        Some(Tipo::Tweak)
    } else {
        None
    }
}

/// `rel` está debaixo de `r6/tweaks/` ou fora das árvores do jogo, sem distinguir caixa (o APFS padrão também não distingue).
fn tweak_no_lugar(rel: &Path) -> bool {
    let pastas: Vec<String> = rel
        .parent()
        .map(|p| p.components().filter_map(|c| matches!(c, Component::Normal(_)).then(|| c.as_os_str().to_string_lossy().to_ascii_lowercase())).collect())
        .unwrap_or_default();
    pastas.windows(2).any(|w| w[0] == "r6" && w[1] == "tweaks") || !pastas.iter().any(|p| ARVORES_DO_JOGO.contains(&p.as_str()))
}

/// A `Mods/` lida no `on_load` (`ler_no_boot`) antes da compilação dos `.reds`: a lista que a compilação pede (`reds`) e a varredura, as
/// tabelas e o relatório de `preparar_no_boot` saem da mesma andada. `preparar` a tira daqui; depois do boot, quem pede uma lista anda a
/// pasta de novo (o vigia dos scripts, a recarga dos tweaks).
static LEITURA_DO_BOOT: Mutex<Option<PastaMods>> = Mutex::new(None);

fn leitura_do_boot() -> std::sync::MutexGuard<'static, Option<PastaMods>> {
    LEITURA_DO_BOOT.lock().unwrap_or_else(PoisonError::into_inner)
}

/// No `on_load`, antes da compilação dos `.reds` (`scripts::compilacao_no_lancamento`): lê a `Mods/` uma vez para ela e para
/// `preparar_no_boot`.
pub(crate) fn ler_no_boot() {
    let Some(jogo) = crate::arquivos_do_jogo::game_dir_from_dylib() else { return };
    *leitura_do_boot() = Some(apply::ler_pasta_mods(Path::new(&jogo)));
}

/// A leitura do boot, se for a de `raiz`, sai de `LEITURA_DO_BOOT`.
fn tirar_leitura_do_boot(raiz: &Path) -> Option<PastaMods> {
    let mut leitura = leitura_do_boot();
    if leitura.as_ref().is_some_and(|p| p.raiz == raiz) {
        leitura.take()
    } else {
        None
    }
}

/// Os arquivos de `raiz` do tipo `t`, em ordem de caminho (a travessia da `Mods/`, `apply::arquivos_da_pasta_mods`, ou a leitura do boot
/// quando ela é de `raiz`).
fn do_tipo(raiz: &Path, t: Tipo) -> Vec<PathBuf> {
    let filtrar = |arquivos: &[PathBuf]| arquivos.iter().filter(|p| p.strip_prefix(raiz).ok().and_then(tipo) == Some(t)).cloned().collect();
    if let Some(lida) = leitura_do_boot().as_ref().filter(|p| p.raiz == raiz) {
        return filtrar(&lida.arquivos);
    }
    filtrar(&apply::ler_mods_da_raiz(raiz).arquivos)
}

/// Todo `.archive` debaixo de `raiz`, na ordem de carga.
pub(crate) fn archives(raiz: &Path) -> Vec<PathBuf> {
    do_tipo(raiz, Tipo::Archive)
}

/// Todo `.reds` debaixo de `raiz`, em ordem de caminho e com as exclusões da travessia da `Mods/` (`apply::arquivos_da_pasta_mods`: nome que
/// começa com ponto, link simbólico e pasta que não se lê ficam de fora): a lista que a compilação do lançamento leva ao compilador.
pub(crate) fn reds(raiz: &Path) -> Vec<PathBuf> {
    do_tipo(raiz, Tipo::Reds)
}

/// Os tweaks de `raiz` (`tipo`), em ordem de caminho: a ordem em que `pipeline::apply_mod_tweaks` os aplica.
pub(crate) fn tweaks(raiz: &Path) -> Vec<PathBuf> {
    do_tipo(raiz, Tipo::Tweak)
}

/// Os tweaks que a varredura do boot achou, sem varrer de novo: o hot reload (`pipeline::hot_reload_tick`) confere o mtime deles na thread do
/// jogo a cada ~10 s, e a varredura inteira da `Mods/` cresce com o número de arquivos de todos os mods. Tweak novo entra na recarga
/// (`pipeline::recarregar_tweaks`, que varre) ou no boot seguinte.
pub(crate) fn tweaks_do_boot() -> Vec<PathBuf> {
    estado().relatorio.as_ref().map(|r| r.mods.iter().flat_map(|m| m.tweaks.iter().cloned()).collect()).unwrap_or_default()
}

/// Um mod da `Mods/`: a pasta de 1º nível, ou o arquivo solto direto nela, com os arquivos por tipo em ordem de caminho.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct ModDaPasta {
    pub(crate) nome: String,
    pub(crate) archives: Vec<PathBuf>,
    pub(crate) xls: Vec<PathBuf>,
    pub(crate) tweaks: Vec<PathBuf>,
    pub(crate) reds: Vec<PathBuf>,
    pub(crate) atalhos: Vec<PathBuf>,
    pub(crate) luas: usize,
    pub(crate) dlls: Vec<PathBuf>,
    frameworks_windows: Vec<(PathBuf, &'static str)>,
}

/// Os mods de `pasta`, na ordem de carga. Os arquivos de um mod vêm juntos na ordem de caminho (todo caminho entre dois `<mod>/…` também
/// começa com `<mod>/`), então o mod que vem antes carrega todos os archives dele antes do seguinte.
pub(crate) fn varrer(pasta: &PastaMods) -> Vec<ModDaPasta> {
    let mut mods: Vec<ModDaPasta> = Vec::new();
    for p in &pasta.arquivos {
        let Ok(rel) = p.strip_prefix(&pasta.raiz) else { continue };
        let Some(primeiro) = rel.components().next() else { continue };
        let nome = primeiro.as_os_str().to_string_lossy().into_owned();
        if nome == RELATORIO && rel.components().count() == 1 {
            continue;
        }
        if mods.last().map_or(true, |m| m.nome != nome) {
            mods.push(ModDaPasta { nome, ..ModDaPasta::default() });
        }
        let t = tipo(rel);
        let Some(m) = mods.last_mut() else { continue };
        match t {
            Some(Tipo::Archive) => m.archives.push(p.clone()),
            Some(Tipo::Xl) => m.xls.push(p.clone()),
            Some(Tipo::Tweak) => m.tweaks.push(p.clone()),
            Some(Tipo::Reds) => m.reds.push(p.clone()),
            Some(Tipo::Input) => m.atalhos.push(p.clone()),
            Some(Tipo::Lua) => m.luas += 1,
            Some(Tipo::Dll) => m.dlls.push(p.clone()),
            None => {}
        }
    }
    for (p, framework) in &pasta.frameworks_windows {
        let Ok(rel) = p.strip_prefix(&pasta.raiz) else { continue };
        let Some(primeiro) = rel.components().next() else { continue };
        let nome = primeiro.as_os_str().to_string_lossy();
        if let Some(m) = mods.iter_mut().find(|m| m.nome == nome) {
            m.frameworks_windows.push((p.clone(), framework));
        } else {
            mods.push(ModDaPasta {
                nome: nome.into_owned(),
                frameworks_windows: vec![(p.clone(), framework)],
                ..ModDaPasta::default()
            });
        }
    }
    mods
}

/// O que o boot fez com as tabelas de `red4ext/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Tabelas {
    /// Regravadas; os avisos do parse de cada `.xl` (`XlFile::issues` e o `.xl` que ficou fora) começam pelo caminho dele no jogo. O que o
    /// BWMS ainda não aplica vem à parte, em `TabelasDosXl::sem_efeito_no_bwms` e `secoes_sem_efeito`.
    Gravadas { tabelas: TabelasDosXl, avisos: Vec<String> },
    /// O texto do erro, com a ação.
    Falhou(String),
}

/// Regrava as tabelas de runtime com os `.xl` da `Mods/` pelo escritor único do motor (`apply::gravar_tabelas_de_runtime`).
fn gravar_tabelas(jogo: &Path, pasta: &PastaMods) -> Tabelas {
    match apply::gravar_tabelas_de_runtime(jogo, pasta) {
        Ok((tabelas, avisos)) => Tabelas::Gravadas { tabelas, avisos },
        Err(e) => Tabelas::Falhou(e.to_string()),
    }
}

/// Os tweaks de `mods` que o pipeline lê e não aplica, com o motivo: o parser da aplicação (`tweakdb::ops_do_arquivo`), sem o jogo.
fn tweaks_recusados(mods: &[ModDaPasta]) -> Vec<(PathBuf, String)> {
    mods.iter()
        .flat_map(|m| &m.tweaks)
        .filter_map(|p| crate::tweakdb::ops_do_arquivo(&p.to_string_lossy(), || false).err().map(|e| (p.clone(), e)))
        .collect()
}

/// Origens exibidas na aba Mods.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Caminho {
    Mods,
    ModIo,
    Manual,
    Plugin,
}

impl Caminho {
    /// O nome do caminho no relatório e na aba.
    pub(crate) fn nome(self) -> &'static str {
        match self {
            Caminho::Mods => "Mods",
            Caminho::ModIo => "mod.io",
            Caminho::Manual => "archive/Mac/mod, r6/scripts ou red4ext/plugins",
            Caminho::Plugin => "red4ext/plugins",
        }
    }
}

/// Dois mods que trazem o mesmo recurso no `.archive`: dois da `Mods/`, um da `Mods/` e um do mod.io, ou dois do mod.io.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Conflito {
    /// O que carrega primeiro e serve o recurso.
    pub(crate) vence: String,
    pub(crate) perde: String,
    /// Recursos que os dois trazem.
    pub(crate) recursos: usize,
    pub(crate) vence_no: Caminho,
    pub(crate) perde_no: Caminho,
}

impl Conflito {
    /// O motivo do amarelo de quem perde: o recurso que ele traz não entra.
    pub(crate) fn motivo_de_quem_perde_localizado(&self) -> MotivoLocalizado {
        let (v, n, c) = (&self.vence, self.recursos, self.vence_no.nome());
        MotivoLocalizado::bilingue([
            format!("perde {n} recurso(s) para {v} ({c}) no .archive"),
            format!("loses {n} resource(s) to {v} ({c}) in archives"),
            format!("有 {n} 个 .archive 资源发生冲突，优先使用 {v}（{c}）中的资源。"),
        ])
    }

    /// A linha do relatório: quem vence, pela regra medida, e o que o usuário faz para inverter. `solto` diz se o mod da `Mods/` é um arquivo
    /// solto na raiz dela.
    fn linha_do_relatorio(&self, solto: impl Fn(&str) -> bool) -> String {
        let (v, p, n) = (&self.vence, &self.perde, self.recursos);
        let (cv, cp) = (self.vence_no.nome(), self.perde_no.nome());
        match (self.vence_no, self.perde_no) {
            (Caminho::Mods, Caminho::Mods) => {
                let (renomeie, rename) = match (solto(v), solto(p)) {
                    (false, false) => ("renomeie a pasta", "rename the folder"),
                    (true, true) => ("renomeie o arquivo", "rename the file"),
                    _ => ("renomeie a pasta ou o arquivo", "rename the folder or the file"),
                };
                format!("{v} x {p}: {n} recurso(s) em comum, vence {v}; para inverter, {renomeie} / {n} shared resource(s), {v} wins; to swap, {rename}")
            }
            // O mod.io entra depois de toda a `archive/Mac/mod` (onde fica a `BWMS-Mods`), no mesmo set: o 1º que tem o hash serve.
            (Caminho::Mods, Caminho::ModIo) => format!(
                "{v} ({cv}) x {p} ({cp}): {n} recurso(s) em comum, vence {v}: no .archive a pasta Mods vence o mod.io; para o mod.io vencer, tire \
                 o mod da pasta Mods / {n} shared resource(s), {v} wins: in archives the Mods folder beats mod.io; for the mod.io mod to win, take \
                 the mod out of the Mods folder"
            ),
            // Entre dois do mod.io o jogo monta por `modID` crescente: a ordem não se troca, só desligando um no menu.
            _ => format!(
                "{v} ({cv}) x {p} ({cp}): {n} recurso(s) em comum, vence {v}: entre mods do mod.io vence o de id menor; para inverter, desligue \
                 {v} no menu Mods do jogo / {n} shared resource(s), {v} wins: between mod.io mods the lower id wins; to swap, disable {v} in the \
                 game's Mods menu"
            ),
        }
    }
}

#[derive(Default)]
struct AnaliseDosArchives {
    conflitos: Vec<Conflito>,
    penteados: Vec<(String, AlvoDeCabelo)>,
}

/// Os pares de `mods` (caminho, nome e archives, na ordem de carga: a `Mods/` antes do mod.io) que trazem o mesmo recurso, pelo hash de
/// caminho do índice (`arquivos_do_jogo::hashes_do_archive`, sem ler os dados): quantos recursos cada par divide e quem vence, o que carrega
/// primeiro. O recurso repetido dentro de um mod não conta, e o archive que o motor não monta não disputa nada.
/// Na mesma leitura, identifica os penteados aos quais os arquivos montados de Mods/ se referem.
fn analisar_archives(mods: &[(Caminho, String, Vec<PathBuf>)]) -> AnaliseDosArchives {
    let mut dono: HashMap<u64, usize> = HashMap::new();
    let mut pares: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    let mut analise = AnaliseDosArchives::default();
    for (i, (origem, nome, archives)) in mods.iter().enumerate() {
        let deste: HashSet<u64> = archives.iter().filter_map(|a| crate::arquivos_do_jogo::hashes_do_archive(a)).flatten().collect();
        if *origem == Caminho::Mods && !deste.is_empty() {
            analise.penteados.extend(slots_cabelo::detectar(|hash| deste.contains(&hash)).map(|alvo| (nome.clone(), alvo)));
        }
        for h in deste {
            match dono.get(&h) {
                Some(&primeiro) => *pares.entry((primeiro, i)).or_default() += 1,
                None => {
                    dono.insert(h, i);
                }
            }
        }
    }
    analise.conflitos = pares
        .into_iter()
        .filter_map(|((v, p), recursos)| {
            let (vence_no, vence, _) = mods.get(v)?;
            let (perde_no, perde, _) = mods.get(p)?;
            Some(Conflito { vence: vence.clone(), perde: perde.clone(), recursos, vence_no: *vence_no, perde_no: *perde_no })
        })
        .collect();
    analise
}

/// Compara os archives manuais no disco com os da Mods/ e com os do mod.io habilitados.
fn avisos_de_archives_manuais(
    jogo: &Path,
    manuais: Vec<PathBuf>,
    mods: &[(Caminho, String, Vec<PathBuf>)],
    trocas: &HashMap<PathBuf, PathBuf>,
    reaproveitados: &HashMap<PathBuf, PathBuf>,
) -> Vec<(Caminho, PathBuf, MotivoLocalizado)> {
    use super::pasta_nativa::archives_iguais;

    let mut por_tamanho: BTreeMap<u64, Vec<PathBuf>> = BTreeMap::new();
    for caminho in manuais {
        let Ok(meta) = caminho.symlink_metadata() else { continue };
        if meta.is_file() {
            por_tamanho.entry(meta.len()).or_default().push(caminho);
        }
    }
    if por_tamanho.is_empty() {
        return Vec::new();
    }
    let mut por_recurso: HashMap<u64, Vec<&Path>> = HashMap::new();
    for caminho in por_tamanho.values().flatten() {
        let recursos: HashSet<u64> = crate::arquivos_do_jogo::hashes_do_archive(caminho).into_iter().flatten().collect();
        for recurso in recursos {
            por_recurso.entry(recurso).or_default().push(caminho);
        }
    }
    let raiz_mods = pasta(jogo);
    let mut avisos = Vec::new();
    for (caminho, nome, archives) in mods {
        for origem in archives {
            let destino = match caminho {
                Caminho::Mods => raiz_mods.join(nome),
                Caminho::ModIo => origem.clone(),
                _ => continue,
            };
            let efetivo = trocas.get(origem).unwrap_or(origem);
            let Ok(meta) = efetivo.metadata() else { continue };
            let fonte = match caminho {
                Caminho::ModIo => Path::new(origem.file_name().unwrap_or_default()),
                _ => origem.strip_prefix(jogo).unwrap_or(origem),
            }.display();
            let recursos: HashSet<u64> = crate::arquivos_do_jogo::hashes_do_archive(efetivo).into_iter().flatten().collect();
            let mut em_comum: BTreeMap<&Path, usize> = BTreeMap::new();
            for recurso in recursos {
                if let Some(candidatos) = por_recurso.get(&recurso) {
                    for &caminho in candidatos {
                        *em_comum.entry(caminho).or_default() += 1;
                    }
                }
            }
            let foi_reutilizado = |copia: &Path| reaproveitados.get(origem).is_some_and(|manual| manual == copia);
            let iguais = por_tamanho.get(&meta.len()).into_iter().flatten()
                .filter(|copia| foi_reutilizado(copia) || archives_iguais(efetivo, copia, meta.len()).unwrap_or(false));
            for copia in iguais {
                em_comum.remove(copia.as_path());
                let manual = copia.strip_prefix(jogo).unwrap_or(copia).display();
                let textos = if foi_reutilizado(copia) {
                    [
                        format!("Archive manual reutilizado: {manual} fornece o mesmo conteúdo de {fonte}."),
                        format!("Manual archive reused: {manual} provides the same content as {fonte}."),
                        format!("已复用手动安装的归档：{manual} 与 {fonte} 的内容完全相同。"),
                    ]
                } else {
                    [
                        format!("Archive duplicado: {fonte} e {manual} têm conteúdo idêntico."),
                        format!("Duplicate archive: {fonte} and {manual} have identical contents."),
                        format!("重复归档：{fonte} 与 {manual} 的内容完全相同。"),
                    ]
                };
                avisos.push((*caminho, destino.clone(), MotivoLocalizado::bilingue(textos)));
            }
            for (copia, n) in em_comum {
                let manual = copia.strip_prefix(jogo).unwrap_or(copia).display();
                let textos = if *caminho == Caminho::ModIo {
                    [
                        format!("{fonte} e {manual} têm {n} recurso(s) em comum no disco. Se os dois forem montados, o archive manual tem prioridade nas buscas comuns."),
                        format!("{fonte} and {manual} share {n} resource(s) on disk. If both mount, the manual archive takes priority in standard lookups."),
                        format!("磁盘上的 {fonte} 与 {manual} 共有 {n} 个资源。若两者均已挂载，常规查找会优先使用手动安装的归档。"),
                    ]
                } else {
                    [
                        format!("{fonte} e {manual} têm {n} recurso(s) em comum. Confira qual arquivo você quer manter."),
                        format!("{fonte} and {manual} share {n} resource(s). Check which archive you want to keep."),
                        format!("{fonte} 与 {manual} 共有 {n} 个资源。请确认要保留哪个归档。"),
                    ]
                };
                avisos.push((*caminho, destino.clone(), MotivoLocalizado::bilingue(textos)));
            }
        }
    }
    avisos
}

/// O relatório da `Mods/` de um boot.
#[derive(Debug)]
struct Relatorio {
    raiz: PathBuf,
    mods: Vec<ModDaPasta>,
    tabelas: Tabelas,
    /// Os tweaks que não viram operação (`tweaks_recusados`), com o erro.
    tweaks_recusados: Vec<(PathBuf, String)>,
    atalhos: Option<Result<BTreeMap<PathBuf, ProblemaDeAtalho>, String>>,
    /// `None` até a carga dos `.archive` (`conferir_montagem`); depois, os que a sincronização recusou.
    recusados: Option<Vec<(PathBuf, Recusa)>>,
    /// A sincronização com a pasta nativa do jogo (`pasta_nativa::sincronizar`), do `on_load`.
    nativa: Option<super::pasta_nativa::Sincronia>,
    /// Depois da carga: os `.archive` aceitos que o jogo não montou, com o motivo.
    fora_do_jogo: Vec<(PathBuf, super::pasta_nativa::MotivoDeFora)>,
    /// Cada `.xl` cujo `factories` o jogo não aplica, ou não todo, com o motivo (`factories_sem_efeito`): o mod fica amarelo.
    factories_sem_efeito: Vec<(PathBuf, Motivo)>,
    /// Os CSVs das configurações entregues, a conferir quando o jogo terminar de montar seu depot.
    factories_a_conferir: Vec<(PathBuf, Vec<String>)>,
}

impl Relatorio {
    fn motivo_de_atalho(&self, arquivo: &Path) -> Option<(bool, MotivoLocalizado)> {
        let problema = match self.atalhos.as_ref()? {
            Ok(problemas) => Some(problemas.get(arquivo)?),
            Err(_) => None,
        };
        let caminho = arquivo.strip_prefix(&self.raiz).unwrap_or(arquivo);
        Some((matches!(problema, Some(ProblemaDeAtalho::Parcial(_))), motivo_de_atalho(caminho, problema)))
    }

    fn archive_fora(&self, caminho: &Path) -> bool {
        self.recusados.iter().flatten().any(|(p, _)| p == caminho)
            || self.fora_do_jogo.iter().any(|(p, _)| p == caminho)
    }

    fn colisao_de_archive(&self, arquivo: &Path) -> Option<&super::pasta_nativa::ColisaoDeNome> {
        self.nativa.as_ref()?.colisoes_de_nome.iter().find(|c| c.arquivo == arquivo)
    }

    fn motivo_da_colisao(&self, colisao: &super::pasta_nativa::ColisaoDeNome) -> MotivoLocalizado {
        let relativo = |p: &Path| p.strip_prefix(&self.raiz).unwrap_or(p).display().to_string();
        let primeiro = relativo(&colisao.primeiro);
        let (rotulos, textos) = if colisao.identico {
            (["reaproveitado", "reused", "已复用"], [
                format!("cópia idêntica. O BWMS usa {primeiro}."),
                format!("identical copy. BWMS uses {primeiro}."),
                format!("文件内容相同。BWMS 使用 {primeiro}。"),
            ])
        } else {
            (["recusado", "refused", "已拒绝"], [
                format!("mesmo nome de {primeiro}, que tem prioridade na ordem de carga."),
                format!("same filename as {primeiro}, which comes first in the load order."),
                format!("与 {primeiro} 同名。该文件在加载顺序中优先。"),
            ])
        };
        motivo_de_arquivo(&relativo(&colisao.arquivo), rotulos, textos.each_ref().map(String::as_str))
    }

    /// Cada mod com os archives que o motor montou, na ordem de carga.
    fn aceitos(&self) -> Vec<(Caminho, String, Vec<PathBuf>)> {
        self.mods.iter().map(|m| {
            let archives = m.archives.iter()
                .filter(|a| !self.archive_fora(a) && !self.colisao_de_archive(a).is_some_and(|c| c.identico))
                .cloned().collect();
            (Caminho::Mods, m.nome.clone(), archives)
        }).collect()
    }
}

fn motivo_de_atalho(caminho: &Path, problema: Option<&ProblemaDeAtalho>) -> MotivoLocalizado {
    let textos = match problema {
        Some(ProblemaDeAtalho::Recusado(erro)) => [
            format!("BWMS não leu o XML de atalhos ({erro})"),
            format!("BWMS could not read the input XML ({erro})"),
            format!("BWMS 无法读取快捷键 XML（{erro}）"),
        ],
        Some(ProblemaDeAtalho::SemAtalhos(tags)) if tags.is_empty() => [
            "XML sem atalhos reconhecidos".into(),
            "Input XML has no recognized bindings".into(),
            "快捷键 XML 中没有可识别的绑定".into(),
        ],
        Some(ProblemaDeAtalho::SemAtalhos(tags) | ProblemaDeAtalho::Parcial(tags)) => {
            let tags = tags.join(", ");
            [
                format!("tags de atalhos ignoradas ({tags})"),
                format!("input tags skipped ({tags})"),
                format!("已跳过快捷键标签（{tags}）"),
            ]
        }
        None => [
            "BWMS não publicou os atalhos. Consulte a seção Atalhos do relatório.".into(),
            "BWMS did not publish these bindings. See the Input section of the report.".into(),
            "BWMS 未发布这些快捷键。请查看报告中的快捷键部分。".into(),
        ],
    };
    MotivoLocalizado::com_contexto(&caminho.display().to_string(), textos.each_ref().map(String::as_str))
}

/// O relatório do boot, as seções que outras partes do runtime acrescentaram (`anexar_ao_relatorio`), os mods do mod.io e os conflitos dos
/// 2 caminhos. Os do mod.io e os conflitos existem também sem a pasta `Mods/` (o selo e a aba os mostram; o relatório não cria a pasta).
struct Estado {
    plugins: Vec<super::plugins::EstadoDePlugin>,
    relatorio: Option<Relatorio>,
    secoes: Vec<(String, Vec<String>)>,
    requisitos: Vec<(Option<PathBuf>, MotivoLocalizado)>,
    modio: ModsDoModIo,
    /// `None` até a carga dos `.archive` e a leitura dos índices dos aceitos.
    conflitos: Option<Vec<Conflito>>,
    archives_manuais: Vec<(PathBuf, CorDoMod, Option<MotivoLocalizado>)>,
    avisos_de_archives_manuais: Vec<(Caminho, PathBuf, MotivoLocalizado)>,
    penteados: Vec<(String, AlvoDeCabelo)>,
    opcoes_cabelo: BTreeMap<PathBuf, super::trocas_de_cabelo::OpcaoDeTroca>,
    slots_ausentes: BTreeSet<(PathBuf, String)>,
    avisos_de_variantes: BTreeSet<AvisoDeVariante>,
}

/// Escrito pelo `on_load` (`preparar_no_boot`), pelo gancho do `InitializeArchives` (`conferir_montagem`), pela thread dos conflitos e por
/// `anexar_ao_relatorio`; cada escritor publica tudo o que já se sabe (`publicar`).
static ESTADO: Mutex<Estado> = Mutex::new(Estado {
    plugins: Vec::new(),
    relatorio: None, secoes: Vec::new(), requisitos: Vec::new(), modio: ModsDoModIo::vazio(), conflitos: None, slots_ausentes: BTreeSet::new(),
    archives_manuais: Vec::new(),
    avisos_de_variantes: BTreeSet::new(),
    avisos_de_archives_manuais: Vec::new(),
    penteados: Vec::new(),
    opcoes_cabelo: BTreeMap::new(),
});

fn estado() -> std::sync::MutexGuard<'static, Estado> {
    ESTADO.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(crate) fn publicar_avisos_de_roupa(ausentes: BTreeSet<(PathBuf, String)>, variantes: BTreeSet<AvisoDeVariante>) {
    let mut e = estado();
    if e.slots_ausentes != ausentes || e.avisos_de_variantes != variantes {
        e.slots_ausentes = ausentes;
        e.avisos_de_variantes = variantes;
        publicar(&e);
    }
}

/// Acrescenta ao relatório da `Mods/` a seção `secao` com `linhas` (cada uma em PT-BR e inglês, `"<pt> / <en>"`), no lugar da seção de mesmo
/// título que já estiver lá, e regrava o arquivo; antes da 1ª gravação do boot (`preparar_no_boot`), a seção espera e entra nela. É a porta
/// das seções `Scripts` (a compilação dos `.reds` da `Mods/`, que sai de `reds`) e `Recursos` (o patch de recurso que o depot não tem,
/// `arquivos_do_jogo::carregar_tabela_de_patches`).
pub(crate) fn anexar_ao_relatorio(secao: &str, linhas: &[String]) {
    let mut e = estado();
    anexar(&mut e.secoes, secao, linhas);
    publicar(&e);
}

const VALIDACAO_DOS_SCRIPTS: &str = "Validação de scripts / Script validation";

pub(crate) fn registrar_falha_na_validacao_dos_scripts(erros: &[String]) -> std::io::Result<()> {
    let Some(jogo) = crate::arquivos_do_jogo::game_dir_from_dylib() else { return Ok(()) };
    gravar_falha_na_validacao_dos_scripts(&mut estado(), Path::new(&jogo), erros)
}

fn gravar_falha_na_validacao_dos_scripts(e: &mut Estado, jogo: &Path, erros: &[String]) -> std::io::Result<()> {
    let mut linhas = vec!["O motor recusou o bundle de scripts. / The game rejected the script bundle.".into()];
    linhas.extend(erros.iter().map(|erro| format!("  {erro}")));
    anexar(&mut e.secoes, VALIDACAO_DOS_SCRIPTS, &linhas);
    if e.relatorio.is_some() {
        publicar_com_resultado(e)
    } else {
        gravar_relatorio_breve(jogo, None, &e.plugins, &e.secoes)
    }
}

/// O boot pode parar no cache antes de preparar a lista de mods. Grave as causas
/// coletadas sem aplicar tweaks, montar archives ou executar os plugins.
pub(crate) fn gravar_relatorio_do_boot_interrompido(jogo: &Path, motivo: &str) -> std::io::Result<()> {
    let secoes = estado().secoes.clone();
    let plugins = super::plugins::plugins_incompativeis(&jogo.join("red4ext/plugins"));
    gravar_relatorio_breve(jogo, Some(motivo), &plugins, &secoes)
}

fn gravar_relatorio_breve(
    jogo: &Path,
    interrupcao: Option<&str>,
    plugins: &[super::plugins::EstadoDePlugin],
    secoes: &[(String, Vec<String>)],
) -> std::io::Result<()> {
    let raiz = pasta(jogo);
    std::fs::create_dir_all(&raiz)?;
    let mut texto = format!("BWMS {}\n", crate::BWMS_VERSION);
    if let Some(motivo) = interrupcao {
        texto.push_str(&format!("\n[Inicialização interrompida / Startup interrupted]\n{motivo}\n"));
    }
    escrever_estado_dos_plugins(&mut texto, plugins);
    escrever_secoes_do_relatorio(&mut texto, secoes);
    let texto = sem_caminho_da_maquina(&texto, Some(jogo), super::mod_io::home().as_deref());
    std::fs::write(raiz.join(RELATORIO), texto)
}

pub(super) fn publicar_requisitos(requisitos: Vec<(Option<PathBuf>, MotivoLocalizado)>) {
    let mut e = estado();
    let linhas: Vec<_> = requisitos.iter().map(|(_, m)| m.original.clone()).collect::<BTreeSet<_>>().into_iter().collect();
    anexar(&mut e.secoes, "Dependências de scripts / Script dependencies", &linhas);
    e.requisitos = requisitos;
    publicar(&e);
}

#[cfg(feature = "lua")]
pub(crate) fn republicar_estados() {
    publicar(&estado());
}

#[cfg(feature = "lua")]
fn aplicar_diagnosticos_lua(
    jogo: &Path,
    mods: &[ModDaPasta],
    diagnosticos: &crate::mods_lua::diagnostico::Diagnosticos,
    luzes: &mut EstadosDosMods,
) {
    use crate::mods_lua::{diagnostico::INIT, PASTA_DOS_MODS_LUA};

    let mods_raiz = pasta(jogo);
    let cet_raiz = jogo.join(PASTA_DOS_MODS_LUA);
    for (dir, falhas) in diagnosticos {
        let pacote = dir.strip_prefix(&mods_raiz).ok().and_then(|rel| rel.iter().next());
        let raiz = if let Some(nome) = pacote {
            mods_raiz.join(nome)
        } else if dir.parent() == Some(cet_raiz.as_path()) {
            dir.clone()
        } else {
            continue;
        };
        luzes.marcar(&raiz, CorDoMod::Verde, "");
        if falhas.is_empty() {
            continue;
        }
        let outros_arquivos = pacote.and_then(|nome| mods.iter().find(|m| nome == std::ffi::OsStr::new(&m.nome))).is_some_and(|m| {
            !m.archives.is_empty() || !m.xls.is_empty() || !m.tweaks.is_empty() || !m.reds.is_empty() || !m.atalhos.is_empty()
        });
        let outro_lua_iniciou = || diagnosticos.iter().any(|(p, f)| p != dir && p.starts_with(&raiz) && !f.contains_key(INIT));
        let nome = dir.file_name().unwrap_or(dir.as_os_str()).to_string_lossy();
        for (fase, erro) in falhas {
            let inicio = fase == INIT;
            let cor = if inicio && !outros_arquivos && !outro_lua_iniciou() { CorDoMod::Vermelho } else { CorDoMod::Amarelo };
            let interface = if inicio {
                [
                    format!("{nome}: falha ao iniciar o mod Lua ({fase}) — {erro}"),
                    format!("{nome}: Lua mod failed to start ({fase}) — {erro}"),
                    format!("{nome}：Lua 模组启动失败（{fase}）— {erro}"),
                ]
            } else {
                [
                    format!("{nome}: falha no evento Lua {fase} — {erro}"),
                    format!("{nome}: Lua event {fase} failed — {erro}"),
                    format!("{nome}：Lua 事件 {fase} 执行失败 — {erro}"),
                ]
            };
            luzes.marcar_localizado(&raiz, cor, MotivoLocalizado::bilingue(interface));
        }
    }
}

fn aplicar_requisitos(
    jogo: Option<&Path>,
    requisitos: &[(Option<PathBuf>, MotivoLocalizado)],
    luzes: &mut EstadosDosMods,
    modio: &mut ModsDoModIo,
) -> Vec<MotivoLocalizado> {
    let mut sem_mod = Vec::new();
    let guarda_roupa = super::guarda_roupa::pendencia();
    for (fonte, motivo) in requisitos.iter().chain(guarda_roupa.as_ref()) {
        let fonte = fonte.as_deref();
        if let Some(i) = fonte.and_then(|p| modio.pastas.iter().position(|raiz| p.starts_with(raiz))) {
            if modio.luzes[i] != super::ModStatus::Inactive {
                modio.marcar_localizado(i, super::ModStatus::Warning, motivo.clone());
                continue;
            }
        }
        let raiz = jogo.zip(fonte).and_then(|(jogo, fonte)| {
            [pasta(jogo), jogo.join("r6/scripts")].into_iter().find_map(|base| {
                let primeiro = fonte.strip_prefix(&base).ok()?.components().next()?;
                let std::path::Component::Normal(nome) = primeiro else { return None };
                (nome != "blackwall-mods").then(|| base.join(nome))
            })
        });
        if let Some(raiz) = raiz {
            luzes.marcar_localizado(&raiz, CorDoMod::Amarelo, motivo.clone());
        } else if !sem_mod.iter().any(|m: &MotivoLocalizado| m.original == motivo.original) {
            sem_mod.push(motivo.clone());
        }
    }
    sem_mod
}

/// Seção sem linhas sai: a carga que não acha mais o problema tira a seção da carga anterior.
fn anexar(secoes: &mut Vec<(String, Vec<String>)>, secao: &str, linhas: &[String]) {
    if linhas.is_empty() {
        secoes.retain(|(t, _)| t != secao);
        return;
    }
    match secoes.iter_mut().find(|(t, _)| t == secao) {
        Some(s) => s.1 = linhas.to_vec(),
        None => secoes.push((secao.to_string(), linhas.to_vec())),
    }
}

/// O que se sabe além do relatório do boot: a luz de cada mod da `Mods/`, os conflitos dos 2 caminhos e os mods do mod.io (com as perdas de
/// conflito já marcadas).
struct Sabido<'a> {
    luzes: &'a EstadosDosMods,
    conflitos: Option<&'a [Conflito]>,
    modio: &'a ModsDoModIo,
    plugins: &'a [super::plugins::EstadoDePlugin],
}

fn detalhe_de_penteado(alvo: AlvoDeCabelo) -> MotivoLocalizado {
    let [pt, en, zh] = match alvo.corpo {
        Corpo::Feminino => ["V feminina", "Female V", "女性 V"],
        Corpo::Masculino => ["V masculino", "Male V", "男性 V"],
    };
    let [perspectiva_pt, perspectiva_en, perspectiva_zh] = match (alvo.primeira_pessoa, alvo.terceira_pessoa) {
        (true, true) => ["primeira e terceira pessoa", "first and third person", "第一及第三人称"],
        (true, false) => ["primeira pessoa", "first person", "第一人称"],
        _ => ["terceira pessoa", "third person", "第三人称"],
    };
    let numero = alvo.indice + 1;
    let indice = alvo.indice;
    MotivoLocalizado::bilingue([
        format!("Penteado {numero:02} de {pt} ({perspectiva_pt}, índice {indice})."),
        format!("Hairstyle {numero:02} for {en} ({perspectiva_en}, index {indice})."),
        format!("{zh}的 {numero:02} 号发型（{perspectiva_zh}，索引 {indice}）。"),
    ])
}

/// A luz de cada mod da `Mods/` (`estados_de`) com o amarelo de quem perde recurso num conflito.
fn luzes_de(e: &Estado) -> EstadosDosMods {
    let scripts = crate::scripts::compilacao_no_lancamento::estado_dos_scripts();
    let patches = crate::arquivos_do_jogo::patches_fora_do_depot();
    let mut luzes = luzes_com(e.relatorio.as_ref(), &scripts, &patches, e.conflitos.as_deref());
    for (arquivo, cor, motivo) in &e.archives_manuais {
        if let Some(motivo) = motivo {
            luzes.marcar_localizado(arquivo, *cor, motivo.clone());
        } else {
            luzes.marcar(arquivo, *cor, "");
        }
    }
    for (caminho, raiz, motivo) in &e.avisos_de_archives_manuais {
        if *caminho == Caminho::Mods {
            luzes.marcar_localizado(raiz, CorDoMod::Amarelo, motivo.clone());
        }
    }
    #[cfg(feature = "lua")]
    if let Some(jogo) = e.relatorio.as_ref().and_then(|r| r.raiz.parent().map(Path::to_path_buf))
        .or_else(|| crate::arquivos_do_jogo::game_dir_from_dylib().map(PathBuf::from))
    {
        let mods = e.relatorio.as_ref().map_or(&[][..], |r| r.mods.as_slice());
        aplicar_diagnosticos_lua(&jogo, mods, &crate::mods_lua::diagnostico::copiar(), &mut luzes);
    }
    if let Some(r) = &e.relatorio {
        for (modulo, alvo) in &e.penteados {
            luzes.marcar_localizado(&r.raiz.join(modulo), CorDoMod::Verde, detalhe_de_penteado(*alvo));
        }
        for m in &r.mods {
            let raiz = r.raiz.join(&m.nome);
            for motivo in requisitos_do_equipment_ex(&m.reds) {
                luzes.marcar_localizado(&raiz, CorDoMod::Amarelo, motivo);
            }
        }
        for (id, caminhos, motivo) in crate::arquivos_do_jogo::avisos_de_patch_app() {
            marcar_aviso_de_patch_app(r, &mut luzes, &id, &caminhos.0, &caminhos.1, motivo);
        }
        for (arquivo, slot) in &e.slots_ausentes {
            let Ok(rel) = arquivo.strip_prefix(&r.raiz) else { continue };
            let Some(modulo) = rel.components().next() else { continue };
            luzes.marcar_localizado(
                &r.raiz.join(modulo.as_os_str()),
                CorDoMod::Amarelo,
                MotivoLocalizado::novo(format!("{} — slot de roupa ausente: {slot} / missing clothing slot: {slot}", rel.display()), [
                    format!("{} — slot de roupa ausente: {slot}", rel.display()),
                    format!("{} — missing clothing slot: {slot}", rel.display()),
                    format!("{}：缺少服装槽位 {slot}", rel.display()),
                ]),
            );
        }
        for aviso in &e.avisos_de_variantes {
            let Ok(rel) = aviso.arquivo.strip_prefix(&r.raiz) else { continue };
            let Some(modulo) = rel.components().next() else { continue };
            let contexto = format!("{} ({})", rel.display(), aviso.flat);
            let nome = &aviso.seletor;
            let palavras = match &aviso.problema {
                ProblemaDaVariante::FlatIlegivel => [
                    format!("o TweakDB não retornou um CName para a aparência {nome:?}"),
                    format!("TweakDB did not return a CName for appearance {nome:?}"),
                    format!("TweakDB 未返回外观 {nome:?} 的 CName"),
                ],
                ProblemaDaVariante::NomeIndisponivel(hash) => [
                    format!("o motor não encontrou texto para o CName {hash:#018x} da aparência esperada {nome:?}"),
                    format!("the engine could not resolve CName {hash:#018x} for expected appearance {nome:?}"),
                    format!("引擎无法解析预期外观 {nome:?} 的 CName {hash:#018x}"),
                ],
                ProblemaDaVariante::ValorDiferente(atual) => [
                    format!("o TweakDB contém {atual:?} no lugar da aparência esperada {nome:?}"),
                    format!("TweakDB contains {atual:?} instead of the expected appearance {nome:?}"),
                    format!("预期外观为 {nome:?}，TweakDB 中为 {atual:?}"),
                ],
            };
            luzes.marcar_localizado(&r.raiz.join(modulo.as_os_str()), CorDoMod::Amarelo,
                MotivoLocalizado::com_contexto(&contexto, palavras.each_ref().map(String::as_str)));
        }
    }
    luzes
}

pub(super) fn ler_requisitos_do_equipment_ex(texto: &str) -> Option<[&str; 3]> {
    // O ZIP oficial concatena os scripts sem a indentação da fonte.
    let mut linhas = texto.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("//"));
    if linhas.next()? != "module EquipmentEx" {
        return None;
    }
    linhas.find(|l| *l == "public abstract class CompatibilityManager {")?;
    let mut versoes = [""; 3];
    for (framework, versao) in ["Codeware", "ArchiveXL", "TweakXL"].into_iter().zip(&mut versoes) {
        let assinatura = format!("public static func Required{framework}() -> String = \"");
        *versao = linhas.next()?.strip_prefix(&assinatura)?.strip_suffix("\";")?;
        if versao.split('.').count() != 3 || !versao.split('.').all(|parte| {
            parte.bytes().all(|b| b.is_ascii_digit()) && parte.parse::<u32>().is_ok()
        }) {
            return None;
        }
    }
    let checagem = [
        "public static func CheckRequirements() -> Bool {",
        "return Codeware.Require(CompatibilityManager.RequiredCodeware())",
        "&& ArchiveXL.Require(CompatibilityManager.RequiredArchiveXL())",
        "&& TweakXL.Require(CompatibilityManager.RequiredTweakXL());",
        "}",
    ];
    linhas.take(checagem.len()).eq(checagem).then_some(versoes)
}

fn requisitos_do_equipment_ex(reds: &[PathBuf]) -> Vec<MotivoLocalizado> {
    for fonte in reds.iter().filter(|p| {
        p.file_name().is_some_and(|n| n == "CompatibilityManager.reds" || n == "EquipmentEx.reds")
    }) {
        let Ok(texto) = std::fs::read_to_string(fonte) else { continue };
        let Some(pedidas) = ler_requisitos_do_equipment_ex(&texto) else { continue };
        if super::guarda_roupa::cobre_fonte(fonte, pedidas) { return Vec::new(); }
        return avisos_de_versao_do_guarda_roupa(pedidas);
    }
    Vec::new()
}

fn avisos_de_versao_do_guarda_roupa(pedidas: [&str; 3]) -> Vec<MotivoLocalizado> {
    super::VERSOES_COBERTAS
        .into_iter()
        .zip(pedidas)
        .filter(|&((_, coberta), pedida)| !super::cobertura_atende(coberta, pedida))
        .map(|((nome, coberta), pedida)| {
            let textos = [
                format!("O guarda-roupa requer {nome} {pedida}. O BWMS cobre até {coberta}."),
                format!("The wardrobe requires {nome} {pedida}. BWMS covers up to {coberta}."),
                format!("衣柜需要 {nome} {pedida}。BWMS 支持的最高版本为 {coberta}。"),
            ];
            MotivoLocalizado::com_contexto("Equipment-EX", textos.each_ref().map(String::as_str))
        })
        .collect()
}

pub(crate) fn marcar_requisitos_do_equipment_ex_manual(
    jogo: &Path,
    frameworks: &bwms_primitives::instalacao::classify::FrameworksIsolados,
    estados: &mut EstadosDosMods,
) -> Vec<String> {
    let scripts = jogo.join("r6/scripts");
    let candidatos: Vec<_> = reds(&scripts).into_iter().filter(|p| !frameworks.caminho_excluido(p)).collect();
    let mut linhas = Vec::new();
    for modulo in crate::scripts::carregador::mods_de_r6_scripts(&scripts, &candidatos) {
        let caminho = modulo.raiz.strip_prefix(jogo).unwrap_or(&modulo.raiz);
        for motivo in requisitos_do_equipment_ex(&modulo.reds) {
            linhas.push(format!("{} — {}", caminho.display(), motivo.original));
            estados.marcar_localizado(&modulo.raiz, CorDoMod::Amarelo, motivo);
        }
    }
    linhas
}

fn marcar_aviso_de_patch_app(r: &Relatorio, luzes: &mut EstadosDosMods, id: &str, patch: &str, alvo: &str, motivo: MotivoDeAvisoPatchApp) {
    let Some(nome) = id.strip_prefix("Mods/").and_then(|resto| resto.split('/').next()) else { return };
    if r.mods.iter().any(|m| m.nome == nome) {
        luzes.marcar_localizado(&r.raiz.join(nome), CorDoMod::Amarelo, motivo_de_patch_app(id, patch, alvo, motivo));
    }
}

fn motivo_de_patch_app(id: &str, patch: &str, alvo: &str, motivo: MotivoDeAvisoPatchApp) -> MotivoLocalizado {
    let contexto = format!("{id}.xl");
    match motivo {
        MotivoDeAvisoPatchApp::RecursoIndisponivel => MotivoLocalizado::com_contexto(&contexto, [
            &format!("o patch de aparência {patch} ficou indisponível ao carregar o alvo {alvo}"),
            &format!("appearance patch {patch} was unavailable when loading target {alvo}"),
            &format!("加载目标 {alvo} 时，外观补丁 {patch} 不可用"),
        ]),
        MotivoDeAvisoPatchApp::ComponentesIndisponiveis => MotivoLocalizado::com_contexto(&contexto, [
            &format!("os componentes do patch {patch} estavam indisponíveis ao montar o alvo {alvo}"),
            &format!("components from patch {patch} were unavailable when building target {alvo}"),
            &format!("构建目标 {alvo} 时，补丁 {patch} 的组件不可用"),
        ]),
        MotivoDeAvisoPatchApp::DefinicoesIlegiveis => MotivoLocalizado::com_contexto(&contexto, [
            &format!("o BWMS não conseguiu ler as definições de aparência ao aplicar {patch} a {alvo}"),
            &format!("BWMS could not read the appearance definitions when applying {patch} to {alvo}"),
            &format!("将 {patch} 应用到 {alvo} 时，BWMS 无法读取外观定义"),
        ]),
        MotivoDeAvisoPatchApp::DefinicaoNaoAnexada(aparencia) => {
            let nome = crate::cname::resolve_cname(aparencia);
            let nome = if nome.is_empty() { format!("{aparencia:#018x}") } else { nome };
            MotivoLocalizado::com_contexto(&contexto, [
                &format!("o BWMS não conseguiu anexar a aparência {nome} de {patch} a {alvo}"),
                &format!("BWMS could not add appearance {nome} from {patch} to {alvo}"),
                &format!("BWMS 无法将 {patch} 中的外观 {nome} 添加到 {alvo}"),
            ])
        }
        MotivoDeAvisoPatchApp::DefinicaoSemPacote(aparencia) => MotivoLocalizado::com_contexto(&contexto, [
            &format!("o BWMS não conseguiu abrir os dados de componentes do patch {patch} para a aparência {aparencia:#018x} do alvo {alvo}"),
            &format!("BWMS could not open component data from patch {patch} for appearance {aparencia:#018x} in target {alvo}"),
            &format!("BWMS 无法打开补丁 {patch} 中目标 {alvo} 的外观 {aparencia:#018x} 所需的组件数据"),
        ]),
        MotivoDeAvisoPatchApp::ComponentesNaoMesclados(aparencia) => {
            let nome = crate::cname::resolve_cname(aparencia);
            let nome = if nome.is_empty() { format!("{aparencia:#018x}") } else { nome };
            MotivoLocalizado::com_contexto(&contexto, [
                &format!("falha ao mesclar os componentes de {patch} na aparência {nome} de {alvo}"),
                &format!("could not merge components from {patch} into appearance {nome} of {alvo}"),
                &format!("无法将 {patch} 的组件合并到 {alvo} 的外观 {nome} 中"),
            ])
        }
        MotivoDeAvisoPatchApp::ParteIndisponivel(hash) => {
            let parte = crate::arquivos_do_jogo::caminho_texto(hash).unwrap_or_else(|| format!("{hash:#018x}"));
            MotivoLocalizado::com_contexto(&contexto, [
                &format!("o jogo não encontrou a parte de aparência {parte}. A parte foi ignorada ao aplicar {patch} a {alvo}."),
                &format!("the game could not locate appearance part {parte}. The part was skipped when applying {patch} to {alvo}."),
                &format!("游戏找不到外观部件 {parte}。将 {patch} 应用到 {alvo} 时已跳过此部件。"),
            ])
        }
    }
}

pub(crate) fn publicar_avisos_de_patch_app() {
    publicar(&estado());
}

fn luzes_com(r: Option<&Relatorio>, scripts: &EstadosDosMods, patches_fora: &[(String, String)], conflitos: Option<&[Conflito]>) -> EstadosDosMods {
    let mut luzes = estados_de(r, scripts, patches_fora);
    if let (Some(r), Some(cs)) = (r, conflitos) {
        for c in cs.iter().filter(|c| c.perde_no == Caminho::Mods) {
            luzes.marcar_localizado(&r.raiz.join(&c.perde), CorDoMod::Amarelo, c.motivo_de_quem_perde_localizado());
        }
    }
    luzes
}

fn modio_com_avisos(e: &Estado) -> ModsDoModIo {
    let mut modio = e.modio.com_perdas(e.conflitos.as_deref().unwrap_or_default());
    for (caminho, arquivo, motivo) in &e.avisos_de_archives_manuais {
        if *caminho != Caminho::ModIo {
            continue;
        }
        if let Some(i) = modio.archives.iter().position(|archives| archives.contains(arquivo)) {
            modio.marcar_localizado(i, super::ModStatus::Warning, motivo.clone());
        }
    }
    modio
}

/// Regrava `Mods/BWMS-RELATORIO.txt` e troca a lista do selo e da aba Mods (`lista_dos_mods`) com o que `e` já sabe. Sem a pasta o relatório
/// não é gravado (ele não cria a `Mods/`), e a lista sai do mesmo jeito: os mods do mod.io não dependem dela.
fn publicar(e: &Estado) {
    if let Err(err) = publicar_com_resultado(e) {
        crate::log_dev!("[mods] relatório da pasta Mods não gravado: {err}");
    }
}

fn publicar_com_resultado(e: &Estado) -> std::io::Result<()> {
    let mut luzes = luzes_de(e);
    let mut modio = modio_com_avisos(e);
    let pasta_sem_relatorio = e.relatorio.is_none().then(crate::arquivos_do_jogo::game_dir_from_dylib).flatten().map(pasta);
    let raiz = e.relatorio.as_ref().map(|r| r.raiz.as_path()).or(pasta_sem_relatorio.as_deref());
    let sem_mod = aplicar_requisitos(raiz.and_then(Path::parent), &e.requisitos, &mut luzes, &mut modio);
    let sabido = Sabido { luzes: &luzes, conflitos: e.conflitos.as_deref(), modio: &modio, plugins: &e.plugins };
    let gravacao = e.relatorio.as_ref().map_or(Ok(()), |r| {
        std::fs::write(r.raiz.join(RELATORIO), texto_do_relatorio(r, &sabido, &e.secoes))
    });
    let mut lista = super::lista_dos_mods::montar(raiz, &luzes, &modio, e.conflitos.as_deref().unwrap_or_default(), &e.plugins);
    lista.acrescentar_avisos_de_dependencia(sem_mod);
    lista.opcoes_cabelo = e.opcoes_cabelo.clone();
    super::lista_dos_mods::publicar(lista);
    gravacao
}

pub(super) fn publicar_plugins(plugins: Vec<super::plugins::EstadoDePlugin>) {
    let mut e = estado();
    e.plugins.extend(plugins);
    publicar(&e);
}

/// `texto` com os caminhos da máquina tirados: o que começa na pasta do jogo fica relativo a ela (`Mods/X/…`), e o que começa na home vira
/// `~/…` (a pasta do mod.io). O relatório é do usuário e vai em pedido de ajuda: o caminho de lá não diz nada a quem lê e expõe a máquina.
pub(crate) fn sem_caminho_da_maquina(texto: &str, jogo: Option<&Path>, home: Option<&Path>) -> String {
    let mut t = texto.to_string();
    if let Some(j) = jogo.filter(|j| j.as_os_str().len() > 1) {
        t = t.replace(&format!("{}/", j.display()), "");
    }
    if let Some(h) = home.filter(|h| h.as_os_str().len() > 1) {
        t = t.replace(&format!("{}/", h.display()), "~/");
    }
    t
}

/// O nome da luz no relatório, o mesmo das cores do selo e da aba.
fn nome_da_luz(c: CorDoMod) -> &'static str {
    ModStatus::from(c).nome_da_luz()
}

/// A seção do mod.io: cada mod com a luz e o motivo, e a regra de quem vence. Sem mod do mod.io, nada.
fn texto_do_modio(m: &ModsDoModIo) -> String {
    if m.len() == 0 {
        return String::new();
    }
    let mut t = String::from(
        "\n[mod.io]\n\
         O jogo carrega estes mods sozinho pelo menu Mods dele; o BWMS só lê a pasta deles. No .archive a pasta Mods vence o mod.io; nos .json \
         de config o jogo lê o mod.io por último. / The game loads these mods by itself from its Mods menu; BWMS only reads their folder. In \
         archives the Mods folder beats mod.io; in config .json files the game reads mod.io last.\n",
    );
    for i in 0..m.len() {
        t.push_str(&format!("{}: luz / light: {}\n", m.rotulos[i], m.luzes[i].nome_da_luz()));
        for l in m.motivos[i].split('\n').filter(|l| !l.is_empty()) {
            t.push_str(&format!("  motivo / reason: {l}\n"));
        }
    }
    t
}

/// O texto de `Mods/BWMS-RELATORIO.txt`: curto, cada linha em PT-BR e inglês, sem caminho da máquina (`sem_caminho_da_maquina`).
fn texto_do_relatorio(r: &Relatorio, sabido: &Sabido, secoes: &[(String, Vec<String>)]) -> String {
    let jogo = r.raiz.parent();
    sem_caminho_da_maquina(&texto_cru_do_relatorio(r, sabido, secoes), jogo, super::mod_io::home().as_deref())
}

fn texto_cru_do_relatorio(r: &Relatorio, sabido: &Sabido, secoes: &[(String, Vec<String>)]) -> String {
    let mut t = String::from(
        "BWMS — pasta Mods / Mods folder\n\
         Regravado a cada abertura do jogo. / Rewritten every time the game starts.\n\
         Ordem: a Mods vence o jogo; entre duas pastas da Mods, no archive e no .xl vence a que vem antes em ordem de \
         caminho (letra a letra, maiúscula antes de minúscula), e no tweak, a que vem depois. / Order: Mods beats the game; between two \
         Mods folders, in archives and .xl the one that comes first in path order (character by character, uppercase \
         first) wins, and in tweaks, the one that comes later.\n",
    );
    if r.mods.is_empty() {
        t.push_str("\nNenhum mod na pasta: ponha aqui a pasta do mod como ela vem no zip. / No mods in the folder: put the mod folder here as it comes in the zip.\n");
    }
    type Partes<'a> = &'a [(PathBuf, String)];
    let (xl_fora, avisos, sem_efeito, secoes_sem_efeito): (&[PathBuf], &[String], Partes, Partes) = match &r.tabelas {
        Tabelas::Gravadas { tabelas, avisos } => (&tabelas.xl_fora, avisos, &tabelas.sem_efeito_no_bwms, &tabelas.secoes_sem_efeito),
        _ => (&[], &[], &[], &[]),
    };
    let xl_entrou = matches!(r.tabelas, Tabelas::Gravadas { .. });
    let no_jogo = match &r.tabelas {
        Tabelas::Gravadas { tabelas, .. } => Some((&tabelas.no_jogo, tabelas.no_jogo_entregue)),
        _ => None,
    };
    // O mod solto na raiz da `Mods/` é o próprio arquivo: a ação do conflito manda renomear o arquivo, não uma pasta.
    let solto = |nome: &str| r.mods.iter().any(|m| m.nome == nome && m.archives.contains(&r.raiz.join(nome)));
    // Os motivos que as linhas do próprio bloco já dizem (archive, tweak, .xl, Lua/.dll): a luz do bloco só repete os que vêm de fora dele
    // (a compilação dos scripts, o conflito, o patch de recurso).
    let do_bloco = estados_de(Some(r), &EstadosDosMods::default(), &[]);
    for m in &r.mods {
        t.push_str(&format!("\n[{}]\n", m.nome));
        let raiz_do_mod = r.raiz.join(&m.nome);
        if let Some(i) = sabido.luzes.raizes.iter().position(|p| *p == raiz_do_mod) {
            t.push_str(&format!("luz / light: {}\n", nome_da_luz(sabido.luzes.cores[i])));
            let ja_no_bloco = do_bloco.raizes.iter().position(|p| *p == raiz_do_mod).map_or("", |j| do_bloco.motivos[j].as_str());
            for l in sabido.luzes.motivos[i].split('\n').filter(|l| !l.is_empty() && !ja_no_bloco.split('\n').any(|b| b == *l)) {
                t.push_str(&format!("  motivo / reason: {l}\n"));
            }
        }
        let recusados: Vec<_> = r.recusados.iter().flatten().filter(|(p, _)| m.archives.contains(p)).collect();
        let tweaks_recusados: Vec<_> = r.tweaks_recusados.iter().filter(|(p, _)| m.tweaks.contains(p)).collect();
        let copias: Vec<_> = m.archives.iter().filter_map(|p| r.colisao_de_archive(p).filter(|c| c.identico)).collect();
        let disponiveis = m.archives.iter().filter(|a| !r.archive_fora(a)).count();
        let reaproveitados = copias.iter().filter(|c| !r.archive_fora(&c.arquivo)).count();
        // Antes da carga dos `.archive` (o gancho do `InitializeArchives`) nenhum entrou ainda.
        let (archives, aguardando) = match r.recusados {
            Some(_) => (disponiveis - reaproveitados, 0),
            None => (0, m.archives.len() - copias.len()),
        };
        let xls = if xl_entrou { m.xls.iter().filter(|x| !xl_fora.contains(x)).count() } else { 0 };
        // O tweak vai ao TweakDB no load do save (`pipeline::session_phase`), depois deste relatório, e a aplicação não volta para ele: aqui
        // o tweak só foi lido.
        let tweaks_lidos = m.tweaks.len().saturating_sub(tweaks_recusados.len());
        let atalhos_preparados = r.atalhos.as_ref().map_or(0, |_| {
            m.atalhos.iter().filter(|p| r.motivo_de_atalho(p).map_or(true, |(parcial, _)| parcial)).count()
        });
        let entrou: Vec<String> =
            [(archives, ".archive"), (xls, ".xl")].into_iter().filter(|(n, _)| *n > 0).map(|(n, tipo)| format!("{n} {tipo}")).collect();
        if !entrou.is_empty() {
            t.push_str(&format!("entrou / loaded: {}\n", entrou.join(", ")));
        } else if aguardando == 0 && reaproveitados == 0 && tweaks_lidos == 0 && atalhos_preparados == 0 && m.reds.is_empty() {
            t.push_str("entrou / loaded: nada / nothing\n");
        }
        if aguardando > 0 {
            t.push_str(&format!(
                "aguardando / pending: {aguardando} .archive (aguardando a carga do jogo / waiting for the game to load them)\n"
            ));
        }
        if tweaks_lidos > 0 {
            t.push_str(&format!(
                "tweaks: {tweaks_lidos} lido(s) — aplicado(s) ao carregar o save / {tweaks_lidos} read — applied when a save loads\n"
            ));
        }
        if atalhos_preparados > 0 {
            t.push_str(&format!("atalhos / input: {atalhos_preparados} XML preparado(s) / prepared\n"));
        }
        for (_, motivo) in m.atalhos.iter().filter_map(|p| r.motivo_de_atalho(p)) {
            t.push_str(&format!("  motivo / reason: {}\n", motivo.original));
        }
        if !m.reds.is_empty() {
            t.push_str(&format!(
                "scripts: {} .reds — a compilação sai na seção Scripts / build result in the Scripts section\n",
                m.reds.len()
            ));
        }
        // O caminho dentro do mod; no arquivo solto na raiz da `Mods/` o mod é o próprio arquivo, e o nome dele é o caminho.
        let dentro = r.raiz.join(&m.nome);
        let no_mod = |p: &Path| match p.strip_prefix(&dentro) {
            Ok(rel) if rel.as_os_str().is_empty() => p.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            Ok(rel) => rel.display().to_string(),
            Err(_) => p.display().to_string(),
        };
        for (p, motivo) in recusados {
            if let Some(colisao) = r.colisao_de_archive(p) {
                t.push_str(&format!("{}\n", r.motivo_da_colisao(colisao).original));
            } else {
                let (pt, en) = motivo.texto();
                t.push_str(&format!("recusado / refused: {} — {pt} / {en}\n", no_mod(p)));
            }
        }
        for copia in copias {
            t.push_str(&format!("{}\n", r.motivo_da_colisao(copia).original));
        }
        // O motivo que vem do parser (tweak e `.xl`) só existe em PT-BR: a linha de texto fixo leva as duas línguas e a ação, e o motivo vai
        // embaixo como detalhe.
        for (p, erro) in tweaks_recusados {
            t.push_str(&format!(
                "recusado / refused: {} — o tweak não foi lido; corrija o arquivo e abra o jogo de novo / the tweak could not be read; fix the file \
                 and start the game again\n  detalhe / detail: {erro}\n",
                no_mod(p)
            ));
        }
        for x in &m.xls {
            // Os avisos do motor começam pelo caminho do `.xl` no jogo (`apply::gravar_tabelas_de_runtime`).
            let arquivo = format!("{PASTA_MODS}/{}: ", x.strip_prefix(&r.raiz).unwrap_or(x).display());
            let detalhes: Vec<&str> = avisos.iter().filter_map(|a| a.strip_prefix(&arquivo)).collect();
            if xl_fora.contains(x) {
                t.push_str(&format!(
                    "recusado / refused: {} — o .xl não foi lido; corrija o arquivo e abra o jogo de novo / the .xl could not be read; fix the file \
                     and start the game again\n",
                    no_mod(x)
                ));
            } else if !detalhes.is_empty() {
                t.push_str(&format!(
                    "aviso / warning: {} — parte do .xl ficou sem efeito; corrija o arquivo e abra o jogo de novo / part of the .xl has no effect; \
                     fix the file and start the game again\n",
                    no_mod(x)
                ));
            }
            for d in detalhes {
                t.push_str(&format!("  detalhe / detail: {d}\n"));
            }
            // O que o BWMS ainda não aplica não é defeito do `.xl` (o mesmo arquivo funciona no Windows): a linha não manda corrigir.
            let limites: Vec<&str> = sem_efeito.iter().chain(secoes_sem_efeito).filter(|(p, _)| p == x).map(|(_, d)| d.as_str()).collect();
            if !limites.is_empty() {
                t.push_str(&format!(
                    "aviso / warning: {} — o BWMS ainda não aplica parte deste .xl; o resto entrou / BWMS does not apply part of this .xl yet; the \
                     rest loaded\n",
                    no_mod(x)
                ));
            }
            for d in limites {
                t.push_str(&format!("  detalhe / detail: {d}\n"));
            }
            for conflito in conflitos_de_tags(r).iter().filter(|c| &c.xl == x) {
                t.push_str(&format!("{} — {}\n", no_mod(x), texto_conflito_de_tag(conflito, &r.raiz)));
            }
            for motivo in motivos_de_tags_em_outras_pastas(r, x) {
                t.push_str(&format!("{} — {}\n", no_mod(x), motivo.original));
            }
            for (_, m) in r.factories_sem_efeito.iter().filter(|(p, _)| p == x) {
                let (pt, en) = m.texto();
                t.push_str(&format!(
                    "aviso / warning: {} — itens (factories) sem efeito no jogo / items (factories) have no effect in the game\n  detalhe / detail: \
                     {pt} / {en}\n",
                    no_mod(x)
                ));
            }
            // Quem aplica cada seção: o jogo, pelo `.json` em `BWMS-Mods/xl/` (`xl_no_jogo`), ou o BWMS. O `factories` só tem o jogo.
            if let Some((_, chaves)) = no_jogo.and_then(|(p, _)| p.secoes.iter().find(|(s, _)| s == x)) {
                let entregue = no_jogo.is_some_and(|(_, e)| e);
                let partes: Vec<String> = chaves
                    .iter()
                    .map(|k| {
                        let tags = k == "overrides.tags";
                        let entregue = if tags { r.nativa.as_ref().is_some_and(tags_de_roupa_entregues) } else { entregue };
                        let jogo = entregue && no_jogo.is_some_and(|(p, _)| p.no_jogo(x, k));
                        let fora = if tags || k == "factories" { "sem efeito / no effect" } else { "BWMS" };
                        let destino = match (jogo, tags) {
                            (true, true) => "JSON gravado para o jogo / JSON written for the game",
                            (true, false) => "jogo / game",
                            (false, _) => fora,
                        };
                        format!("{k} → {destino}")
                    })
                    .collect();
                if !partes.is_empty() {
                    t.push_str(&format!("seções / sections: {} — {}\n", no_mod(x), partes.join("; ")));
                }
            }
        }
        if m.luas > 0 {
            t.push_str(&format!(
                "Lua: {} .lua — mod Lua: o BWMS roda pela pasta Mods; o que depende de .dll não / Lua mod: BWMS runs it from the Mods folder; \
                 whatever needs a .dll does not\n",
                m.luas
            ));
        }
        for dll in &m.dlls {
            t.push_str(&format!(
                "fora / left out: {} — plugin de Windows, não carrega no Mac / Windows plugin, does not load on a Mac\n",
                no_mod(dll)
            ));
        }
        for (pasta, nome) in &m.frameworks_windows {
            let caminho = pasta.strip_prefix(&r.raiz).unwrap_or(pasta);
            t.push_str(&format!("  motivo / reason: {}\n", motivo_de_framework(caminho, nome).original));
        }
    }
    if let Tabelas::Falhou(erro) = &r.tabelas {
        t.push_str(&format!(
            "\n[Tabelas / Tables]\nos .xl da Mods ficaram fora das tabelas do jogo; corrija o erro abaixo e abra o jogo de novo / the Mods .xl files \
             were left out of the game tables; fix the error below and start the game again\n  detalhe / detail: {erro}\n"
        ));
    }
    if let Some(conflitos) = sabido.conflitos {
        t.push_str("\n[Conflitos / Conflicts]\n");
        if conflitos.is_empty() {
            t.push_str("nenhum / none\n");
        }
        for c in conflitos {
            t.push_str(&c.linha_do_relatorio(&solto));
            t.push('\n');
        }
    }
    t.push_str(&texto_do_modio(sabido.modio));
    escrever_estado_dos_plugins(&mut t, sabido.plugins);
    if let Some(s) = &r.nativa {
        t.push_str(&texto_da_pasta_nativa(r, s));
    }
    escrever_secoes_do_relatorio(&mut t, secoes);
    t
}

fn escrever_estado_dos_plugins(t: &mut String, plugins: &[super::plugins::EstadoDePlugin]) {
    if !plugins.is_empty() {
        t.push_str("\n[Plugins nativos / Native plugins]\n");
        for plugin in plugins {
            let status = match plugin.luz {
                ModStatus::Ok => "OK",
                ModStatus::Warning => "aviso / warning",
                ModStatus::Error => "erro / error",
                ModStatus::Inactive => "inativo / inactive",
            };
            t.push_str(&format!("{}: {status}\n", plugin.caminho.display()));
            for motivo in &plugin.motivos {
                t.push_str(&format!("  motivo / reason: {}\n", motivo.original));
            }
        }
    }
}

fn escrever_secoes_do_relatorio(t: &mut String, secoes: &[(String, Vec<String>)]) {
    for (titulo, linhas) in secoes {
        t.push_str(&format!("\n[{titulo}]\n"));
        for l in linhas {
            t.push_str(l);
            t.push('\n');
        }
    }
}

/// A seção da pasta nativa do jogo: quantos `.archive` estão lá e como chegaram, o que saiu, o aviso do save e o que ficou fora do jogo, com o
/// motivo e a ação (antes da carga, o que a sincronização não pôs; depois, também o clone que o jogo não montou).
fn texto_da_pasta_nativa(r: &Relatorio, s: &super::pasta_nativa::Sincronia) -> String {
    use super::pasta_nativa::Via;
    let fora = if r.recusados.is_some() { &r.fora_do_jogo } else { &s.fora };
    // Os textos da `Mods/` que ficaram no BWMS, com o motivo: o do plano, ou o `.json` que não gravou. O que os `.json` no disco levam: os
    // textos só com o plano inteiro entregue; os outros podem ficar no jogo mesmo quando os textos voltam ao BWMS.
    let (textos_no_bwms, (com_textos, com_itens)) = match &r.tabelas {
        Tabelas::Gravadas { tabelas, .. } => {
            let p = &tabelas.no_jogo;
            let na_mods = p.secoes.iter().any(|(_, k)| k.iter().any(|k| k == "localization.onscreens"));
            let motivo = match (&p.motivo, tabelas.no_jogo_entregue) {
                _ if !na_mods => None,
                (Some(m), _) => Some(m.clone()),
                (None, false) => s.json_falhou.clone().map(Motivo::NaoGravou),
                (None, true) => None,
            };
            let leva = |secao: &str| p.configs.iter().any(|c| c.leva(secao));
            (motivo, (tabelas.no_jogo_entregue && leva("localization.onscreens"), leva("factories")))
        }
        _ => (None, (false, s.jsons.iter().any(|p| !p.ends_with(CONFIG_TAGS_DE_ROUPA)))),
    };
    if s.nativos.is_empty() && s.removidos == 0 && fora.is_empty() && s.jsons.is_empty() && s.json_falhou.is_none() && textos_no_bwms.is_none() {
        return String::new();
    }
    let mut t = String::from("\n[Pasta do jogo / Game folder]\n");
    if !s.nativos.is_empty() {
        let conta = |v: Via| s.nativos.iter().filter(|(_, _, x)| *x == v).count();
        let (clones, copias, em_dia, manuais) = (conta(Via::Clone), conta(Via::Copia), conta(Via::Mantido), conta(Via::Manual));
        let n = clones + copias + em_dia;
        if n > 0 {
            t.push_str(&format!(
            "{n} .archive em archive/Mac/mod/BWMS-Mods, a pasta que o próprio jogo carrega ({clones} clone(s) APFS, sem espaço extra em disco; \
             {copias} cópia(s); {em_dia} já em dia) / {n} .archive in archive/Mac/mod/BWMS-Mods, the folder the game itself loads ({clones} APFS \
             clone(s), no extra disk space; {copias} copy(ies); {em_dia} already up to date)\n"
            ));
        }
        if manuais > 0 {
            t.push_str(&format!("{manuais} .archive reutilizado(s) da instalação manual / {manuais} .archive file(s) reused from the manual installation\n"));
        }
        t.push_str("Saves: com archive nessa pasta o jogo marca o save como modded (ícone de mod na lista de saves do Mac) / Saves: with archives in that \
             folder the game marks saves as modded (mod icon in the Mac save list)\n");
    }
    if s.removidos > 0 {
        t.push_str(&format!(
            "{0} arquivo(s) saiu(saíram) de BWMS-Mods porque não corresponde(m) a um .archive atual da Mods / {0} file(s) removed from \
             BWMS-Mods because they do not match a current .archive in the Mods folder\n",
            s.removidos
        ));
    }
    for (p, m) in fora {
        let (pt, en) = m.texto();
        let rel = p.strip_prefix(&r.raiz).unwrap_or(p).display().to_string();
        t.push_str(&format!("não entrou / not loaded: {rel} — {pt} / {en}\n"));
    }
    if let Some(erro) = &s.json_falhou {
        let (pt, en) = Motivo::NaoGravou(erro.clone()).texto();
        t.push_str(&format!("aviso / warning: {pt} / {en}\n"));
    }
    if !s.jsons.is_empty() {
        let mut pt = Vec::new();
        let mut en = Vec::new();
        for (entregue, nome, name) in [
            (com_textos, "os textos (localization.onscreens)", "the texts (localization.onscreens)"),
            (com_itens, "os itens (factories)", "the items (factories)"),
            (tags_de_roupa_entregues(s), "as tags de roupa (overrides.tags)", "the clothing tags (overrides.tags)"),
        ] {
            if entregue {
                pt.push(nome);
                en.push(name);
            }
        }
        let (pt, en) = (pt.join(", "), en.join(", "));
        t.push_str(&format!(
            "{0} .json em archive/Mac/mod/BWMS-Mods/xl para o jogo carregar {pt} desses .xl / {0} .json in \
             archive/Mac/mod/BWMS-Mods/xl for the game to load {en} from those .xl files\n",
            s.jsons.len()
        ));
    }
    if let Some(m) = textos_no_bwms {
        let (pt, en) = m.texto();
        t.push_str(&format!(
            "textos (localization.onscreens) dos .xl da Mods: pelo BWMS — {pt} / texts (localization.onscreens) of the Mods .xl files: through BWMS — {en}\n"
        ));
    }
    t
}

/// A varredura, as tabelas e os tweaks recusados de `jogo`, pela leitura do boot (`ler_no_boot`) quando ela existe; `None` sem a pasta
/// `Mods/` (as tabelas ainda saem limpas pela marca do motor).
fn preparar(jogo: &Path) -> Option<Relatorio> {
    preparar_com(jogo, leitura_para_aplicar(jogo))
}

fn leitura_para_aplicar(jogo: &Path) -> PastaMods {
    let mut leitura = tirar_leitura_do_boot(&pasta(jogo)).unwrap_or_else(|| apply::ler_pasta_mods(jogo));
    leitura.textos_pelo_bwms_251 = crate::game_build() == crate::GameBuild::Steam251;
    leitura
}

fn preparar_com(jogo: &Path, pasta: PastaMods) -> Option<Relatorio> {
    let mods = varrer(&pasta);
    let tabelas = gravar_tabelas(jogo, &pasta);
    let tweaks_recusados = tweaks_recusados(&mods);
    crate::log_dev!("[mods] pasta Mods: {} mod(s); tabelas: {tabelas:?}; tweaks recusados: {tweaks_recusados:?}", mods.len());
    pasta.raiz.is_dir().then_some(Relatorio {
        raiz: pasta.raiz,
        mods,
        tabelas,
        tweaks_recusados,
        atalhos: None,
        recusados: None,
        nativa: None,
        fora_do_jogo: Vec::new(),
        factories_sem_efeito: Vec::new(),
        factories_a_conferir: Vec::new(),
    })
}

/// O texto que o boot gravaria para `jogo` com `secoes` anexadas, sem o `ESTADO` do processo: o teste de quem anexa uma seção.
#[cfg(test)]
pub(crate) fn texto_do_boot(jogo: &Path, secoes: &[(String, Vec<String>)]) -> Option<String> {
    preparar(jogo).map(|r| texto_do_relatorio(&r, &nada(), secoes))
}

#[cfg(test)]
static SEM_LUZES: EstadosDosMods = EstadosDosMods { raizes: Vec::new(), cores: Vec::new(), motivos: Vec::new(), traducoes: TraducoesDosMotivos::new() };
#[cfg(test)]
static SEM_MODIO: ModsDoModIo = ModsDoModIo::vazio();

/// Nada além do relatório do boot: sem luz, sem conflito, sem mod do mod.io.
#[cfg(test)]
fn nada() -> Sabido<'static> {
    Sabido { luzes: &SEM_LUZES, conflitos: None, modio: &SEM_MODIO, plugins: &[] }
}

/// No `on_load`, antes de quem lê as tabelas de `red4ext/` (o gancho do `PostLoad` de setor olha a de streaming ainda no `on_load`, e a carga
/// do 1º tick, `pipeline::boot_phase`, lê as outras) e antes do `InitializeArchives` do jogo (o construtor da dylib roda antes do `main()`; o
/// depot e o `InitializeArchives` vêm depois, na subida do motor): varre a `Mods/`, põe os `.archive` e os `.json` da parte dos `.xl` que o jogo
/// aplica na pasta nativa (`pasta_nativa::sincronizar`, também sem `Mods/`: o que o BWMS pôs antes sai), regrava as tabelas com os `.xl` dela
/// (que tiram a seção cujo `.json` está no disco, `xl_no_jogo::no_disco`) e grava o relatório. Os `.json` vão antes das tabelas e antes da
/// leitura das configs do jogo (`0x101cbd304`, na subida do motor).
pub(crate) fn preparar_no_boot() {
    let Some(jogo) = crate::arquivos_do_jogo::game_dir_from_dylib() else { return };
    let jogo = Path::new(&jogo);
    let leitura = leitura_para_aplicar(jogo);
    let atalhos = input::sincronizar_com_teclas(jogo, &leitura, crate::scripts::configuracoes_de_mod::teclas_no_boot);
    // O mod.io é lido aqui, uma vez por abertura: os conflitos dele saem na thread da carga dos archives (`conferir_montagem`).
    let t0 = std::time::Instant::now();
    let modio = super::mod_io::home().map(|h| super::mod_io::ler(&h)).unwrap_or(ModsDoModIo::vazio());
    let leitura_do_modio = t0.elapsed();
    let (mut r, s) = preparar_com_a_pasta_nativa(jogo, leitura);
    if crate::game_build() == crate::GameBuild::Steam251 && tags_de_roupa_entregues(&s) {
        if let Some(Tabelas::Gravadas { tabelas, .. }) = r.as_ref().map(|r| &r.tabelas) {
            crate::aparencia::registrar_tags_de_roupa(&tabelas.no_jogo.mascaras_de_roupa);
        }
    }
    crate::log_dev!(
        "[mods] pasta nativa: {} na pasta, {} fora da pasta, {} recusado(s), {} removido(s)",
        s.nativos.len(),
        s.fora.len(),
        s.recusados.len(),
        s.removidos
    );
    let mut linhas_atalhos = match &atalhos {
        Ok(resultado) if resultado.usados != 0 => vec![format!(
            "{} XML de atalhos preparado(s) / {} input XML file(s) prepared", resultado.usados, resultado.usados
        )],
        Err(e) => vec![format!("atalhos dos mods não aplicados / mod input not applied: {e}")],
        _ => Vec::new(),
    };
    if let Ok(resultado) = &atalhos {
        let pasta_mods = pasta(jogo);
        for (caminho, problema) in resultado.problemas.iter().filter(|(p, _)| !p.starts_with(&pasta_mods)) {
            linhas_atalhos.push(motivo_de_atalho(caminho, Some(problema)).original);
        }
    }
    let mut diagnosticos_de_troca = Vec::new();
    if let Some(erro) = &s.configuracao_de_troca_invalida {
        diagnosticos_de_troca.push(format!("bwms-slots-cabelo.json — configuração ignorada / configuration skipped ({erro})"));
    }
    for (arquivo, erro) in &s.avisos_de_troca {
        let rel = arquivo.strip_prefix(jogo).unwrap_or(arquivo);
        diagnosticos_de_troca.push(format!("{} — troca ignorada / change skipped ({erro})", rel.display()));
    }
    if let Some(r) = r.as_mut() {
        r.nativa = Some(s);
        r.atalhos = Some(atalhos.map(|resultado| resultado.problemas));
    }
    crate::veredito_dev!(
        "[mods] mod.io: {} mod(s), {} ligado(s), {} archive(s) que disputam recurso; leitura {} us",
        modio.len(),
        modio.ligados.iter().filter(|l| **l == Some(true)).count(),
        modio.archives.iter().flatten().count(),
        leitura_do_modio.as_micros()
    );
    let mut e = estado();
    e.relatorio = r;
    e.modio = modio;
    e.conflitos = None;
    e.archives_manuais.clear();
    e.avisos_de_archives_manuais.clear();
    e.penteados.clear();
    e.opcoes_cabelo.clear();
    anexar(&mut e.secoes, "Atalhos / Input", &linhas_atalhos);
    anexar(&mut e.secoes, "Trocas de penteado / Hairstyle changes", &diagnosticos_de_troca);
    secao_da_biblioteca_antiga(jogo, &mut e.secoes);
    publicar(&e);
}

/// A seção do que o instalador fez com a biblioteca da 0.1.2–0.1.4 (`instalacao::migracao`, pelo registro que ele gravou), enquanto a pasta
/// `BWMS/` existir ou algo dela tiver ficado no jogo.
fn secao_da_biblioteca_antiga(jogo: &Path, secoes: &mut Vec<(String, Vec<String>)>) {
    use bwms_primitives::instalacao::migracao;
    match migracao::linhas_do_relatorio(jogo) {
        Some(linhas) => anexar(secoes, migracao::TITULO, &linhas),
        None => secoes.retain(|(t, _)| t != migracao::TITULO),
    }
}

/// O miolo de `preparar_no_boot` sem o `ESTADO`: o plano do que o jogo aplica, a pasta nativa (`.archive` e `.json`), as tabelas, o
/// `.json` que sai se as tabelas não saíram sem a seção dele, o `factories` que fica sem efeito e o veredito.
fn preparar_com_a_pasta_nativa(jogo: &Path, leitura: PastaMods) -> (Option<Relatorio>, super::pasta_nativa::Sincronia) {
    let plano = apply::plano_do_boot(jogo, &leitura);
    let archives: Vec<PathBuf> = varrer(&leitura).iter().flat_map(|m| m.archives.iter().cloned()).collect();
    let mut s = super::pasta_nativa::sincronizar(jogo, &archives, &plano.configs);
    let mut r = preparar_com(jogo, leitura);
    // Os textos só ficam no `.json` com as tabelas gravadas sem eles (`no_jogo_entregue`). Com as tabelas sem gravar ficam as de antes, que
    // podem levar os mesmos textos. As outras seções do JSON permanecem no jogo.
    let entregue = matches!(r.as_ref().map(|r| &r.tabelas), Some(Tabelas::Gravadas { tabelas, .. }) if tabelas.no_jogo_entregue);
    if !s.jsons.is_empty() && !entregue {
        s = super::pasta_nativa::sincronizar(jogo, &archives, &plano.sem_textos());
    }
    let sem_efeito = factories_sem_efeito(&plano, &s);
    // O veredito e os textos que a sonda confere são do boot de teste: o público não relê a tabela nem monta a linha.
    #[cfg(feature = "devlog")]
    veredito_do_jogo(jogo, &s, r.as_ref().map(|r| &r.tabelas), &sem_efeito);
    if let Some(r) = r.as_mut() {
        r.factories_sem_efeito = sem_efeito;
        if tags_de_roupa_entregues(&s) {
            if let Tabelas::Gravadas { tabelas, .. } = &mut r.tabelas {
                tabelas.secoes_sem_efeito.retain(|(xl, aviso)| {
                    !aviso.starts_with("overrides.tags ×")
                        || !(plano.no_jogo(xl, "overrides.tags") || plano.conflitos_de_tags.iter().any(|c| c.xl == *xl))
                });
            }
        }
        if !s.jsons.is_empty() {
            r.factories_a_conferir = plano.configs.into_iter()
                .filter(|c| c.leva("factories"))
                .map(|c| (c.xl, c.factories))
                .collect();
        }
    }
    (r, s)
}

fn tags_de_roupa_entregues(s: &super::pasta_nativa::Sincronia) -> bool {
    s.jsons.iter().any(|p| p.ends_with(CONFIG_TAGS_DE_ROUPA))
}

fn erro_de_config_de_tags<'a>(r: &'a Relatorio, xl: &Path) -> Option<&'a str> {
    let erro = r.nativa.as_ref()?.json_falhou.as_deref()?;
    let Tabelas::Gravadas { tabelas, .. } = &r.tabelas else { return None };
    tabelas.no_jogo.no_jogo(xl, "overrides.tags").then_some(erro)
}

fn conflitos_de_tags(r: &Relatorio) -> &[ConflitoDeTag] {
    match &r.tabelas {
        Tabelas::Gravadas { tabelas, .. } if r.nativa.as_ref().is_some_and(tags_de_roupa_entregues) => &tabelas.no_jogo.conflitos_de_tags,
        _ => &[],
    }
}

fn texto_conflito_de_tag(conflito: &ConflitoDeTag, raiz: &Path) -> String {
    let vencedor = conflito.vencedor.strip_prefix(raiz).unwrap_or(&conflito.vencedor).display();
    let (tag, componente) = (&conflito.tag, &conflito.componente);
    format!("conflito / conflict em overrides.tags.{tag}.{componente} — prioridade de {vencedor} / {vencedor} takes priority")
}

fn motivos_de_tags_em_outras_pastas<'a>(r: &'a Relatorio, xl: &'a Path) -> impl Iterator<Item = MotivoLocalizado> + 'a {
    let tags = match &r.tabelas {
        Tabelas::Gravadas { tabelas, .. } if r.nativa.as_ref().is_some_and(tags_de_roupa_entregues) =>
            tabelas.no_jogo.tags_em_outras_pastas.as_slice(),
        _ => &[],
    };
    tags.iter().filter(move |t| t.xl == xl).map(|t| {
        let (tag, origem) = (&t.tag, &t.outra_config);
        MotivoLocalizado::bilingue([
            format!("A tag overrides.tags.{tag} também está definida em {origem}. As máscaras podem se sobrepor no jogo."),
            format!("The overrides.tags.{tag} tag is also defined in {origem}. The masks may overlap in the game."),
            format!("标签 overrides.tags.{tag} 也在 {origem} 中定义。遮罩可能在游戏中重叠。"),
        ])
    })
}

/// Falhas de entrega das configurações ao jogo. A existência dos CSVs é verificada depois da montagem.
fn factories_sem_efeito(plano: &PlanoDoJogo, s: &super::pasta_nativa::Sincronia) -> Vec<(PathBuf, Motivo)> {
    let mut v = plano.factories_fora.clone();
    if let Some(erro) = &s.json_falhou {
        v.extend(plano.configs.iter().filter(|c| c.leva("factories")).map(|c| (c.xl.clone(), Motivo::NaoGravou(erro.clone()))));
    }
    v
}

/// Os `onscreens` que o jogo aplica neste boot, por id do `.xl` na tabela (`apply::xl_com_id`): o teste ao vivo (`localizacao::teste`) os
/// confere no `GetText`.
#[cfg(feature = "devlog")]
static TEXTOS_NO_JOGO: Mutex<Vec<(String, Vec<(String, Vec<String>)>)>> = Mutex::new(Vec::new());

#[cfg(feature = "devtools")]
pub(crate) fn textos_no_jogo() -> Vec<(String, Vec<(String, Vec<String>)>)> {
    TEXTOS_NO_JOGO.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

/// O id de `xl` nas tabelas, como o apply o monta para a `Mods/`.
#[cfg(feature = "devlog")]
fn id_na_tabela(jogo: &Path, xl: &Path) -> String {
    apply::xl_com_id(&pasta(jogo), &[xl.to_path_buf()]).pop().map(|(id, _)| id).unwrap_or_default()
}

/// O veredito do boot sobre a parte dos `.xl` que o jogo aplica: os `.json` no disco, se as tabelas saíram sem a seção deles e quantas
/// linhas desses `.xl` a `bwms-localizacao.txt` ainda tem (0 = o BWMS não aplica a mesma seção), ou por que ficou tudo no BWMS.
#[cfg(feature = "devlog")]
fn veredito_do_jogo(jogo: &Path, s: &super::pasta_nativa::Sincronia, tabelas: Option<&Tabelas>, factories_sem_efeito: &[(PathBuf, Motivo)]) {
    let Some(Tabelas::Gravadas { tabelas: t, .. }) = tabelas else { return };
    let entregues: Vec<&bwms_primitives::instalacao::xl_no_jogo::ConfigDoJogo> =
        if t.no_jogo_entregue && !s.jsons.is_empty() { t.no_jogo.configs.iter().collect() } else { Vec::new() };
    let ids: Vec<String> = entregues.iter().map(|c| id_na_tabela(jogo, &c.xl)).collect();
    let com_textos = |c: &&bwms_primitives::instalacao::xl_no_jogo::ConfigDoJogo| c.leva("localization.onscreens");
    *TEXTOS_NO_JOGO.lock().unwrap_or_else(PoisonError::into_inner) =
        ids.iter().zip(&entregues).filter(|(_, c)| com_textos(c)).map(|(id, c)| (id.clone(), c.onscreens.clone())).collect();
    let tabela = std::fs::read_to_string(jogo.join(bwms_primitives::PASTA_DO_RUNTIME).join(bwms_primitives::tabelas::LOCALIZACAO.arquivo))
        .unwrap_or_default();
    let linhas = bwms_primitives::tabelas::ler(&tabela, bwms_primitives::tabelas::Localizacao::ler)
        .flatten()
        .filter(|l| ids.iter().zip(&entregues).any(|(id, c)| id == l.mod_id && com_textos(c)))
        .count();
    let motivo = t.no_jogo.motivo.as_ref().map(|m| m.texto().0).or_else(|| s.json_falhou.clone()).unwrap_or_else(|| "-".into());
    let secoes: Vec<&str> =
        bwms_primitives::instalacao::xl_no_jogo::SECOES_NO_JOGO.into_iter().filter(|k| entregues.iter().any(|c| c.leva(k))).collect();
    let sem_efeito: Vec<String> = factories_sem_efeito.iter().map(|(x, m)| format!("{} ({})", id_na_tabela(jogo, x), m.texto().0)).collect();
    let lista = |v: Vec<String>| if v.is_empty() { "-".to_string() } else { v.join("; ") };
    crate::veredito_dev!(
        "[mods] xl no jogo: {} .json em BWMS-Mods/xl ({}); entregue={}; linhas desses .xl na bwms-localizacao.txt: {linhas}; fica no BWMS: {motivo}; \
         seções no jogo: {}; factories sem efeito: {}",
        entregues.len(),
        ids.join("; "),
        !entregues.is_empty(),
        if secoes.is_empty() { "-".to_string() } else { secoes.join(", ") },
        lista(sem_efeito)
    );
}

/// Parte relativa à pasta de mods do jogo. Preserva a grafia do arquivo e das subpastas, que podem
/// distinguir archives em um volume sensível a maiúsculas. Um caminho ambíguo não confirma carga.
fn arquivo_relativo_ao_mod_do_jogo(caminho: &str) -> Option<&str> {
    let prefixo = b"archive/mac/mod/";
    let bytes = caminho.as_bytes();
    let mut candidatos = bytes.windows(prefixo.len()).enumerate().filter(|&(i, pedaco)| {
        (i == 0 || bytes[i - 1] == b'/') && pedaco.eq_ignore_ascii_case(prefixo)
    });
    let (inicio, _) = candidatos.next()?;
    if candidatos.next().is_some() {
        return None;
    }
    if !Path::new(caminho).is_absolute() && caminho[..inicio].split('/').any(|parte| !matches!(parte, "" | "." | "..")) {
        return None;
    }
    let relativo = caminho.get(inicio + prefixo.len()..)?;
    (!relativo.is_empty() && relativo.split('/').all(|parte| !matches!(parte, "" | "." | ".."))).then_some(relativo)
}

fn estados_dos_archives_manuais(
    jogo: &Path,
    arquivos: &[PathBuf],
    reutilizados: &HashMap<PathBuf, PathBuf>,
    montados: &[(String, u32)],
) -> Vec<(PathBuf, CorDoMod, Option<MotivoLocalizado>)> {
    use std::os::unix::fs::MetadataExt;

    let pasta = jogo.join(super::pasta_nativa::PASTA_NATIVA);
    let reutilizados: HashSet<_> = reutilizados.values().collect();
    let montados: HashSet<_> = montados.iter().filter_map(|(caminho, _)| {
        let relativo = arquivo_relativo_ao_mod_do_jogo(caminho)?;
        if Path::new(caminho).is_absolute() {
            // A instalação pode ter outro caminho via um link. Um arquivo
            // de outra instalação com o mesmo caminho relativo fica de fora.
            let visto_pelo_jogo = std::fs::metadata(caminho).ok()?;
            let instalado = std::fs::metadata(pasta.join(relativo)).ok()?;
            if (visto_pelo_jogo.dev(), visto_pelo_jogo.ino()) != (instalado.dev(), instalado.ino()) {
                return None;
            }
        }
        Some(relativo)
    }).collect();
    arquivos.iter().filter_map(|arquivo| {
        // O archive que serve à entrada de Mods/ já está representado nela.
        if reutilizados.contains(arquivo) {
            return None;
        }
        let relativo = arquivo.strip_prefix(&pasta).ok()?;
        if relativo.to_str().is_some_and(|nome| montados.contains(nome)) {
            return Some((arquivo.clone(), CorDoMod::Verde, None));
        }
        let (cor, textos) = if crate::arquivos_do_jogo::archive_valido(arquivo).is_none() {
            (CorDoMod::Vermelho, [
                "Cabeçalho do archive ilegível ou incompatível. Confira o arquivo instalado.",
                "The archive header is unreadable or incompatible. Check the installed file.",
                "归档文件头无法读取或不兼容。请检查已安装的文件。",
            ])
        } else {
            (CorDoMod::Amarelo, [
                "Archive encontrado no disco. A montagem pelo jogo não foi confirmada.",
                "Archive found on disk. The game did not confirm that it mounted this file.",
                "在磁盘上找到归档。游戏尚未确认已挂载该文件。",
            ])
        };
        let caminho = arquivo.strip_prefix(jogo).unwrap_or(arquivo).display();
        Some((arquivo.clone(), cor, Some(MotivoLocalizado::com_contexto(&caminho.to_string(), textos))))
    }).collect()
}

/// No hook do `InitializeArchives`, depois da original: confere no depot quais clones da pasta nativa o jogo montou. O que ficou fora (o que a
/// sincronização não pôs e o clone que o jogo não montou) vai para o relatório com o motivo e a ação, na ordem de carga da `Mods/`; os
/// conflitos entre os montados e os dos mods ligados do mod.io saem numa thread: ler o índice de cada archive não atrasa a thread do jogo.
pub(crate) unsafe fn conferir_montagem(depot: *mut u8) {
    let montados = crate::arquivos_do_jogo::archives_no_depot(depot);
    let por_sufixo: Vec<_> = montados.iter().map(|(caminho, scope)| (caminho.to_lowercase(), *scope)).collect();
    let scope_de = |sufixo: &str| por_sufixo.iter().find(|(caminho, _)| {
        caminho.ends_with(sufixo) || caminho == sufixo.trim_start_matches('/')
    }).map(|(_, scope)| *scope);
    let da_pasta = {
        let mut e = estado();
        e.relatorio.as_mut().and_then(|r| {
            let ordem: Vec<PathBuf> = r.mods.iter().flat_map(|m| m.archives.iter().cloned()).collect();
            let s = r.nativa.as_ref()?;
            let jogo = r.raiz.parent()?;
            let mut scopes: Vec<u32> = Vec::new();
            let fora = super::pasta_nativa::fora_do_jogo(&ordem, s, |destino| {
                let sufixo = super::pasta_nativa::sufixo_no_depot_da_pasta(jogo, destino);
                let scope = scope_de(&sufixo);
                scopes.extend(scope);
                scope.is_some()
            });
            Some((s.recusados.clone(), fora, s.nativos.len(), scopes, std::mem::take(&mut r.factories_a_conferir)))
        })
    };
    // Os archives dos mods ligados do mod.io no depot, pelo mesmo sufixo (`<id>/archive/<arquivo>`): prova de dev de que o jogo os montou e em
    // que scope. A luz não depende disto: a forma do caminho do mod.io no depot é [UNCONFIRMED] (z029 `MODIO.md` §3). Só no dev: o build
    // público não lê o depot para isso.
    #[cfg(feature = "devlog")]
    {
        let modio_no_depot: Vec<String> = estado()
            .modio
            .archives
            .iter()
            .flatten()
            .map(|a| {
                let scope = scope_de(&super::pasta_nativa::sufixo_no_depot(a));
                format!("{}={}", a.file_name().unwrap_or_default().to_string_lossy(), scope.map_or("fora".to_string(), |s| format!("scope {s}")))
            })
            .collect();
        crate::veredito_dev!("[mods] mod.io no depot: {} archive(s): {}", modio_no_depot.len(), modio_no_depot.join("; "));
    }
    if let Some((recusados, fora, nativos, scopes, factories)) = da_pasta {
        let ausentes = bwms_primitives::instalacao::xl_no_jogo::csvs_fora_do_jogo(&factories, |h| crate::arquivos_do_jogo::existe_no_depot(h));
        crate::veredito_dev!(
            "[mods] pasta nativa: {}/{nativos} montado(s) pelo jogo (scopes {scopes:?}); fora do jogo: {} ({}); recusados: {}",
            scopes.len(),
            fora.len(),
            fora.iter().map(|(p, m)| format!("{}: {}", p.display(), m.texto().0)).collect::<Vec<_>>().join("; "),
            recusados.len()
        );
        let mut e = estado();
        if let Some(r) = e.relatorio.as_mut() {
            r.recusados = Some(recusados);
            r.fora_do_jogo = fora;
            r.factories_sem_efeito.extend(ausentes);
        }
        publicar(&e);
    }
    std::thread::spawn(move || {
        let t0 = std::time::Instant::now();
        // A ordem do jogo: a `Mods/` (na `BWMS-Mods`, dentro de `archive/Mac/mod`) antes do mod.io, que entra no fim do mesmo set.
        let (mut ordem, jogo, trocas, manuais, modio) = {
            let e = estado();
            let (ordem, jogo, trocas, manuais) = e.relatorio.as_ref().map(|r| (
                r.aceitos(),
                r.raiz.parent().map(Path::to_path_buf),
                r.nativa.as_ref().map(|s| s.trocas_de_cabelo.clone()).unwrap_or_default(),
                r.nativa.iter().flat_map(|s| &s.nativos).filter(|(_, _, via)| *via == super::pasta_nativa::Via::Manual)
                    .map(|(origem, manual, _)| (origem.clone(), manual.clone())).collect(),
            )).unwrap_or_default();
            let jogo = jogo.or_else(|| crate::arquivos_do_jogo::game_dir_from_dylib().map(PathBuf::from));
            (ordem, jogo, trocas, manuais, e.modio.na_ordem_de_carga())
        };
        let originais = ordem.clone();
        ordem.extend(modio);
        let (archives_manuais, avisos_de_archives_manuais) = jogo.as_deref().map(|jogo| {
            let (arquivos, _) = super::pasta_nativa::archives_manuais(jogo);
            let estados = estados_dos_archives_manuais(jogo, &arquivos, &manuais, &montados);
            let avisos = avisos_de_archives_manuais(jogo, arquivos, &ordem, &trocas, &manuais);
            (estados, avisos)
        }).unwrap_or_default();
        for (_, _, archives) in &mut ordem {
            for arquivo in archives {
                if let Some(ativo) = trocas.get(arquivo) {
                    *arquivo = ativo.clone();
                }
            }
        }
        let AnaliseDosArchives { conflitos: achados, penteados } = analisar_archives(&ordem);
        let opcoes_cabelo = jogo.as_deref().map(|jogo| {
            let com_penteado: HashSet<_> = penteados.iter().map(|(nome, _)| nome.as_str()).collect();
            let candidatos: Vec<_> = originais.into_iter().filter(|(_, nome, _)| com_penteado.contains(nome.as_str())).collect();
            super::trocas_de_cabelo::opcoes(jogo, &candidatos)
        }).unwrap_or_default();
        crate::veredito_dev!(
            "[mods] conflitos: {} par(es) entre {} mod(s) dos 2 caminhos ({}); índices lidos em {} us",
            achados.len(),
            ordem.len(),
            achados.iter().map(|c| format!("{} vence {} em {}", c.vence, c.perde, c.recursos)).collect::<Vec<_>>().join("; "),
            t0.elapsed().as_micros()
        );
        let mut e = estado();
        e.conflitos = Some(achados);
        e.archives_manuais = archives_manuais;
        e.avisos_de_archives_manuais = avisos_de_archives_manuais;
        e.penteados = penteados;
        e.opcoes_cabelo = opcoes_cabelo;
        publicar(&e);
    });
}

/// A cor de um mod para o selo do canto e a aba Mods: `Verde` entrou inteiro, `Amarelo` entrou em parte, `Vermelho` não funciona. A ordem é a
/// de gravidade: `EstadosDosMods::marcar` nunca melhora uma cor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub(crate) enum CorDoMod {
    Verde = 0,
    Amarelo = 1,
    Vermelho = 2,
}

impl CorDoMod {
    /// O nome gravado no registro da compilação (`red4ext/bwms-scripts-assinatura.txt`).
    pub(crate) fn nome(self) -> &'static str {
        match self {
            Self::Verde => "verde",
            Self::Amarelo => "amarelo",
            Self::Vermelho => "vermelho",
        }
    }

    pub(crate) fn do_nome(nome: &str) -> Option<Self> {
        [Self::Verde, Self::Amarelo, Self::Vermelho].into_iter().find(|c| c.nome() == nome)
    }
}

/// O estado de cada mod, coluna por coluna (índice `i` = um mod, na ordem de carga): `raizes[i]` é a pasta de 1º nível da `Mods/` (ou o
/// arquivo solto nela, ou o item do manifesto dos plugins: a `raiz` de `scripts::carregador::ModDeScripts`), `cores[i]` a cor e
/// `motivos[i]` o porquê, uma linha `"<pt> / <en>"` por motivo separadas por `\n` (pode incluir detalhes no verde). É o que a etapa 3 (selo e aba Mods) lê.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct EstadosDosMods {
    pub(crate) raizes: Vec<PathBuf>,
    pub(crate) cores: Vec<CorDoMod>,
    pub(crate) motivos: Vec<String>,
    pub(crate) traducoes: TraducoesDosMotivos,
}

impl EstadosDosMods {
    /// O índice de `raiz`; o mod que não está entra verde, no fim.
    fn indice(&mut self, raiz: &Path) -> usize {
        if let Some(i) = self.raizes.iter().position(|r| r == raiz) {
            return i;
        }
        self.raizes.push(raiz.to_path_buf());
        self.cores.push(CorDoMod::Verde);
        self.motivos.push(String::new());
        self.raizes.len() - 1
    }

    /// Põe `raiz` com pelo menos a cor `cor` e acrescenta `motivo` (vazio ou já presente não acrescenta).
    pub(crate) fn marcar(&mut self, raiz: &Path, cor: CorDoMod, motivo: &str) {
        let i = self.indice(raiz);
        self.cores[i] = self.cores[i].max(cor);
        if !motivo.is_empty() && !self.motivos[i].split('\n').any(|l| l == motivo) {
            if !self.motivos[i].is_empty() {
                self.motivos[i].push('\n');
            }
            self.motivos[i].push_str(motivo);
        }
    }

    pub(crate) fn marcar_localizado(&mut self, raiz: &Path, cor: CorDoMod, motivo: MotivoLocalizado) {
        self.marcar(raiz, cor, &motivo.original);
        self.traducoes.insert(motivo.original, motivo.interface);
    }

    pub(crate) fn cor(&self, raiz: &Path) -> Option<CorDoMod> {
        self.raizes.iter().position(|r| r == raiz).map(|i| self.cores[i])
    }
}

/// O estado de cada mod da `Mods/` (e de cada item do manifesto dos plugins com `.reds`) neste boot. Vermelho: os `.reds` dele ficaram fora
/// da compilação (erro do `scc` ou native sem registro, `scripts::compilacao_no_lancamento`), ou o mod só traz o que o Mac não carrega (`.dll`,
/// `.lua`), ou tinha apenas archives e nenhum foi montado. Amarelo: o que o relatório já põe como recusado, fora ou aviso (archive, tweak, `.xl`, patch de recurso que o depot não
/// tem, conflito que o compilador avisa, recurso de `.archive` que perde para outro mod). O resto, verde. Lido sob demanda: antes da carga
/// dos `.archive` os recusados e os conflitos deles ainda não entram.
pub(crate) fn estados_dos_mods() -> EstadosDosMods {
    luzes_de(&estado())
}

fn motivo_de_arquivo(arquivo: &str, rotulos: [&str; 3], motivos: [&str; 3]) -> MotivoLocalizado {
    let [pt, en, _] = rotulos;
    MotivoLocalizado::novo(
        format!("{pt} / {en}: {arquivo} — {} / {}", motivos[0], motivos[1]),
        std::array::from_fn(|i| format!("{}: {arquivo} — {}", rotulos[i], motivos[i])),
    )
}

pub(crate) fn motivo_de_framework(caminho: &Path, nome: &str) -> MotivoLocalizado {
    if caminho.extension().is_some_and(|e| e.eq_ignore_ascii_case("reds")) {
        let textos = [
            format!("O script duplicado de {nome} foi ignorado. O BWMS fornece a integração no Mac."),
            format!("The duplicate {nome} script was skipped. BWMS provides the integration on Mac."),
            format!("已跳过重复的 {nome} 脚本。BWMS 提供 Mac 上的集成。"),
        ];
        return MotivoLocalizado::com_contexto(&caminho.display().to_string(), textos.each_ref().map(String::as_str));
    }
    if nome == "Mod Settings" {
        return MotivoLocalizado::com_contexto(&caminho.display().to_string(), [
            "pacote de Windows do Mod Settings ignorado. Para opções compatíveis, abra Configurações de mods no menu principal ou de pausa.",
            "Windows Mod Settings package skipped. For supported options, open Mod Settings from the main or pause menu.",
            "已跳过 Windows 版 Mod Settings 软件包。请在主菜单或暂停菜单中打开“模组设置”以访问受支持的选项。",
        ]);
    }
    let versao = super::VERSOES_COBERTAS.iter().find_map(|(framework, v)| (*framework == nome).then_some(*v)).unwrap_or("?");
    let textos = [
        format!("pacote de Windows do {nome} ignorado. A versão coberta pelo BWMS é {versao}."),
        format!("Windows {nome} package skipped. BWMS covers version {versao}."),
        format!("已跳过 Windows 版 {nome} 软件包。BWMS 支持的版本是 {versao}。"),
    ];
    MotivoLocalizado::com_contexto(&caminho.display().to_string(), textos.each_ref().map(String::as_str))
}

fn estados_de(r: Option<&Relatorio>, scripts: &EstadosDosMods, patches_fora: &[(String, String)]) -> EstadosDosMods {
    let recusado = ["recusado", "refused", "已拒绝"];
    let aviso = ["aviso", "warning", "警告"];
    let mut e = EstadosDosMods::default();
    if let Some(r) = r {
        let (xl_fora, avisos, sem_efeito, secoes_sem_efeito): (&[PathBuf], &[String], &[(PathBuf, String)], &[(PathBuf, String)]) = match &r.tabelas {
            Tabelas::Gravadas { tabelas, avisos } => (&tabelas.xl_fora, avisos, &tabelas.sem_efeito_no_bwms, &tabelas.secoes_sem_efeito),
            _ => (&[], &[], &[], &[]),
        };
        let amarelo = CorDoMod::Amarelo;
        for m in &r.mods {
            let raiz = r.raiz.join(&m.nome);
            let rel = |p: &Path| p.strip_prefix(&r.raiz).unwrap_or(p).display().to_string();
            e.marcar(&raiz, CorDoMod::Verde, "");
            if let Some(s) = &r.nativa {
                for (arquivo, erro) in s.avisos_de_troca.iter().filter(|(a, _)| a.starts_with(&raiz)) {
                    e.marcar_localizado(&raiz, amarelo, MotivoLocalizado::bilingue([
                        format!("Troca de penteado não aplicada · {} ({erro}).", rel(arquivo)),
                        format!("Hairstyle change skipped · {} ({erro}).", rel(arquivo)),
                        format!("未应用发型更改 · {}（{erro}）。", rel(arquivo)),
                    ]));
                }
            }
            let tem_outros_formatos = !m.xls.is_empty() || !m.tweaks.is_empty() || !m.reds.is_empty() || m.luas != 0;
            let outro_conteudo = !m.archives.is_empty() || tem_outros_formatos;
            let problemas: Vec<_> = m.atalhos.iter().filter_map(|p| r.motivo_de_atalho(p)).collect();
            let atalhos_processados = r.atalhos.as_ref().is_some_and(Result::is_ok);
            let entrou_atalho = atalhos_processados
                && (problemas.len() < m.atalhos.len() || problemas.iter().any(|(parcial, _)| *parcial));
            let so_atalhos_fora = !outro_conteudo && !entrou_atalho && atalhos_processados;
            for (_, motivo) in problemas {
                e.marcar_localizado(&raiz, if so_atalhos_fora { CorDoMod::Vermelho } else { amarelo }, motivo);
            }
            for (pasta, nome) in &m.frameworks_windows {
                let caminho = pasta.strip_prefix(&r.raiz).unwrap_or(pasta);
                let cor = if outro_conteudo || entrou_atalho { amarelo } else { CorDoMod::Vermelho };
                e.marcar_localizado(&raiz, cor, motivo_de_framework(caminho, nome));
            }
            let tem_conteudo_sem_archive = tem_outros_formatos || entrou_atalho || (!m.atalhos.is_empty() && !atalhos_processados);
            let cor_de_archive = if !tem_conteudo_sem_archive && r.recusados.is_some()
                && m.archives.iter().all(|a| r.archive_fora(a))
            {
                CorDoMod::Vermelho
            } else {
                amarelo
            };
            for colisao in m.archives.iter().filter_map(|p| r.colisao_de_archive(p).filter(|c| c.identico)) {
                e.marcar_localizado(&raiz, amarelo, r.motivo_da_colisao(colisao));
            }
            for (p, motivo) in r.recusados.iter().flatten().filter(|(p, _)| m.archives.contains(p)) {
                if let Some(colisao) = r.colisao_de_archive(p) {
                    e.marcar_localizado(&raiz, cor_de_archive, r.motivo_da_colisao(colisao));
                    continue;
                }
                let (pt, en) = motivo.texto();
                let zh = match motivo {
                    Recusa::Invalido => ".archive 文件无效，请重新下载模组。",
                    Recusa::NomeRepetido => "已加载同名 .archive 文件，请重命名该文件。",
                    Recusa::ByteNulo => "路径包含空字节，请重命名文件夹。",
                    Recusa::MotorNaoMontou => "游戏未加载该文件，请重新下载模组。",
                    Recusa::DepotOcupado => "游戏正在加载文件，模组可在加载完成后重试。",
                    Recusa::RotinaNativaIndisponivel => "BWMS 无法定位此游戏版本的归档加载函数。",
                };
                e.marcar_localizado(&raiz, cor_de_archive, motivo_de_arquivo(&rel(p), recusado, [pt, en, zh]));
            }
            for (p, motivo) in r.fora_do_jogo.iter().filter(|(p, _)| m.archives.contains(p)) {
                let (pt, en) = motivo.texto();
                use super::pasta_nativa::MotivoDeFora;
                let zh = match motivo {
                    MotivoDeFora::SemPastaDoJogo => "缺少 archive/Mac 文件夹。请验证游戏文件并重新启动。".to_string(),
                    MotivoDeFora::NaoCopiou(e) => format!("无法将文件复制到 archive/Mac/mod（{e}）。请检查磁盘空间和游戏文件夹权限，再重新启动。"),
                    MotivoDeFora::JogoNaoMontou => "游戏未加载 archive/Mac/mod 中的文件。请重新下载模组并重新启动。".to_string(),
                };
                e.marcar_localizado(&raiz, cor_de_archive, motivo_de_arquivo(&rel(p), ["não entrou", "not loaded", "未加载"], [&pt, &en, &zh]));
            }
            for (p, erro) in r.tweaks_recusados.iter().filter(|(p, _)| m.tweaks.contains(p)) {
                let detalhe = erro.lines().map(str::trim).collect::<Vec<_>>().join(" ");
                let arquivo = rel(p);
                e.marcar_localizado(
                    &raiz,
                    amarelo,
                    MotivoLocalizado::novo(format!("recusado / refused: {arquivo} — o tweak não foi lido / the tweak could not be read — {detalhe}"), [
                        format!("recusado: {arquivo} — o tweak não foi lido — {detalhe}"),
                        format!("refused: {arquivo} — the tweak could not be read — {detalhe}"),
                        format!("已拒绝: {arquivo} — 无法读取调整文件。详细信息：{detalhe}"),
                    ]),
                );
            }
            for x in &m.xls {
                let arquivo = format!("{PASTA_MODS}/{}: ", rel(x));
                if xl_fora.contains(x) {
                    e.marcar_localizado(&raiz, amarelo, motivo_de_arquivo(&rel(x), recusado, ["o .xl não foi lido", "the .xl could not be read", "无法读取 .xl 文件"]));
                } else if avisos.iter().any(|a| a.starts_with(&arquivo)) {
                    e.marcar_localizado(&raiz, amarelo, motivo_de_arquivo(&rel(x), aviso, ["parte do .xl ficou sem efeito", "part of the .xl has no effect", "部分 .xl 设置未生效"]));
                }
                let erro_de_tags = erro_de_config_de_tags(r, x);
                if let Some(erro) = erro_de_tags {
                    let arquivo = rel(x);
                    e.marcar_localizado(&raiz, amarelo, MotivoLocalizado::novo(
                        format!("{arquivo} — não foi possível gravar o JSON de overrides.tags / could not write overrides.tags JSON: {erro}"),
                        [
                            format!("{arquivo} — não foi possível gravar o JSON de overrides.tags ({erro}). Confira o espaço livre e a permissão da pasta do jogo."),
                            format!("{arquivo} — could not write overrides.tags JSON ({erro}). Check the free space and game folder permissions."),
                            format!("{arquivo}：无法写入 overrides.tags 的 JSON（{erro}）。请检查可用空间和游戏文件夹的权限。"),
                        ],
                    ));
                }
                if sem_efeito.iter().chain(secoes_sem_efeito).any(|(p, texto)| {
                    p == x && !(erro_de_tags.is_some() && texto.starts_with("overrides.tags ×"))
                }) {
                    e.marcar_localizado(
                        &raiz,
                        amarelo,
                        motivo_de_arquivo(&rel(x), aviso, ["o BWMS ainda não aplica parte deste .xl", "BWMS does not apply part of this .xl yet", "BWMS 暂不支持此 .xl 文件中的部分设置"]),
                    );
                }
                for conflito in conflitos_de_tags(r).iter().filter(|c| &c.xl == x) {
                    let arquivo = rel(x);
                    let chave = format!("overrides.tags.{}.{}", conflito.tag, conflito.componente);
                    let vencedor = rel(&conflito.vencedor);
                    e.marcar_localizado(&raiz, amarelo, MotivoLocalizado::novo(format!("{arquivo} — {}", texto_conflito_de_tag(conflito, &r.raiz)), [
                        format!("{arquivo} — conflito em {chave}. Prioridade de {vencedor}."),
                        format!("{arquivo} — conflict in {chave}. {vencedor} takes priority."),
                        format!("{arquivo}：{chave} 发生冲突，优先使用 {vencedor}。"),
                    ]));
                }
                for motivo in motivos_de_tags_em_outras_pastas(r, x) {
                    e.marcar_localizado(&raiz, amarelo, motivo);
                }
                // O `factories` só tem o caminho do jogo: o que ele não aplica fica sem efeito, e o mod entra em parte.
                for (_, motivo) in r.factories_sem_efeito.iter().filter(|(p, _)| p == x) {
                    let (pt, en) = motivo.texto();
                    let arquivo = rel(x);
                    let zh = match motivo {
                        Motivo::CsvForaDoJogo(csvs) => format!("游戏未加载这些工厂配置：{}。请重新安装包含这些 .csv 文件的 .archive。", csvs.join(", ")),
                        Motivo::SemPastaDoJogo => "缺少 archive/Mac 文件夹。请验证游戏文件。".to_string(),
                        Motivo::NaoGravou(erro) => format!("无法在 archive/Mac/mod 中写入 .json（{erro}）。请检查磁盘空间和游戏文件夹权限。"),
                        _ => en.clone(),
                    };
                    e.marcar_localizado(&raiz, amarelo, MotivoLocalizado::novo(
                        format!("aviso / warning: {arquivo} — itens (factories) sem efeito: {pt} / items (factories) have no effect: {en}"), [
                            format!("aviso: {arquivo} — itens (factories) sem efeito: {pt}"),
                            format!("warning: {arquivo} — items (factories) have no effect: {en}"),
                            format!("警告：{arquivo} 中的物品工厂配置未生效。{zh}"),
                        ],
                    ));
                }
            }
            // `.dll` não carrega no Mac: o mod que só traz isso não funciona; o que traz mais entra em parte.
            if !m.dlls.is_empty() {
                let so_isso = !outro_conteudo && !entrou_atalho;
                let cor = if so_isso { CorDoMod::Vermelho } else { amarelo };
                for dll in &m.dlls {
                    e.marcar_localizado(
                        &raiz,
                        cor,
                        motivo_de_arquivo(&rel(dll), ["fora", "left out", "已跳过"], ["plugin de Windows, não carrega no Mac", "Windows plugin, does not load on a Mac", "macOS 无法加载 Windows 的 .dll 插件"]),
                    );
                }
            }
        }
        // O id do `.xl` da `Mods/` na tabela é `Mods/<mod>/<caminho sem .xl>` (`id_na_tabela`).
        for (id, patch) in patches_fora {
            let Some(nome) = id.strip_prefix(&format!("{PASTA_MODS}/")).and_then(|resto| resto.split('/').next()) else { continue };
            if r.mods.iter().any(|m| m.nome == nome) {
                e.marcar_localizado(
                    &r.raiz.join(nome),
                    amarelo,
                    MotivoLocalizado::novo(format!("aviso / warning: o .xl aponta um recurso que o jogo não tem: {patch} / the .xl points to a resource the game does not have: {patch}"), [
                        format!("aviso: o .xl aponta um recurso que o jogo não tem: {patch}"),
                        format!("warning: the .xl points to a resource the game does not have: {patch}"),
                        format!("警告：游戏缺少 .xl 文件引用的资源：{patch}"),
                    ]),
                );
            }
        }
    }
    for i in 0..scripts.raizes.len() {
        for motivo in scripts.motivos[i].split('\n') {
            if let Some(detalhe) = crate::scripts::compilacao_no_lancamento::localizar_motivo(motivo) {
                e.marcar_localizado(&scripts.raizes[i], scripts.cores[i], detalhe);
            } else {
                e.marcar(&scripts.raizes[i], scripts.cores[i], motivo);
            }
        }
    }
    e.traducoes.extend(scripts.traducoes.clone());
    e
}

// Os testes que leem mods reais de fora da árvore do produto: submódulo daqui (os itens privados da `pasta_mods`), arquivo fora do export.
#[cfg(all(test, feature = "devtools"))]
#[path = "testes_com_mods_reais.rs"]
mod testes_com_mods_reais;

#[cfg(test)]
mod tests {
    use super::*;

    fn archives_manuais_no_disco(jogo: &Path) -> Vec<PathBuf> {
        super::super::pasta_nativa::archives_manuais(jogo).0
    }

    #[test]
    fn archives_manuais_na_aba_distinguem_montados_de_nomes_repetidos() {
        use crate::localizacao::IdiomaDaInterface::{ChinesSimplificado, Ingles, Portugues};
        use super::super::{lista_dos_mods, ModStatus};

        let jogo = pasta_de_teste("archives-manuais-na-aba");
        let ok = "archive/Mac/mod/novo/Casaco.archive";
        let solto = "archive/Mac/mod/Solto.archive";
        let antigo = "archive/Mac/mod/antigo/Casaco.archive";
        let invalido = "archive/Mac/mod/Truncado.archive";
        let reutilizado = "archive/Mac/mod/Comprado.archive";
        let bytes = archive_com(&[7, 8]);
        escrever_em(&jogo, &[
            (ok, &bytes),
            (solto, &bytes),
            (antigo, &bytes),
            (invalido, b"incompleto"),
            (reutilizado, &bytes),
            ("archive/Mac/mod/BWMS-Mods/0001/Espelho.archive", &bytes),
            ("OutroJogo/archive/Mac/mod/antigo/Casaco.archive", &bytes),
        ]);
        let alias = jogo.join("LinkDoJogo");
        std::os::unix::fs::symlink(&jogo, &alias).unwrap();

        // ArchiveInfo: o caminho em +0x10 é um red::String. O grupo real
        // guarda a contagem em +0x0c e a lista de grupos do depot em +0x10.
        let caminhos = [
            alias.join(ok).display().to_string(),
            "archive/MAC/mod/Solto.archive".to_string(),
            format!("./{reutilizado}"),
            jogo.join("OutroJogo").join(antigo).display().to_string(),
            format!("OutroJogo/{antigo}"),
            "outroarchive/mac/mod/antigo/Casaco.archive".to_string(),
            "archive/mac/mod/teste/archive/mac/mod/antigo/Casaco.archive".to_string(),
        ];
        let infos = caminhos.each_ref().map(|caminho| {
            let mut info = [0u64; 10];
            info[2] = caminho.as_ptr() as u64;
            info[4] = (0x4000_0000 | caminho.len() as u64) << 32;
            info
        });
        let mut grupo = [0u64; 7];
        grupo[0] = infos.as_ptr() as u64;
        grupo[1] = (infos.len() as u64) << 32;
        grupo[6] = 6;
        let mut depot = [0, 0, grupo.as_ptr() as u64, 1 << 32];
        let montados = unsafe { crate::arquivos_do_jogo::archives_no_depot(depot.as_mut_ptr().cast()) };
        assert_eq!(montados.len(), caminhos.len());
        assert_eq!(montados[0], (caminhos[0].clone(), 6));

        let arquivos = archives_manuais_no_disco(&jogo);
        let usos = HashMap::from([(jogo.join("Mods/Comprado/a.archive"), jogo.join(reutilizado))]);
        let e = Estado {
            plugins: Vec::new(),
            relatorio: None,
            secoes: Vec::new(),
            requisitos: Vec::new(),
            modio: ModsDoModIo::vazio(),
            conflitos: None,
            archives_manuais: estados_dos_archives_manuais(&jogo, &arquivos, &usos, &montados),
            avisos_de_archives_manuais: Vec::new(),
            penteados: Vec::new(),
            opcoes_cabelo: BTreeMap::new(),
            slots_ausentes: BTreeSet::new(),
            avisos_de_variantes: BTreeSet::new(),
        };
        let lista = lista_dos_mods::montar(Some(&jogo.join("Mods")), &luzes_de(&e), &e.modio, &[], &[]);
        assert_eq!(lista.contagem, [2, 1, 1, 0]);
        assert_eq!(lista.caminhos, [Caminho::Manual; 4]);
        for (arquivo, cor) in [(ok, ModStatus::Ok), (solto, ModStatus::Ok), (antigo, ModStatus::Warning), (invalido, ModStatus::Error)] {
            let i = lista.nomes.iter().position(|nome| nome == arquivo).unwrap();
            assert_eq!(lista.luzes[i], cor);
            assert_eq!(lista.indices_mais_novos(true).contains(&i), cor != ModStatus::Ok);
        }
        let i = lista.nomes.iter().position(|nome| nome == antigo).unwrap();
        for (idioma, fragmento) in [(Portugues, "não foi confirmada"), (Ingles, "did not confirm"), (ChinesSimplificado, "尚未确认")] {
            let motivo = lista.motivo_no_idioma(&lista.motivos[i], idioma);
            assert!(motivo.contains(antigo) && motivo.contains(fragmento), "{motivo}");
        }
        std::fs::remove_dir_all(jogo).expect("limpar fixture");
    }

    #[test]
    #[ignore = "requer o archive e o .xl de uma cópia do Virtual Atelier"]
    fn copia_manual_do_virtual_atelier_conserva_a_localizacao() {
        use super::super::pasta_nativa::{Via, PASTA_NATIVA};

        let fonte = PathBuf::from(std::env::var_os("BWMS_PROVA_ARCHIVE_ATELIER").unwrap());
        let arquivo = "VirtualAtelier.archive";
        assert_eq!(fonte.file_name(), Some(std::ffi::OsStr::new(arquivo)));
        let jogo = pasta_de_teste("archive-real-virtual-atelier");
        let origem = jogo.join("Mods/Virtual Atelier/archive/pc/mod").join(arquivo);
        let manual = jogo.join(PASTA_NATIVA).join("manual").join(arquivo);
        let copia_xl = origem.with_extension("archive.xl");
        std::fs::create_dir_all(origem.parent().unwrap()).unwrap();
        std::fs::create_dir_all(manual.parent().unwrap()).unwrap();
        std::fs::copy(&fonte, &origem).unwrap();
        std::fs::copy(&fonte, &manual).unwrap();
        std::fs::copy(fonte.with_extension("archive.xl"), &copia_xl).unwrap();

        let (relatorio, s) = preparar_com_a_pasta_nativa(&jogo, apply::ler_pasta_mods(&jogo));
        let r = relatorio.unwrap();
        assert_eq!(s.nativos, [(origem.clone(), manual.clone(), Via::Manual)]);
        assert_eq!(s.jsons.len(), 1);
        assert!(std::fs::read_to_string(&s.jsons[0]).unwrap().contains("virtual-atelier.json"));
        assert_eq!(std::fs::read(&origem).unwrap(), std::fs::read(&fonte).unwrap());
        assert_eq!(std::fs::read(&manual).unwrap(), std::fs::read(&fonte).unwrap());
        assert_eq!(std::fs::read(&copia_xl).unwrap(), std::fs::read(fonte.with_extension("archive.xl")).unwrap());
        assert!(texto_da_pasta_nativa(&r, &s).contains("1 .archive reutilizado(s) da instalação manual"));
        let reaproveitados = HashMap::from([(origem.clone(), manual)]);
        let montados = [(Caminho::Mods, "Virtual Atelier".into(), vec![origem])];
        let avisos = avisos_de_archives_manuais(&jogo, archives_manuais_no_disco(&jogo), &montados, &HashMap::new(), &reaproveitados);
        assert!(avisos[0].2.interface[0].contains("Archive manual reutilizado"));
        assert!(avisos[0].2.interface[2].contains("已复用手动安装的归档"));
        println!("Virtual Atelier: um único archive de instalação manual; localização preservada em {}", s.jsons[0].display());
        std::fs::remove_dir_all(jogo).unwrap();
    }

    #[test]
    fn archives_manuais_identicos_e_conflitantes_aparecem_sem_contar_o_espelho() {
        let jogo = pasta_de_teste("archives-manuais-duplicados");
        let raiz = jogo.join("Mods");
        let caminho = "Mods/Colares/roupa.archive";
        let manual = "archive/Mac/mod/antigos/renomeado.archive";
        let outra_versao = "archive/Mac/mod/arquivo-antigo.archive";
        let sem_conflito = "archive/Mac/mod/outra.archive";
        let original = archive_com(&[7, 9]);
        let versao_antiga = archive_com(&[7, 7, 10]);
        escrever_em(&jogo, &[
            (caminho, &original),
            (manual, &original),
            (outra_versao, &versao_antiga),
            (sem_conflito, &archive_com(&[12, 99])),
            ("archive/Mac/mod/BWMS-Mods/0001/roupa.archive", &original),
        ]);
        let arquivos = vec![jogo.join(caminho)];
        let mods = vec![ModDaPasta { nome: "Colares".into(), archives: arquivos.clone(), ..ModDaPasta::default() }];
        let e = Estado {
            plugins: Vec::new(),
            relatorio: Some(relatorio_de(&raiz, mods)),
            secoes: Vec::new(),
            requisitos: Vec::new(),
            modio: ModsDoModIo::vazio(),
            conflitos: Some(Vec::new()),
            archives_manuais: Vec::new(),
            avisos_de_archives_manuais: avisos_de_archives_manuais(&jogo, archives_manuais_no_disco(&jogo), &[(Caminho::Mods, "Colares".into(), arquivos)], &HashMap::new(), &HashMap::new()),
            penteados: Vec::new(),
            opcoes_cabelo: BTreeMap::new(),
            slots_ausentes: BTreeSet::new(),
            avisos_de_variantes: BTreeSet::new(),
        };
        assert_eq!(e.avisos_de_archives_manuais.len(), 2);
        let luzes = luzes_de(&e);
        let lista = super::super::lista_dos_mods::montar(Some(&raiz), &luzes, &e.modio, &[], &[]);
        assert_eq!(lista.luzes, [ModStatus::Warning]);
        assert!(lista.motivos[0].contains(caminho));
        assert!(lista.motivos[0].contains(manual));
        assert!(lista.motivos[0].contains(&format!("{outra_versao} têm 1 recurso(s) em comum")));
        assert!(!lista.motivos[0].contains(sem_conflito));
        assert!(!lista.motivos[0].contains("BWMS-Mods"));
        assert_eq!(std::fs::read(jogo.join(manual)).expect("cópia idêntica"), original);
        assert_eq!(std::fs::read(jogo.join(outra_versao)).expect("versão anterior"), versao_antiga);
        std::fs::remove_dir_all(jogo).expect("limpar fixture");
    }

    #[test]
    fn colisao_com_archive_manual_avisa_so_o_modio_habilitado() {
        use crate::localizacao::IdiomaDaInterface::{ChinesSimplificado, Ingles, Portugues};
        use super::super::{lista_dos_mods, mod_io, ModStatus};

        let jogo = pasta_de_teste("arquivo-manual-modio");
        let raiz = jogo.join("Mods");
        let pasta_modio = jogo.join("modio");
        let enabled = jogo.join("EnabledMods.json");
        let habilitado = pasta_modio.join("4000001");
        let espelhado = pasta_modio.join("4000003");
        let manual_igual = "archive/Mac/mod/manual-igual.archive";
        let manual_em_comum = "archive/Mac/mod/manual-parcial.archive";
        let original = archive_com(&[7, 9]);
        let comum = archive_com(&[13, 15]);
        let espelho = archive_com(&[27]);
        let lista_habilitada = format!(
            r#"{{"version":6,"enabled_mods":[{{"modPath":{},"modID":4000001,"modName":"Ativo"}},{{"modPath":{},"modID":4000003,"modName":"Espelhado"}}]}}"#,
            bwms_primitives::json::texto(&habilitado.display().to_string()),
            bwms_primitives::json::texto(&espelhado.display().to_string()),
        );
        std::fs::create_dir(&raiz).expect("criar pasta Mods do fixture");
        escrever_em(&jogo, &[
            (manual_igual, &original),
            (manual_em_comum, &comum),
            ("archive/Mac/mod/BWMS-Mods/0001/espelho.archive", &espelho),
            ("modio/4000001/archive/igual.archive", &original),
            ("modio/4000001/archive/parcial.archive", &archive_com(&[13, 23])),
            ("modio/4000002/archive/desligado.archive", &original),
            ("modio/4000003/archive/espelhado.archive", &espelho),
            ("EnabledMods.json", lista_habilitada.as_bytes()),
        ]);
        let modio = mod_io::ler_em(&pasta_modio, &enabled);
        assert_eq!(modio.luzes, [ModStatus::Ok, ModStatus::Ok, ModStatus::Inactive]);
        let ordem = modio.na_ordem_de_carga();
        let avisos = avisos_de_archives_manuais(&jogo, archives_manuais_no_disco(&jogo), &ordem, &HashMap::new(), &HashMap::new());
        assert_eq!(avisos.len(), 2);
        let e = Estado {
            plugins: Vec::new(),
            relatorio: Some(relatorio_de(&raiz, Vec::new())),
            secoes: Vec::new(),
            requisitos: Vec::new(),
            modio,
            conflitos: None,
            archives_manuais: Vec::new(),
            avisos_de_archives_manuais: avisos,
            penteados: Vec::new(),
            opcoes_cabelo: BTreeMap::new(),
            slots_ausentes: BTreeSet::new(),
            avisos_de_variantes: BTreeSet::new(),
        };
        let luzes = luzes_de(&e);
        let modio = modio_com_avisos(&e);
        let lista = lista_dos_mods::montar(Some(&raiz), &luzes, &modio, &[], &[]);
        assert_eq!(lista.caminhos, [Caminho::ModIo; 3]);
        assert_eq!(lista.luzes, [ModStatus::Warning, ModStatus::Ok, ModStatus::Inactive]);
        assert_eq!(lista.grupos[1].indices_da_visao(true), [0]);
        assert_eq!(lista.indices_mais_novos(true), [0]);
        assert!(lista.setas[0][0].starts_with('>'));
        let motivos: Vec<_> = lista.motivos[0].lines().collect();
        assert_eq!(motivos.len(), 2);
        assert!(motivos[0].contains(manual_igual) && motivos[0].contains("conteúdo idêntico"));
        assert!(motivos[1].contains(manual_em_comum) && motivos[1].contains("1 recurso(s) em comum no disco"));
        assert!(lista.motivo_no_idioma(motivos[1], Portugues).contains("Se os dois forem montados"));
        assert!(lista.motivo_no_idioma(motivos[1], Ingles).contains("If both mount"));
        assert!(lista.motivo_no_idioma(motivos[1], ChinesSimplificado).contains("若两者均已挂载"));
        assert!(lista.motivos[1].is_empty());
        assert!(!lista.motivos[2].contains(manual_igual));
        let sabido = Sabido { luzes: &luzes, modio: &modio, ..nada() };
        let relatorio = texto_do_relatorio(e.relatorio.as_ref().expect("relatório do fixture"), &sabido, &e.secoes);
        assert!(relatorio.contains(manual_igual) && relatorio.contains(manual_em_comum));
        assert!(!relatorio.contains(&jogo.display().to_string()));
        assert_eq!(std::fs::read(jogo.join(manual_igual)).expect("archive manual"), original);
        assert_eq!(std::fs::read(enabled).expect("EnabledMods.json"), lista_habilitada.as_bytes());
        std::fs::remove_dir_all(jogo).expect("limpar fixture");
    }

    #[test]
    fn penteado_aparece_no_detalhe_sem_transformar_o_mod_em_aviso() {
        let jogo = pasta_de_teste("penteado-aba-mods");
        let raiz = pasta(&jogo);
        let tpp = bwms_primitives::resource_path_hash("base/characters/head/player_base_heads/appearances/hairs/hh_009_pwa__hairs_079.app");
        let fpp = bwms_primitives::resource_path_hash("base/characters/head/player_base_heads/appearances/hairs/fpp/hh_009_pwa__hairs_079_fpp.app");
        escrever_em(&raiz, &[
            ("Cabelo/externo.archive", &archive_com(&[tpp])),
            ("Cabelo/interno.archive", &archive_com(&[fpp])),
        ]);
        let mut r = relatorio_de(&raiz, varrer(&apply::ler_pasta_mods(&jogo)));
        r.recusados = Some(Vec::new());
        let analise = analisar_archives(&r.aceitos());
        assert!(analise.conflitos.is_empty());
        assert_eq!(analise.penteados.len(), 1);
        let mut e = Estado {
            plugins: Vec::new(),
            relatorio: Some(r),
            secoes: Vec::new(),
            requisitos: Vec::new(),
            modio: ModsDoModIo::vazio(),
            conflitos: Some(analise.conflitos),
            archives_manuais: Vec::new(),
            avisos_de_archives_manuais: Vec::new(),
            penteados: analise.penteados,
            opcoes_cabelo: BTreeMap::new(),
            slots_ausentes: BTreeSet::new(),
            avisos_de_variantes: BTreeSet::new(),
        };
        let estados = luzes_de(&e);
        let lista = super::super::lista_dos_mods::montar(Some(&raiz), &estados, &e.modio, &[], &[]);
        assert_eq!(lista.nomes, ["Cabelo"]);
        assert_eq!(lista.luzes, [ModStatus::Ok]);
        assert!(lista.grupos[0].indices_da_visao(true).is_empty());
        for (idioma, esperado) in [
            (crate::localizacao::IdiomaDaInterface::Portugues, "Penteado 10 de V feminina (primeira e terceira pessoa, índice 9)."),
            (crate::localizacao::IdiomaDaInterface::Ingles, "Hairstyle 10 for Female V (first and third person, index 9)."),
            (crate::localizacao::IdiomaDaInterface::ChinesSimplificado, "女性 V的 10 号发型（第一及第三人称，索引 9）。"),
        ] {
            assert_eq!(lista.motivo_no_idioma(&lista.motivos[0], idioma), esperado);
        }

        e.relatorio.as_mut().unwrap().nativa = Some(super::super::pasta_nativa::Sincronia {
            avisos_de_troca: vec![(raiz.join("Cabelo/faltando.archive"), "arquivo ausente".into())],
            ..Default::default()
        });
        let estados = luzes_de(&e);
        let lista = super::super::lista_dos_mods::montar(Some(&raiz), &estados, &e.modio, &[], &[]);
        assert_eq!(lista.luzes, [ModStatus::Warning]);
        assert!(lista.motivos[0].contains("Troca de penteado não aplicada · Cabelo/faltando.archive"));
        e.relatorio.as_mut().unwrap().nativa = None;

        let r = e.relatorio.as_mut().unwrap();
        r.fora_do_jogo.push((raiz.join("Cabelo/interno.archive"), super::super::pasta_nativa::MotivoDeFora::JogoNaoMontou));
        e.penteados = analisar_archives(&r.aceitos()).penteados;
        assert!(e.penteados[0].1.terceira_pessoa);
        assert!(!e.penteados[0].1.primeira_pessoa);
        let estados = luzes_de(&e);
        let lista = super::super::lista_dos_mods::montar(Some(&raiz), &estados, &e.modio, &[], &[]);
        assert_eq!(lista.luzes, [ModStatus::Warning]);
        assert!(lista.motivos[0].contains("interno.archive"));
        assert!(lista.motivos[0].contains("terceira pessoa, índice 9"));
        assert!(!lista.motivos[0].contains("primeira e terceira pessoa"));
        std::fs::remove_dir_all(jogo).expect("limpar fixture");
    }

    #[test]
    fn requisitos_do_equipment_ex_vem_do_script_distribuido_e_da_guarda_original() {
        let formato_do_zip = concat!(
            "// EquipmentEx 1.3.0\r\n",
            "module EquipmentEx\r\n",
            "import Codeware.UI.*\r\n",
            "public abstract class CompatibilityManager {\r\n",
            "public static func RequiredCodeware() -> String = \"1.21.3\";\r\n",
            "public static func RequiredArchiveXL() -> String = \"1.28.7\";\r\n",
            "public static func RequiredTweakXL() -> String = \"1.12.1\";\r\n",
            "public static func CheckRequirements() -> Bool {\r\n",
            "return Codeware.Require(CompatibilityManager.RequiredCodeware())\r\n",
            "&& ArchiveXL.Require(CompatibilityManager.RequiredArchiveXL())\r\n",
            "&& TweakXL.Require(CompatibilityManager.RequiredTweakXL());\r\n",
            "}\r\n}\r\n",
        );
        assert_eq!(ler_requisitos_do_equipment_ex(formato_do_zip), Some(["1.21.3", "1.28.7", "1.12.1"]));
        let modificado = formato_do_zip.replace(
            "return Codeware.Require(CompatibilityManager.RequiredCodeware())",
            "return true;",
        );
        assert_eq!(ler_requisitos_do_equipment_ex(&modificado), None);

        let raiz = pasta_de_teste("requisitos-equipment-ex");
        escrever_em(&raiz, &[("EquipmentEx.reds", formato_do_zip.as_bytes())]);
        let motivos = requisitos_do_equipment_ex(&[raiz.join("EquipmentEx.reds")]);
        let linhas: Vec<_> = motivos.iter().map(|m| m.original.as_str()).collect();
        assert!(linhas.iter().any(|l| l.contains("Codeware 1.21.3")));
        assert!(linhas.iter().any(|l| l.contains("ArchiveXL 1.28.7")));
        assert!(!linhas.iter().any(|l| l.contains("TweakXL 1.12.1")));
        let manual = "r6/scripts/Equipamento";
        escrever_em(&raiz, &[("r6/scripts/Equipamento/EquipmentEx/CompatibilityManager.reds", formato_do_zip.as_bytes())]);
        let mut estado = EstadosDosMods::default();
        let avisos = marcar_requisitos_do_equipment_ex_manual(&raiz, &Default::default(), &mut estado);
        assert_eq!(avisos.len(), 2);
        assert!(avisos.iter().all(|a| a.starts_with(manual)));
        let lista = super::super::lista_dos_mods::montar(Some(&raiz.join("Mods")), &estado, &SEM_MODIO, &[], &[]);
        assert_eq!(lista.caminhos, [Caminho::Manual]);
        assert_eq!(lista.luzes, [ModStatus::Warning]);
        assert!(lista.motivos[0].contains("Codeware 1.21.3") && lista.motivos[0].contains("ArchiveXL 1.28.7"));
        std::fs::remove_dir_all(raiz).expect("limpar fixture");
    }

    #[cfg(feature = "lua")]
    #[test]
    fn diagnostico_lua_aparece_no_mod_certo_com_a_cor_correspondente() {
        use crate::mods_lua::{diagnostico::INIT, PASTA_DOS_MODS_LUA};

        let jogo = Path::new("/fixture-lua");
        let pacote = |nome: &str| jogo.join("Mods").join(nome).join(PASTA_DOS_MODS_LUA).join("script");
        let erro = |fase: &str| BTreeMap::from([(fase.to_string(), "detalhe".to_string())]);
        let direto = jogo.join(PASTA_DOS_MODS_LUA).join("Direto");
        let diagnosticos = BTreeMap::from([
            (pacote("ComArchive"), erro(INIT)),
            (pacote("SoLua"), erro(INIT)),
            (direto.clone(), erro("onUpdate")),
        ]);
        let mods = [ModDaPasta { nome: "ComArchive".into(), archives: vec![jogo.join("exemplo.archive")], ..ModDaPasta::default() }];
        let mut luzes = EstadosDosMods::default();
        aplicar_diagnosticos_lua(jogo, &mods, &diagnosticos, &mut luzes);
        assert_eq!(luzes.cor(&jogo.join("Mods/ComArchive")), Some(CorDoMod::Amarelo));
        assert_eq!(luzes.cor(&jogo.join("Mods/SoLua")), Some(CorDoMod::Vermelho));
        let lista = super::super::lista_dos_mods::montar(Some(&jogo.join("Mods")), &luzes, &ModsDoModIo::vazio(), &[], &[]);
        let i = lista.pastas.iter().position(|p| p == &direto).expect("mod da instalação manual");
        assert_eq!(lista.luzes[i], ModStatus::Warning);
        assert!(lista.motivos[i].contains("onUpdate"));
        assert!(lista.motivos[i].contains("detalhe"));
    }

    /// Pasta vazia em `temp_dir` para o teste; ele a apaga por caminho no fim.
    pub(super) fn pasta_de_teste(nome: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("bwms-pasta-mods-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    pub(super) fn escrever_em(raiz: &Path, arquivos: &[(&str, &[u8])]) {
        for (caminho, conteudo) in arquivos {
            let p = raiz.join(caminho);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, conteudo).unwrap();
        }
    }

    pub(super) fn relativos(raiz: &Path, v: &[PathBuf]) -> Vec<String> {
        v.iter().map(|p| p.strip_prefix(raiz).unwrap().to_string_lossy().into_owned()).collect()
    }

    /// `raiz` lida como a `Mods/` de um jogo.
    pub(super) fn ler(raiz: &Path) -> PastaMods {
        apply::ler_mods_da_raiz(raiz)
    }

    #[test]
    fn archives_acha_em_qualquer_profundidade_e_ordena_como_o_windows() {
        let raiz = pasta_de_teste("archives");
        escrever_em(
            &raiz,
            &[
                ("Mod B/b.archive", b"x"),
                ("Mod A/archive/pc/mod/a.archive", b"x"),
                ("Mod A/archive/pc/mod/a.archive.xl", b"x"),
                ("Mod A/r6/scripts/a.reds", b"x"),
                ("Mod C/CAIXA.ARCHIVE", b"x"),
                (".oculto/o.archive", b"x"),
                ("Mod D/.escondido.archive", b"x"),
            ],
        );
        assert_eq!(relativos(&raiz, &archives(&raiz)), ["Mod A/archive/pc/mod/a.archive", "Mod B/b.archive", "Mod C/CAIXA.ARCHIVE"]);
        assert!(archives(&raiz.join("nao-existe")).is_empty());
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// A lista da compilação do lançamento: todo `.reds`, em ordem de caminho, sem nome com ponto e sem seguir link. `zz.REDS` fica fora: o
    /// `scc` compara a extensão exata.
    #[test]
    fn reds_em_ordem_de_caminho_com_as_exclusoes_dos_archives() {
        let raiz = pasta_de_teste("reds");
        escrever_em(
            &raiz,
            &[
                ("Mod B/r6/scripts/b.reds", b"x"),
                ("Mod A/r6/scripts/z/zz.REDS", b"x"),
                ("Mod A/r6/scripts/z/yy.reds", b"x"),
                ("Mod A/r6/scripts/a.reds", b"x"),
                ("solto.reds", b"x"),
                ("Mod A/.git/x.reds", b"x"),
                ("Mod A/.pulado.reds", b"x"),
                ("Mod A/leia.txt", b"x"),
            ],
        );
        let fora = pasta_de_teste("reds-fora");
        escrever_em(&fora, &[("de-fora.reds", b"x")]);
        std::os::unix::fs::symlink(&fora, raiz.join("Mod C")).unwrap();
        std::os::unix::fs::symlink(fora.join("de-fora.reds"), raiz.join("Mod B/link.reds")).unwrap();
        assert_eq!(relativos(&raiz, &reds(&raiz)), ["Mod A/r6/scripts/a.reds", "Mod A/r6/scripts/z/yy.reds", "Mod B/r6/scripts/b.reds", "solto.reds"]);
        let _ = std::fs::remove_dir_all(&raiz);
        let _ = std::fs::remove_dir_all(&fora);
    }

    #[test]
    fn tipo_do_arquivo_pelo_caminho_dentro_da_pasta() {
        let t = |s: &str| tipo(Path::new(s));
        assert_eq!(t("M/archive/pc/mod/x.archive"), Some(Tipo::Archive));
        assert_eq!(t("M/archive/pc/mod/x.archive.xl"), Some(Tipo::Xl));
        assert_eq!(t("M/solto.XL"), Some(Tipo::Xl));
        assert_eq!(t("M/r6/scripts/x.reds"), Some(Tipo::Reds));
        assert_eq!(t("M/r6/scripts/X.REDS"), None, "o scc compara a extensão exata");
        assert_eq!(t("M/r6/scripts/x.Reds"), None);
        assert_eq!(t("M/bin/x64/plugins/cyber_engine_tweaks/mods/m/init.lua"), Some(Tipo::Lua));
        assert_eq!(t("M/red4ext/plugins/p/p.DLL"), Some(Tipo::Dll));
        // Tweak: debaixo de r6/tweaks (em qualquer caixa) ou solto fora das árvores do jogo.
        assert_eq!(t("M/r6/tweaks/autor/x.yaml"), Some(Tipo::Tweak));
        assert_eq!(t("M/R6/Tweaks/x.tweak"), Some(Tipo::Tweak));
        assert_eq!(t("r6/tweaks/x.yml"), Some(Tipo::Tweak));
        assert_eq!(t("M/x.yaml"), Some(Tipo::Tweak));
        assert_eq!(t("M/extras/x.yaml"), Some(Tipo::Tweak));
        assert_eq!(t("x.yaml"), Some(Tipo::Tweak));
        assert_eq!(t("M/bin/x64/plugins/cyber_engine_tweaks/mods/m/config.yaml"), None);
        assert_eq!(t("M/red4ext/plugins/p/config.yaml"), None);
        assert_eq!(t("M/r6/config/x.yaml"), None);
        assert_eq!(t("M/archive/pc/mod/x.yaml"), None);
        // Fora da lista: não vira linha.
        assert_eq!(t("M/r6/config/redsUserHints/x.toml"), None);
        assert_eq!(t("M/leia.md"), None);
        assert_eq!(t("M/sem-extensao"), None);
    }

    /// Cada pasta de 1º nível (ou arquivo solto) é um mod, na ordem de carga; o relatório na raiz não conta.
    #[test]
    fn varredura_agrupa_por_pasta_de_primeiro_nivel_na_ordem_de_carga() {
        let raiz = pasta_de_teste("varredura");
        escrever_em(
            &raiz,
            &[
                ("Mod A/archive/pc/mod/a.archive", b"x"),
                ("Mod A/archive/pc/mod/a.archive.xl", b"x"),
                ("Mod A/r6/tweaks/a.yaml", b"x"),
                ("Mod A b/b.archive", b"x"),
                ("Mod A/r6/scripts/a.reds", b"x"),
                ("Codigo Lua/bin/x64/plugins/cyber_engine_tweaks/mods/c/init.lua", b"x"),
                ("Codigo Lua/bin/x64/plugins/cyber_engine_tweaks/mods/c/ui.lua", b"x"),
                ("Plug/red4ext/plugins/p/p.dll", b"x"),
                ("Leia/leia.txt", b"x"),
                ("solto.archive", b"x"),
                (RELATORIO, b"velho"),
            ],
        );
        let mods = varrer(&ler(&raiz));
        let nomes: Vec<&str> = mods.iter().map(|m| m.nome.as_str()).collect();
        // "Mod A b/" vem antes de "Mod A/" em bytes (' ' < '/'): é também a ordem de carga dos archives.
        assert_eq!(nomes, ["Codigo Lua", "Leia", "Mod A b", "Mod A", "Plug", "solto.archive"]);
        let a = &mods[3];
        assert_eq!((a.archives.len(), a.xls.len(), a.tweaks.len(), a.reds.len(), a.luas, a.dlls.len()), (1, 1, 1, 1, 0, 0));
        assert_eq!((mods[0].luas, mods[4].dlls.len(), mods[5].archives.len()), (2, 1, 1));
        assert_eq!(relativos(&raiz, &mods[4].dlls), ["Plug/red4ext/plugins/p/p.dll"]);
        assert_eq!(mods[1], ModDaPasta { nome: "Leia".into(), ..ModDaPasta::default() });
        let em_ordem: Vec<PathBuf> = mods.iter().flat_map(|m| m.archives.clone()).collect();
        assert_eq!(em_ordem, archives(&raiz), "a ordem dos mods é a de carga dos archives");
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// A leitura do boot serve a lista da compilação (`reds`) e o `preparar` sem andar a pasta de novo; o `preparar` a tira, e depois quem
    /// pede a lista anda a pasta. A leitura de uma `Mods/` não serve a outra pasta.
    #[test]
    fn leitura_do_boot_serve_a_compilacao_e_o_preparar_uma_vez() {
        let jogo = pasta_de_teste("leitura-do-boot");
        let raiz = pasta(&jogo);
        escrever_em(&raiz, &[("A/r6/scripts/a.reds", b"x"), ("A/a.archive", b"x")]);
        *leitura_do_boot() = Some(apply::ler_pasta_mods(&jogo));
        // O que entra depois da leitura fica fora da lista do boot.
        escrever_em(&raiz, &[("B/b.reds", b"x")]);
        assert_eq!(relativos(&raiz, &reds(&raiz)), ["A/r6/scripts/a.reds"]);
        let outra = pasta_de_teste("leitura-do-boot-outra");
        escrever_em(&outra, &[("c.reds", b"x")]);
        assert_eq!(relativos(&outra, &reds(&outra)), ["c.reds"]);
        let r = preparar(&jogo).expect("relatório");
        assert_eq!(r.mods.iter().map(|m| m.nome.as_str()).collect::<Vec<_>>(), ["A"]);
        assert!(leitura_do_boot().is_none(), "o preparar tira a leitura do boot");
        assert_eq!(relativos(&raiz, &reds(&raiz)), ["A/r6/scripts/a.reds", "B/b.reds"]);
        let _ = std::fs::remove_dir_all(&jogo);
        let _ = std::fs::remove_dir_all(&outra);
    }

    /// `RDAR` v12 com o índice em 4096 e um recurso por hash.
    fn archive_com(hashes: &[u64]) -> Vec<u8> {
        let mut indice = vec![0u8; 16];
        indice.extend_from_slice(&(hashes.len() as u32).to_le_bytes());
        indice.extend_from_slice(&[0u8; 8]);
        for h in hashes {
            indice.extend_from_slice(&h.to_le_bytes());
            indice.extend_from_slice(&[0u8; bwms_primitives::rdar::TAMANHO_DO_RECURSO - 8]);
        }
        let mut b = vec![0u8; 4096];
        b[..4].copy_from_slice(b"RDAR");
        b[4..8].copy_from_slice(&12u32.to_le_bytes());
        b[8..16].copy_from_slice(&4096u64.to_le_bytes());
        b[16..20].copy_from_slice(&(indice.len() as u32).to_le_bytes());
        b.extend_from_slice(&indice);
        b
    }

    /// Os 2 caminhos pelo índice dos archives: a `Mods/` vence o mod.io (a cópia, no mod de teste do roteiro, do archive de um mod do mod.io), e entre dois do mod.io
    /// vence o de id menor. O relatório diz quem vence e o que fazer; o mod.io que perde fica amarelo com o nome de quem vence; o bloco de cada
    /// mod da `Mods/` traz a luz e o motivo que vem de fora dele (a compilação), sem caminho da máquina; a seção do mod.io lista cada um.
    #[test]
    fn conflitos_e_luzes_dos_dois_caminhos_no_relatorio() {
        let jogo = pasta_de_teste("dois-caminhos");
        let raiz = pasta(&jogo);
        let fct = 0xffa23560ec50cdc4u64;
        escrever_em(
            &raiz,
            &[
                ("BWMS Teste ModIO/archive/pc/mod/ModDois.archive", &archive_com(&[fct])),
                ("Quebrado/r6/scripts/q.reds", b"// q"),
            ],
        );
        let (lcdt, outro) = (jogo.join("modio/mods/6428265"), jogo.join("modio/mods/6500000"));
        escrever_em(
            &jogo,
            &[("modio/mods/6428265/archive/ModDois.archive", &archive_com(&[fct, 7])), ("modio/mods/6500000/archive/b.archive", &archive_com(&[7]))],
        );
        let enabled = jogo.join("EnabledMods.json");
        let item = |p: &Path, id: u32, nome: &str| {
            format!(
                "{{\"modPath\": {}, \"modID\": {id}, \"modName\": {}}}",
                bwms_primitives::json::texto(&p.display().to_string()),
                bwms_primitives::json::texto(nome)
            )
        };
        std::fs::write(&enabled, format!("{{\"enabled_mods\": [{}, {}]}}", item(&outro, 6500000, "Outro"), item(&lcdt, 6428265, "Mod Dois"))).unwrap();
        let modio = super::super::mod_io::ler_em(&jogo.join("modio/mods"), &enabled);
        let mods = varrer(&ler(&raiz));
        let mut ordem: Vec<(Caminho, String, Vec<PathBuf>)> = mods.iter().map(|m| (Caminho::Mods, m.nome.clone(), m.archives.clone())).collect();
        ordem.extend(modio.na_ordem_de_carga());
        let cs = analisar_archives(&ordem).conflitos;
        let (lc, ou) = ("Mod Dois (mod.io 6428265)", "Outro (mod.io 6500000)");
        let pares: Vec<(&str, &str, usize, Caminho, Caminho)> = cs.iter().map(|c| (c.vence.as_str(), c.perde.as_str(), c.recursos, c.vence_no, c.perde_no)).collect();
        assert_eq!(pares, [("BWMS Teste ModIO", lc, 1, Caminho::Mods, Caminho::ModIo), (lc, ou, 1, Caminho::ModIo, Caminho::ModIo)]);

        let mut r = relatorio_de(&raiz, mods);
        r.recusados = Some(Vec::new());
        let mut scripts = EstadosDosMods::default();
        let erro = format!("erro / error: {}:5: [UNRESOLVED_FN] f", raiz.join("Quebrado/r6/scripts/q.reds").display());
        scripts.marcar(&raiz.join("Quebrado"), CorDoMod::Vermelho, &erro);
        let luzes = luzes_com(Some(&r), &scripts, &[], Some(&cs));
        let modio = modio.com_perdas(&cs);
        let texto = texto_do_relatorio(&r, &Sabido { luzes: &luzes, conflitos: Some(&cs), modio: &modio, ..nada() }, &[]);
        for linha in [
            "[BWMS Teste ModIO]\nluz / light: verde / green\nentrou / loaded: 1 .archive\n".to_string(),
            "[Quebrado]\nluz / light: vermelho / red (não funciona / does not work)\n  motivo / reason: erro / error: \
             Mods/Quebrado/r6/scripts/q.reds:5: [UNRESOLVED_FN] f\n"
                .to_string(),
            format!(
                "BWMS Teste ModIO (Mods) x {lc} (mod.io): 1 recurso(s) em comum, vence BWMS Teste ModIO: no .archive a pasta Mods vence o mod.io; \
                 para o mod.io vencer, tire o mod da pasta Mods / 1 shared resource(s), BWMS Teste ModIO wins: in archives the Mods folder beats \
                 mod.io; for the mod.io mod to win, take the mod out of the Mods folder\n"
            ),
            format!("{lc} (mod.io) x {ou} (mod.io): 1 recurso(s) em comum, vence {lc}: entre mods do mod.io vence o de id menor"),
            format!(
                "{lc}: luz / light: amarelo / yellow (entrou em parte / partly loaded)\n  motivo / reason: perde 1 recurso(s) para BWMS Teste \
                 ModIO (Mods) no .archive / loses 1 resource(s) to BWMS Teste ModIO (Mods) in archives\n"
            ),
            format!("{ou}: luz / light: amarelo / yellow (entrou em parte / partly loaded)\n  motivo / reason: perde 1 recurso(s) para {lc} (mod.io)"),
        ] {
            assert!(texto.contains(&linha), "falta {linha:?} em:\n{texto}");
        }
        assert!(!texto.contains(&jogo.display().to_string()), "caminho da máquina no relatório:\n{texto}");
        assert!(texto.contains("[mod.io]\nO jogo carrega estes mods sozinho"), "{texto}");
        let _ = std::fs::remove_dir_all(&jogo);
    }

    /// A luz de cada mod e os conflitos que a lane M do roteiro deve ver, medidos fora do jogo sobre uma cópia da `Mods/` de teste e o mod.io
    /// real da máquina (só leitura): `BWMS_MEDIDA_JOGO=<jogo falso com Mods/> cargo test --lib luzes_da_mods_de_teste -- --ignored --nocapture`.
    /// Sem a compilação dos scripts (o estado dela é o do boot) e sem a carga dos archives (todo archive válido conta como montado).
    #[test]
    #[ignore]
    fn luzes_da_mods_de_teste() {
        let Some(jogo) = std::env::var_os("BWMS_MEDIDA_JOGO").map(PathBuf::from) else { return };
        let home = std::env::var_os("HOME").map(PathBuf::from).expect("HOME");
        let r = preparar(&jogo).expect("o jogo falso tem Mods/");
        let modio = super::super::mod_io::ler(&home);
        let mut ordem = r.aceitos();
        ordem.extend(modio.na_ordem_de_carga());
        let cs = analisar_archives(&ordem).conflitos;
        let luzes = luzes_com(Some(&r), &EstadosDosMods::default(), &[], Some(&cs));
        let modio = modio.com_perdas(&cs);
        super::super::lista_dos_mods::publicar(super::super::lista_dos_mods::montar(Some(&r.raiz), &luzes, &modio, &cs, &[]));
        println!("{}", super::super::lista_dos_mods::veredito());
        for i in 0..luzes.raizes.len() {
            println!("  {} = {:?}: {}", luzes.raizes[i].display(), luzes.cores[i], luzes.motivos[i].replace('\n', " | "));
        }
    }

    /// O 1º na ordem de carga vence; recurso repetido dentro do mesmo mod não conta; archive inválido não disputa nada.
    #[test]
    fn conflitos_contam_por_par_e_o_primeiro_vence() {
        let raiz = pasta_de_teste("conflitos");
        escrever_em(
            &raiz,
            &[
                ("A/a1.archive", &archive_com(&[1, 2, 3])),
                ("A/a2.archive", &archive_com(&[3, 4])),
                ("B/b.archive", &archive_com(&[2, 3, 4, 9])),
                ("C/c.archive", &archive_com(&[4, 5])),
                ("D/d.archive", b"isto nao e um archive"),
            ],
        );
        let mods: Vec<(Caminho, String, Vec<PathBuf>)> = varrer(&ler(&raiz)).into_iter().map(|m| (Caminho::Mods, m.nome, m.archives)).collect();
        let c = analisar_archives(&mods).conflitos;
        let pares: Vec<(&str, &str, usize)> = c.iter().map(|c| (c.vence.as_str(), c.perde.as_str(), c.recursos)).collect();
        assert_eq!(pares, [("A", "B", 3), ("A", "C", 1)]);
        assert_eq!(crate::arquivos_do_jogo::hashes_do_archive(&raiz.join("A/a2.archive")), Some(vec![3, 4]));
        assert_eq!(crate::arquivos_do_jogo::hashes_do_archive(&raiz.join("D/d.archive")), None);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// O boot regrava pelo escritor do motor a cada abertura: sem `.xl` as tabelas saem vazias, com `.xl` são gravadas, e a tabela que não
    /// grava vira o texto do erro para o relatório.
    #[test]
    fn tabelas_do_boot_pelo_escritor_do_motor() {
        let jogo = pasta_de_teste("tabelas");
        escrever_em(&pasta(&jogo), &[("Sem Xl/x.archive", b"x")]);
        let Tabelas::Gravadas { tabelas, .. } = gravar_tabelas(&jogo, &apply::ler_pasta_mods(&jogo)) else { panic!("tabelas não gravadas") };
        assert_eq!((tabelas.xl_lidos, tabelas.reslink_pairs), (0, 0));

        escrever_em(&pasta(&jogo), &[("Com Xl/archive/pc/mod/c.archive.xl", b"resource:\n  link:\n    base\\a.ent: modc\\a.ent\n")]);
        let Tabelas::Gravadas { tabelas, .. } = gravar_tabelas(&jogo, &apply::ler_pasta_mods(&jogo)) else { panic!("tabelas não gravadas") };
        assert_eq!((tabelas.xl_lidos, tabelas.reslink_pairs), (1, 1));

        std::fs::remove_file(jogo.join("red4ext/bwms-reslink.txt")).unwrap();
        std::fs::create_dir_all(jogo.join("red4ext/bwms-reslink.txt/ocupado")).unwrap();
        let Tabelas::Falhou(erro) = gravar_tabelas(&jogo, &apply::ler_pasta_mods(&jogo)) else { panic!("tabela que não grava devia falhar") };
        assert!(erro.contains("bwms-reslink.txt") && erro.contains("abra o jogo de novo"), "{erro}");
        let _ = std::fs::remove_dir_all(&jogo);
    }

    /// Do `.xl` ao relatório, pelo parse e pelo escritor do motor: o `context` do `resource.fix`, a seção `animations` e a seção que o
    /// parser não reconhece saem como limite do BWMS, sem mandar corrigir; a entrada em formato inválido do mesmo `.xl` manda.
    #[test]
    fn limite_do_bwms_no_xl_vai_ao_relatorio_sem_mandar_corrigir() {
        let jogo = pasta_de_teste("limites-do-xl");
        escrever_em(
            &pasta(&jogo),
            &[(
                "M/m.xl",
                b"resource:\n  fix:\n    a.mesh:\n      names:\n        m1: m2\n      context:\n        p: v\n\
                  animations:\n  - entity: player_ma_tpp\n    set: m\\anims.anims\ncustomNodes: x\nfactories:\n  a: b\n",
            )],
        );
        let texto = texto_do_boot(&jogo, &[]).expect("relatório");
        let corrigir = "aviso / warning: m.xl — parte do .xl ficou sem efeito; corrija o arquivo e abra o jogo de novo / part of the .xl has \
                        no effect; fix the file and start the game again\n  detalhe / detail: factories: formato inválido (parte ignorada); \
                        use um valor ou uma lista de valores\naviso / warning: m.xl — o BWMS ainda não aplica parte deste .xl";
        assert!(texto.contains("[M]\nentrou / loaded: 1 .xl\n"), "{texto}");
        assert!(texto.contains(corrigir), "{texto}");
        let limites = texto.split_once("o BWMS ainda não aplica parte deste .xl").map(|(_, d)| d).unwrap_or_default();
        let detalhes: Vec<&str> = limites.lines().filter_map(|l| l.strip_prefix("  detalhe / detail: ")).collect();
        // O `context` do `resource.fix` vai ao estado de mesh nativo (S12): não é mais limite.
        assert_eq!(detalhes.len(), 2, "{texto}");
        assert_eq!(detalhes[0], "animations ×1: o BWMS ainda não aplica esta seção (sem efeito no jogo); nada a corrigir no arquivo");
        assert_eq!(detalhes[1], "customNodes: seção que o BWMS não reconhece (sem efeito no jogo); confira o nome da seção, e se o mod roda no Windows não há o que corrigir");
        let _ = std::fs::remove_dir_all(&jogo);
    }

    /// O tweak que o parser da aplicação recusa sai com o erro; o bom e o `.reds` não.
    #[test]
    fn tweak_que_nao_parseia_e_recusado_na_varredura() {
        let raiz = pasta_de_teste("tweaks-recusados");
        escrever_em(
            &raiz,
            &[
                ("A/r6/tweaks/bom.yaml", b"Items.X:\n  quality: Quality.Rare\n"),
                ("A/r6/tweaks/tab.yaml", b"Items.X:\n\tquality: Quality.Rare\n"),
                ("solto.tweak", b"isto nao e tweak (\n"),
            ],
        );
        let recusados = tweaks_recusados(&varrer(&ler(&raiz)));
        let nomes: Vec<String> = recusados.iter().map(|(p, _)| p.strip_prefix(&raiz).unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(nomes, ["A/r6/tweaks/tab.yaml", "solto.tweak"]);
        assert!(recusados[0].1.starts_with("o YAML não parseou: linha 2"), "{recusados:?}");
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// O mod de teste que o integrador copia para a `Mods/` (`teste-mods/BWMS Teste Tweaks`): os dois arquivos são tweaks do mod, na ordem
    /// de caminho (o `.tweak` antes do `.yaml`, que clona depois do que o `.tweak` gravou), viram as operações que o roteiro confere pelo parser
    /// da aplicação, e o relatório diz que foram lidos, sem recusa. Lido do disco na execução: o arquivo copiado é o arquivo testado. O mod
    /// é de dev e fica fora do export público (`dist/export-github.sh`); sem a pasta, pula. Com a pasta, arquivo faltando é falha.
    #[test]
    fn mod_de_teste_de_tweaks_entra_pela_pasta_mods() {
        let tweaks_do_mod = Path::new(env!("CARGO_MANIFEST_DIR")).join("../teste-mods/BWMS Teste Tweaks/r6/tweaks");
        if !tweaks_do_mod.is_dir() {
            eprintln!("mod de teste ausente em {}: teste pulado", tweaks_do_mod.display());
            return;
        }
        let do_mod = |nome: &str| std::fs::read(tweaks_do_mod.join(nome)).expect("arquivo do mod de teste");
        let (fonte_yaml, fonte_tweak) = (do_mod("bwms-teste-pasta-mods.yaml"), do_mod("bwms-teste-pasta-mods.tweak"));
        let jogo = pasta_de_teste("mod-de-teste-tweaks");
        let raiz = pasta(&jogo);
        let (yaml, tweak) =
            ("BWMS Teste Tweaks/r6/tweaks/bwms-teste-pasta-mods.yaml", "BWMS Teste Tweaks/r6/tweaks/bwms-teste-pasta-mods.tweak");
        escrever_em(&raiz, &[(yaml, fonte_yaml.as_slice()), (tweak, fonte_tweak.as_slice())]);

        assert_eq!(relativos(&raiz, &tweaks(&raiz)), [tweak, yaml]);
        let mods = varrer(&ler(&raiz));
        assert_eq!(mods.len(), 1);
        assert_eq!((mods[0].nome.as_str(), mods[0].tweaks.len()), ("BWMS Teste Tweaks", 2));
        assert!(tweaks_recusados(&mods).is_empty());

        use bwms_primitives::operacoes::{EditOp, Op};
        let ops = |p: &Path| -> Vec<String> {
            crate::tweakdb::ops_do_arquivo(&p.to_string_lossy(), || false)
                .expect("o parser da aplicação aceita o arquivo")
                .iter()
                .map(|o| match o {
                    Op::Clone { record, base } => format!("clone {record} <- {base}"),
                    Op::Create { record, class } => format!("create {record} {class}"),
                    Op::Edit { flat, op: EditOp::Assign(v) } => format!("{flat} = {v}"),
                    Op::Criar { flat, tipo, op: EditOp::Assign(v) } => format!("{flat}: {tipo} = {v}"),
                    Op::Edit { flat, op: EditOp::Append(v) } => format!("{flat} += {v}"),
                    Op::Edit { flat, .. } | Op::Criar { flat, .. } => format!("{flat}: fora deste mod"),
                })
                .collect()
        };
        assert_eq!(
            ops(&mods[0].tweaks[0]),
            [
                "Items.GrenadeIncendiarySticky.hardDifficultySelfDamagePerTick = 4.75",
                "Items.GrenadeIncendiarySticky.bwmsTesteNivel: Int32 = 3",
                "Items.GrenadeIncendiarySticky.visualTags += BwmsTesteAppend",
                "clone Items.BwmsTestePastaGranada2 <- Items.GrenadeIncendiarySticky",
                "Items.BwmsTestePastaGranada2.storyDifficultySelfDamagePerTick = 0.75",
            ]
        );
        assert_eq!(
            ops(&mods[0].tweaks[1]),
            [
                "Items.GrenadeIncendiarySticky.shallowWaterDepth = -0.25",
                "Items.GrenadeIncendiarySticky.rotationAxesSpeeds = [180, 90.5]",
                "Items.GrenadeIncendiarySticky.appearanceSuffixesOwnerOverride += true",
                "Items.GrenadeIncendiarySticky.visualTags = [Default, BwmsTesteTroca]",
                "clone Items.BwmsTestePastaGranada <- Items.GrenadeIncendiarySticky",
                "Items.BwmsTestePastaGranada.attackDuration: Float = 3.25",
                "Items.BwmsTestePastaGranada.bwmsTestePeso: Float = 0.5",
                "Items.BwmsTestePastaGranada.bwmsTesteNome: String = GranadaBWMS",
                "create Modifiers.BwmsTestePastaModificador ConstantStatModifier",
                "Modifiers.BwmsTestePastaModificador.value = 12.5",
                "Bwms.TestePastaMods.inteiro: Int32 = 7",
            ]
        );

        let texto = texto_do_boot(&jogo, &[]).expect("relatório");
        assert!(
            texto.contains("\n[BWMS Teste Tweaks]\ntweaks: 2 lido(s) — aplicado(s) ao carregar o save / 2 read — applied when a save loads\n"),
            "{texto}"
        );
        assert!(!texto.contains("recusado"), "{texto}");
        let _ = std::fs::remove_dir_all(&jogo);
    }

    fn relatorio_de(raiz: &Path, mods: Vec<ModDaPasta>) -> Relatorio {
        Relatorio {
            raiz: raiz.to_path_buf(),
            mods,
            tabelas: Tabelas::Gravadas { tabelas: TabelasDosXl::default(), avisos: Vec::new() },
            tweaks_recusados: Vec::new(),
            atalhos: None,
            recusados: None,
            nativa: None,
            fora_do_jogo: Vec::new(),
            factories_sem_efeito: Vec::new(),
            factories_a_conferir: Vec::new(),
        }
    }

    #[test]
    fn relatorio_interrompido_registra_script_e_plugin_sem_preparar_o_jogo() {
        let jogo = pasta_de_teste("relatorio-interrompido");
        let cache = jogo.join("r6/cache/final.redscripts");
        let caminho = jogo.join("red4ext/plugins/ExemploIntel.dylib");
        std::fs::create_dir_all(cache.parent().unwrap()).unwrap();
        std::fs::create_dir_all(caminho.parent().unwrap()).unwrap();
        std::fs::write(&cache, b"cache preservado").unwrap();
        let mut intel = [0; 32];
        intel[..4].copy_from_slice(&0xfeed_facfu32.to_le_bytes());
        intel[4..8].copy_from_slice(&0x0100_0007u32.to_le_bytes());
        intel[12..16].copy_from_slice(&6u32.to_le_bytes());
        std::fs::write(&caminho, intel).unwrap();
        let plugins = super::super::plugins::plugins_incompativeis(caminho.parent().unwrap());
        let fonte = jogo.join("r6/scripts/Cliente/cliente.reds");
        let secoes = [("Scripts".into(), vec![format!("native sem registro / unregistered native: {}:7 Cliente.Buscar", fonte.display())])];
        assert!(!pasta(&jogo).exists());

        gravar_relatorio_breve(&jogo, Some("Cache incompatível."), &plugins, &secoes).expect("gravar sem preparar a pasta de mods");
        let texto = std::fs::read_to_string(pasta(&jogo).join(RELATORIO)).unwrap();
        assert!(texto.contains("[Inicialização interrompida / Startup interrupted]\nCache incompatível."));
        assert!(texto.contains("[Plugins nativos / Native plugins]\nred4ext/plugins/ExemploIntel.dylib: erro / error"));
        assert!(texto.contains("Intel (x86_64)") && texto.contains("Apple Silicon"));
        assert!(texto.contains("[Scripts]\nnative sem registro / unregistered native: r6/scripts/Cliente/cliente.reds:7 Cliente.Buscar"));
        assert!(!texto.contains(&jogo.display().to_string()));
        assert_eq!(std::fs::read(&cache).unwrap(), b"cache preservado");
        assert!(!jogo.join("archive").exists());
        assert!(!jogo.join("r6/scripts").exists());
        std::fs::remove_dir_all(jogo).unwrap();
    }

    #[test]
    fn relatorio_validacao_registra_erro_do_motor_e_retorno_do_plugin() {
        let jogo = pasta_de_teste("relatorio-validacao");
        let arquivo = "red4ext/plugins/Prova.dylib";
        let mut e = Estado {
            plugins: vec![super::super::plugins::EstadoDePlugin {
                caminho: jogo.join(arquivo),
                luz: ModStatus::Warning,
                motivos: vec![MotivoLocalizado::com_contexto(arquivo, [
                    "bwms_plugin_main retornou o código 17",
                    "bwms_plugin_main returned code 17",
                    "bwms_plugin_main 返回代码 17",
                ])],
            }],
            relatorio: None,
            secoes: Vec::new(),
            requisitos: Vec::new(),
            modio: ModsDoModIo::vazio(),
            conflitos: None,
            archives_manuais: Vec::new(),
            avisos_de_archives_manuais: Vec::new(),
            penteados: Vec::new(),
            opcoes_cabelo: BTreeMap::new(),
            slots_ausentes: BTreeSet::new(),
            avisos_de_variantes: BTreeSet::new(),
        };
        let erro = "Missing native global function 'BwmsProvaInicializacaoFalhou'";
        gravar_falha_na_validacao_dos_scripts(&mut e, &jogo, &[erro.into()]).unwrap();
        let caminho = pasta(&jogo).join(RELATORIO);
        let texto = std::fs::read_to_string(&caminho).unwrap();
        assert!(texto.contains(VALIDACAO_DOS_SCRIPTS) && texto.contains(erro));
        assert!(texto.contains(&format!("{arquivo}: aviso / warning")));
        assert!(texto.contains("bwms_plugin_main returned code 17"));
        assert!(!texto.contains(&jogo.display().to_string()));
        assert!(!texto.contains("Startup interrupted"));
        assert!(!jogo.join("r6").exists());

        gravar_falha_na_validacao_dos_scripts(&mut e, &jogo, &[]).unwrap();
        let texto = std::fs::read_to_string(caminho).unwrap();
        assert_eq!(texto.matches(VALIDACAO_DOS_SCRIPTS).count(), 1);
        assert!(texto.contains("The game rejected the script bundle.") && !texto.contains(erro));
        std::fs::remove_dir_all(jogo).unwrap();
    }

    #[test]
    fn relatorio_registra_o_plugin_que_a_aba_mostra_com_aviso() {
        let jogo = pasta_de_teste("relatorio-nativos");
        let raiz = pasta(&jogo);
        std::fs::create_dir(&raiz).unwrap();
        let arquivo = "red4ext/plugins/ModMenu/ModMenu.dylib";
        let e = Estado {
            plugins: vec![super::super::plugins::EstadoDePlugin {
                caminho: jogo.join(arquivo),
                luz: ModStatus::Warning,
                motivos: vec![MotivoLocalizado::com_contexto(arquivo, ["Usa a API do RED4ext.", "Uses the RED4ext API.", "使用 RED4ext 接口。"])],
            }],
            relatorio: Some(relatorio_de(&raiz, Vec::new())),
            secoes: Vec::new(),
            requisitos: Vec::new(),
            modio: ModsDoModIo::vazio(),
            conflitos: None,
            archives_manuais: Vec::new(),
            avisos_de_archives_manuais: Vec::new(),
            penteados: Vec::new(),
            opcoes_cabelo: BTreeMap::new(),
            slots_ausentes: BTreeSet::new(),
            avisos_de_variantes: BTreeSet::new(),
        };
        publicar(&e);
        let texto = std::fs::read_to_string(raiz.join(RELATORIO)).unwrap();
        super::super::lista_dos_mods::com_a_lista(|lista| {
            assert_eq!(lista.indices_mais_novos(true), [0]);
            assert!(lista.motivos[0].contains("Usa a API do RED4ext."));
        });
        super::super::lista_dos_mods::publicar(super::super::lista_dos_mods::ListaDosMods::vazia());
        std::fs::remove_dir_all(&jogo).unwrap();
        assert!(texto.contains("[Plugins nativos / Native plugins]"));
        assert!(texto.contains(&format!("{arquivo}: aviso / warning\n")));
        assert!(texto.contains("Usa a API do RED4ext. / Uses the RED4ext API."));
        assert!(!texto.contains(&*jogo.to_string_lossy()));
    }

    #[test]
    fn patch_app_indisponivel_aponta_os_tres_arquivos_no_mod_correto() {
        let raiz = Path::new("/jogo/Mods");
        let r = relatorio_de(raiz, vec![ModDaPasta { nome: "Joias".into(), ..ModDaPasta::default() }]);
        let mut estado = estados_de(Some(&r), &EstadosDosMods::default(), &[]);
        marcar_aviso_de_patch_app(&r, &mut estado, "Mods/Outro/joias.archive", "joia_fpp.app", "joia_tpp.app", MotivoDeAvisoPatchApp::RecursoIndisponivel);
        assert_eq!(estado.cor(&raiz.join("Joias")), Some(CorDoMod::Verde));
        marcar_aviso_de_patch_app(&r, &mut estado, "Mods/Joias/joias.archive", "joia_fpp.app", "joia_tpp.app", MotivoDeAvisoPatchApp::RecursoIndisponivel);
        assert_eq!(estado.cor(&raiz.join("Joias")), Some(CorDoMod::Amarelo));
        for parte in ["Mods/Joias/joias.archive.xl", "joia_fpp.app", "joia_tpp.app"] {
            assert!(estado.motivos[0].contains(parte), "{parte}");
        }
        marcar_aviso_de_patch_app(&r, &mut estado, "Mods/Joias/joias.archive", "joia_fpp.app", "joia_tpp.app", MotivoDeAvisoPatchApp::ComponentesIndisponiveis);
        assert!(estado.motivos[0].contains("componentes do patch joia_fpp.app estavam indisponíveis ao montar o alvo joia_tpp.app"));
        marcar_aviso_de_patch_app(&r, &mut estado, "Mods/Joias/joias.archive", "joia_fpp.app", "joia_tpp.app", MotivoDeAvisoPatchApp::DefinicoesIlegiveis);
        marcar_aviso_de_patch_app(&r, &mut estado, "Mods/Joias/joias.archive", "joia_fpp.app", "joia_tpp.app", MotivoDeAvisoPatchApp::DefinicaoNaoAnexada(0x4a));
        assert!(estado.motivos[0].contains("ler as definições de aparência"));
        assert!(estado.motivos[0].contains("anexar a aparência 0x000000000000004a"));
    }

    #[test]
    fn pacote_de_componentes_indisponivel_identifica_a_aparencia_do_mod() {
        let raiz = Path::new("/jogo/Mods");
        let r = relatorio_de(raiz, vec![ModDaPasta { nome: "Joias".into(), ..ModDaPasta::default() }]);
        let mut estado = estados_de(Some(&r), &EstadosDosMods::default(), &[]);
        marcar_aviso_de_patch_app(
            &r, &mut estado, "Mods/Joias/joias.archive", "joia_fpp.app", "joia_tpp.app",
            MotivoDeAvisoPatchApp::DefinicaoSemPacote(0x4a),
        );
        assert_eq!(estado.cor(&raiz.join("Joias")), Some(CorDoMod::Amarelo));
        for parte in ["Mods/Joias/joias.archive.xl", "joia_fpp.app", "joia_tpp.app", "0x000000000000004a", "componentes"] {
            assert!(estado.motivos[0].contains(parte), "{parte}");
        }
        marcar_aviso_de_patch_app(
            &r, &mut estado, "Mods/Joias/joias.archive", "joia_fpp.app", "joia_tpp.app",
            MotivoDeAvisoPatchApp::ComponentesNaoMesclados(0x4a),
        );
        assert_eq!(estado.cor(&raiz.join("Joias")), Some(CorDoMod::Amarelo));
        assert!(estado.motivos[0].contains("falha ao mesclar os componentes de joia_fpp.app na aparência 0x000000000000004a de joia_tpp.app"));
    }

    #[test]
    fn parte_de_aparencia_ausente_fica_amarela_com_motivo_nos_tres_idiomas() {
        let raiz = Path::new("/jogo/Mods");
        let r = relatorio_de(raiz, vec![ModDaPasta { nome: "Joias".into(), ..ModDaPasta::default() }]);
        let mut estado = estados_de(Some(&r), &EstadosDosMods::default(), &[]);
        marcar_aviso_de_patch_app(
            &r, &mut estado, "Mods/Joias/joias.archive", "joia_fpp.app", "joia_tpp.app",
            MotivoDeAvisoPatchApp::ParteIndisponivel(0x90677),
        );
        assert_eq!(estado.cor(&raiz.join("Joias")), Some(CorDoMod::Amarelo));
        let motivo = &estado.motivos[0];
        assert!(motivo.contains("o jogo não encontrou a parte de aparência"));
        for traducao in &estado.traducoes[motivo] {
            for elemento in ["joias.archive.xl", "joia_fpp.app", "joia_tpp.app", "0x0000000000090677"] {
                assert!(traducao.contains(elemento), "{traducao}");
            }
        }
        assert!(estado.traducoes[motivo][2].contains("游戏找不到外观部件"));
        let relatorio = texto_do_relatorio(&r, &Sabido { luzes: &estado, ..nada() }, &[]);
        assert!(relatorio.contains(motivo));

        let caminho = r"bwms\teste\joia_fpp_ausente.ent";
        let hash = crate::arquivos_do_jogo::caminho_registrar(caminho);
        let aviso = motivo_de_patch_app("Mods/Joias/joias.archive", "joia_fpp.app", "joia_tpp.app", MotivoDeAvisoPatchApp::ParteIndisponivel(hash));
        assert!(aviso.original.contains(caminho));
    }

    #[test]
    fn xml_de_atalhos_da_cor_e_motivo_ao_mod_correto() {
        let jogo = pasta_de_teste("input-por-mod");
        let raiz = pasta(&jogo);
        escrever_em(&jogo, &[
            ("r6/config/inputContexts.xml", b"<bindings></bindings>"),
            ("r6/config/inputUserMappings.xml", b"<bindings></bindings>"),
        ]);
        escrever_em(&raiz, &[
            ("Bom/r6/input/bom.xml", br#"<bindings><mapping name="Bom"/></bindings>"#),
            ("Misto/r6/input/misto.xml", br#"<bindings><mapping name="Misto"/><custom/></bindings>"#),
            ("Quebrado/r6/input/quebrado.xml", b"<bindings><mapping></bindings>"),
            ("SemAtalhos/r6/input/vazio.xml", b"<bindings><custom/></bindings>"),
            ("ComScript/r6/input/quebrado.xml", b"<bindings><mapping></bindings>"),
            ("ComScript/r6/scripts/main.reds", b"func Run() {}"),
            ("Config/engine/config/custom.xml", b"<bindings><custom/></bindings>"),
        ]);
        let leitura = apply::ler_pasta_mods(&jogo);
        let mut r = relatorio_de(&raiz, varrer(&leitura));
        let sync = input::sincronizar(&jogo, &leitura).unwrap();
        assert_eq!(sync.usados, 2);
        r.atalhos = Some(Ok(sync.problemas));
        let luzes = estados_de(Some(&r), &EstadosDosMods::default(), &[]);
        for (nome, cor) in [
            ("Bom", CorDoMod::Verde), ("Misto", CorDoMod::Amarelo),
            ("Quebrado", CorDoMod::Vermelho), ("SemAtalhos", CorDoMod::Vermelho),
            ("ComScript", CorDoMod::Amarelo), ("Config", CorDoMod::Verde),
        ] {
            assert_eq!(luzes.cor(&raiz.join(nome)), Some(cor), "{nome}");
        }

        let lista = super::super::lista_dos_mods::montar(Some(&raiz), &luzes, &SEM_MODIO, &[], &[]);
        let i = lista.nomes.iter().position(|n| n == "Misto").unwrap();
        let en = lista.motivo_no_idioma(&lista.motivos[i], crate::localizacao::IdiomaDaInterface::Ingles);
        assert!(en.contains("Misto/r6/input/misto.xml") && en.contains("input tags skipped (custom)"), "{en}");
        let zh = lista.motivo_no_idioma(&lista.motivos[i], crate::localizacao::IdiomaDaInterface::ChinesSimplificado);
        assert!(zh.contains("已跳过快捷键标签"), "{zh}");

        let sabido = Sabido { luzes: &luzes, ..nada() };
        let texto = texto_do_relatorio(&r, &sabido, &[]);
        assert_eq!(texto.matches("atalhos / input: 1 XML preparado(s) / prepared").count(), 2, "{texto}");
        assert_eq!(texto.matches("Misto/r6/input/misto.xml").count(), 1, "{texto}");
        assert!(!texto.contains(&*jogo.to_string_lossy()), "{texto}");
        let _ = std::fs::remove_dir_all(jogo);
    }

    #[test]
    fn requisitos_rebaixam_apenas_o_mod_confirmado_e_preservam_aviso_sem_origem() {
        let jogo = Path::new("/jogo");
        let mods = pasta(jogo);
        let equipment = mods.join("Equipment-EX");
        let outro = mods.join("Outro");
        let mut luzes = EstadosDosMods::default();
        luzes.marcar(&equipment, CorDoMod::Verde, "");
        luzes.marcar(&outro, CorDoMod::Verde, "");
        let mut modio = ModsDoModIo::vazio();
        let conhecido = MotivoLocalizado::bilingue(["Codeware recusado".into(), "Codeware refused".into(), "Codeware 版本不受支持".into()]);
        let desconhecido = MotivoLocalizado::bilingue(["ArchiveXL recusado".into(), "ArchiveXL refused".into(), "ArchiveXL 版本不受支持".into()]);
        let requisitos = [
            (Some(equipment.join("r6/scripts/CompatibilityManager.reds")), conhecido),
            (None, desconhecido.clone()),
            (None, desconhecido),
        ];
        let sem_mod = aplicar_requisitos(Some(jogo), &requisitos, &mut luzes, &mut modio);
        assert_eq!(luzes.cor(&equipment), Some(CorDoMod::Amarelo));
        assert_eq!(luzes.cor(&outro), Some(CorDoMod::Verde));
        assert_eq!(sem_mod.len(), 1);

        let mut lista = super::super::lista_dos_mods::montar(Some(&mods), &luzes, &modio, &[], &[]);
        lista.acrescentar_avisos_de_dependencia(sem_mod);
        assert_eq!(lista.grupos[0].indices_da_visao(true), [0]);
        assert_eq!(lista.motivo_no_idioma(&lista.motivos[0], crate::localizacao::IdiomaDaInterface::Ingles), "Codeware refused");
        assert_eq!(lista.motivo_no_idioma(&lista.avisos_de_dependencia[0], crate::localizacao::IdiomaDaInterface::ChinesSimplificado), "ArchiveXL 版本不受支持");
    }

    #[test]
    fn avisos_de_roupa_aparecem_na_aba_e_no_relatorio_do_mod() {
        let raiz = PathBuf::from("/jogo/Mods");
        let arquivo = raiz.join("Colares/r6/tweaks/colares.yaml");
        let mods = vec![ModDaPasta { nome: "Colares".into(), tweaks: vec![arquivo.clone()], ..ModDaPasta::default() }];
        let mut e = Estado {
            plugins: Vec::new(),
            relatorio: Some(relatorio_de(&raiz, mods)),
            secoes: Vec::new(),
            requisitos: Vec::new(),
            modio: ModsDoModIo::vazio(),
            conflitos: None,
            archives_manuais: Vec::new(),
            avisos_de_archives_manuais: Vec::new(),
            penteados: Vec::new(),
            opcoes_cabelo: BTreeMap::new(),
            slots_ausentes: BTreeSet::from([(arquivo.clone(), "OutfitSlots.Neckwear".into())]),
            avisos_de_variantes: BTreeSet::from([AvisoDeVariante {
                arquivo,
                flat: "Items.yv_chainlink_necklace_01_black.appearanceName".into(),
                seletor: "yv_chainlink_necklace_01_!black".into(),
                problema: ProblemaDaVariante::NomeIndisponivel(0x1),
            }]),
        };
        let luzes = luzes_de(&e);
        assert_eq!(luzes.cor(&raiz.join("Colares")), Some(CorDoMod::Amarelo));
        let sabido = Sabido { luzes: &luzes, modio: &e.modio, ..nada() };
        let relatorio = texto_do_relatorio(e.relatorio.as_ref().unwrap(), &sabido, &[]);
        assert!(relatorio.contains("Colares/r6/tweaks/colares.yaml — slot de roupa ausente: OutfitSlots.Neckwear"));
        assert!(relatorio.contains("o motor não encontrou texto para o CName 0x0000000000000001 da aparência esperada \"yv_chainlink_necklace_01_!black\""));
        e.slots_ausentes.clear();
        assert_eq!(luzes_de(&e).cor(&raiz.join("Colares")), Some(CorDoMod::Amarelo));
        e.avisos_de_variantes.clear();
        assert_eq!(luzes_de(&e).cor(&raiz.join("Colares")), Some(CorDoMod::Verde));
    }

    #[test]
    fn relatorio_diz_o_que_entrou_o_que_ficou_fora_e_os_conflitos() {
        let raiz = PathBuf::from("/jogo/Mods");
        let m = |nome: &str| ModDaPasta { nome: nome.into(), ..ModDaPasta::default() };
        let ruim = raiz.join("A/archive/pc/mod/ruim.archive");
        let xl_bom = raiz.join("A/archive/pc/mod/a.archive.xl");
        let xl_legendas = raiz.join("A/legendas.xl");
        let xl_ruim = raiz.join("A/q.xl");
        let tweak_ruim = raiz.join("A/r6/tweaks/ruim.yaml");
        let solto = raiz.join("solto.archive");
        let a = ModDaPasta {
            archives: vec![raiz.join("A/archive/pc/mod/a.archive"), ruim.clone()],
            xls: vec![xl_bom, xl_legendas.clone(), xl_ruim.clone()],
            tweaks: vec![raiz.join("A/r6/tweaks/t.yaml"), tweak_ruim.clone()],
            reds: vec![raiz.join("A/r6/scripts/a.reds"), raiz.join("A/r6/scripts/b.reds")],
            ..m("A")
        };
        let mods = vec![
            a,
            ModDaPasta { luas: 13, ..m("Lua") },
            ModDaPasta { dlls: vec![raiz.join("Dll/red4ext/plugins/p.dll")], ..m("Dll") },
            ModDaPasta { archives: vec![solto.clone()], ..m("solto.archive") },
            ModDaPasta { reds: vec![raiz.join("So Reds/r6/scripts/s.reds")], ..m("So Reds") },
            ModDaPasta { tweaks: vec![raiz.join("So Tweak/t.yaml")], ..m("So Tweak") },
            m("Vazio"),
        ];
        let mut r = relatorio_de(&raiz, mods);
        // Um `.xl` com entrada que o parse deixou de fora (o usuário corrige) e um com o que o BWMS ainda não aplica (não há o que corrigir):
        // grupo de `localization`, `context` do `resource.fix` e a seção `animations`.
        let limite = "localization.subtitles: não aplicado pelo runtime do BWMS, que só aplica onscreens, e o grupo fica sem efeito no jogo; tire o \
                      grupo subtitles do localization deste .xl para o aviso sumir (o jogo fica igual)";
        let contexto = "resource.fix.a.mesh.context: não aplicado pelo runtime do BWMS, e o contexto fica sem efeito no jogo (na referência ele só \
                        pesa em mesh dinâmico); names e paths do mesmo fix seguem valendo; tire o context deste fix para o aviso sumir (o jogo fica \
                        igual)";
        let secao = "animations ×1: o BWMS ainda não aplica esta seção (sem efeito no jogo); nada a corrigir no arquivo";
        r.tabelas = Tabelas::Gravadas {
            tabelas: TabelasDosXl {
                xl_lidos: 2,
                xl_fora: vec![xl_ruim],
                sem_efeito_no_bwms: vec![(xl_legendas.clone(), contexto.into()), (xl_legendas.clone(), limite.into())],
                secoes_sem_efeito: vec![(xl_legendas, secao.into())],
                ..TabelasDosXl::default()
            },
            avisos: vec![
                "Mods/A/q.xl: .xl não parseou (x), fora das tabelas do runtime; corrija o YAML do arquivo e abra o jogo de novo".into(),
                "Mods/A/archive/pc/mod/a.archive.xl: streaming.sectors[0] (s.streamingsector): sem expectedNodes (setor ignorado); informe \
                 expectedNodes, um inteiro maior que 0"
                    .into(),
                "BWMS/mods/misc/Outro/o.xl: .xl não parseou (z), fora das tabelas do runtime; corrija o YAML do arquivo e abra o jogo de novo".into(),
            ],
        };
        r.tweaks_recusados = vec![(tweak_ruim, "o YAML não parseou: linha 2: tab na indentação; use espaços".into())];

        // Antes da carga dos archives: nenhum entrou ainda, e o mod só de archive não diz "nada". O tweak foi lido; a aplicação é no load do
        // save.
        let texto = texto_do_relatorio(&r, &nada(), &[]);
        for linha in [
            "[A]\nentrou / loaded: 2 .xl\naguardando / pending: 2 .archive (aguardando a carga do jogo / waiting for the game to load them)\n\
             tweaks: 1 lido(s) — aplicado(s) ao carregar o save / 1 read — applied when a save loads\n\
             scripts: 2 .reds — a compilação sai na seção Scripts / build result in the Scripts section\n",
            "[solto.archive]\naguardando / pending: 1 .archive (aguardando a carga do jogo / waiting for the game to load them)\n",
            "recusado / refused: r6/tweaks/ruim.yaml — o tweak não foi lido; corrija o arquivo e abra o jogo de novo / the tweak could not be \
             read; fix the file and start the game again\n  detalhe / detail: o YAML não parseou: linha 2: tab na indentação; use espaços\n",
            "aviso / warning: archive/pc/mod/a.archive.xl — parte do .xl ficou sem efeito; corrija o arquivo e abra o jogo de novo / part of \
             the .xl has no effect; fix the file and start the game again\n  detalhe / detail: streaming.sectors[0] (s.streamingsector): sem \
             expectedNodes (setor ignorado); informe expectedNodes, um inteiro maior que 0\n",
            "recusado / refused: q.xl — o .xl não foi lido; corrija o arquivo e abra o jogo de novo / the .xl could not be read; fix the file and \
             start the game again\n  detalhe / detail: .xl não parseou (x), fora das tabelas do runtime; corrija o YAML do arquivo e abra o jogo \
             de novo\n",
            "[Lua]\nentrou / loaded: nada / nothing\nLua: 13 .lua — mod Lua: o BWMS roda pela pasta Mods; o que depende de .dll não / Lua mod: \
             BWMS runs it from the Mods folder; whatever needs a .dll does not\n",
            "[Dll]\nentrou / loaded: nada / nothing\nfora / left out: red4ext/plugins/p.dll — plugin de Windows, não carrega no Mac / Windows plugin, \
             does not load on a Mac\n",
            "[So Reds]\nscripts: 1 .reds",
            "[So Tweak]\ntweaks: 1 lido(s)",
            "[Vazio]\nentrou / loaded: nada / nothing",
        ] {
            assert!(texto.contains(linha), "falta {linha:?} em:\n{texto}");
        }
        let linha_do_limite = format!(
            "aviso / warning: legendas.xl — o BWMS ainda não aplica parte deste .xl; o resto entrou / BWMS does not apply part of this .xl yet; \
             the rest loaded\n  detalhe / detail: {contexto}\n  detalhe / detail: {limite}\n  detalhe / detail: {secao}\n"
        );
        assert!(texto.contains(&linha_do_limite), "falta {linha_do_limite:?} em:\n{texto}");
        assert!(
            texto.lines().filter(|l| l.contains("legendas.xl")).all(|l| !l.contains("corrija") && !l.contains("fix the file")),
            "limite do BWMS não manda corrigir o arquivo:\n{texto}"
        );
        assert!(!texto.contains("Outro/o.xl"), "aviso de .xl de fora da Mods não entra no relatório da Mods:\n{texto}");
        assert!(!texto.contains("Conflitos"), "antes da carga dos archives não há seção de conflitos:\n{texto}");

        // Depois da carga: os aceitos entram, e o archive solto recusado sai com o nome dele.
        r.recusados = Some(vec![(ruim, Recusa::Invalido), (solto, Recusa::NomeRepetido)]);
        let texto = texto_do_relatorio(&r, &nada(), &[]);
        for linha in [
            "[A]\nentrou / loaded: 1 .archive, 2 .xl\ntweaks: 1 lido(s)",
            "recusado / refused: archive/pc/mod/ruim.archive — não é um .archive válido; baixe o mod de novo / not a valid .archive; download the mod again",
            "[solto.archive]\nentrou / loaded: nada / nothing\nrecusado / refused: solto.archive — já há um archive carregado com este nome; renomeie o arquivo",
        ] {
            assert!(texto.contains(linha), "falta {linha:?} em:\n{texto}");
        }
        assert!(!texto.contains("aguardando"), "{texto}");

        // A ação do conflito segue o tipo do mod: pasta, arquivo solto, ou um de cada.
        let m = Caminho::Mods;
        let cs = vec![
            Conflito { vence: "A".into(), perde: "Lua".into(), recursos: 2, vence_no: m, perde_no: m },
            Conflito { vence: "A".into(), perde: "solto.archive".into(), recursos: 1, vence_no: m, perde_no: m },
        ];
        r.tabelas = Tabelas::Falhou("disco cheio".into());
        let texto = texto_do_relatorio(&r, &Sabido { conflitos: Some(&cs), ..nada() }, &[("Scripts".into(), vec!["A: 2 .reds compilados / 2 .reds built".into()])]);
        assert!(
            texto.contains(
                "[Conflitos / Conflicts]\nA x Lua: 2 recurso(s) em comum, vence A; para inverter, renomeie a pasta / 2 shared resource(s), A wins; \
                 to swap, rename the folder\nA x solto.archive: 1 recurso(s) em comum, vence A; para inverter, renomeie a pasta ou o arquivo / 1 \
                 shared resource(s), A wins; to swap, rename the folder or the file\n"
            ),
            "{texto}"
        );
        assert!(
            texto.contains(
                "[Tabelas / Tables]\nos .xl da Mods ficaram fora das tabelas do jogo; corrija o erro abaixo e abra o jogo de novo / the Mods .xl \
                 files were left out of the game tables; fix the error below and start the game again\n  detalhe / detail: disco cheio\n"
            ),
            "{texto}"
        );
        assert!(texto.contains("[A]\nentrou / loaded: 1 .archive\n"), "sem tabelas, nenhum .xl entrou:\n{texto}");
        assert!(!texto.contains("q.xl") && !texto.contains("legendas.xl"), "sem tabelas não há .xl recusado nem com aviso:\n{texto}");
        assert!(texto.ends_with("\n[Scripts]\nA: 2 .reds compilados / 2 .reds built\n"), "{texto}");

        assert!(texto_do_relatorio(&r, &Sabido { conflitos: Some(&[]), ..nada() }, &[]).contains("[Conflitos / Conflicts]\nnenhum / none\n"));
        assert!(texto_do_relatorio(&relatorio_de(&raiz, Vec::new()), &nada(), &[]).contains("Nenhum mod na pasta"));
    }

    /// Único teste que mexe no `ESTADO` do processo: a seção anexada antes da 1ª gravação espera e entra nela, a anexada depois regrava o
    /// arquivo, e o hot reload lê os tweaks da varredura sem varrer.
    #[test]
    fn estado_do_boot_guarda_secao_antecipada_e_tweaks_da_varredura() {
        let _trava = crate::vr::painel::UM_POR_VEZ.lock().unwrap_or_else(|e| e.into_inner());
        let raiz = pasta_de_teste("estado");
        anexar_ao_relatorio("Scripts", &["antes / before".to_string()]);
        assert!(!raiz.join(RELATORIO).exists(), "sem o relatório do boot, nada é gravado");
        assert!(tweaks_do_boot().is_empty());
        let t = raiz.join("A/r6/tweaks/t.yaml");
        {
            let mut e = estado();
            let mods = vec![ModDaPasta { nome: "A".into(), tweaks: vec![t.clone()], ..ModDaPasta::default() }];
            e.relatorio = Some(relatorio_de(&raiz, mods));
            publicar(&e);
        }
        assert!(std::fs::read_to_string(raiz.join(RELATORIO)).unwrap().ends_with("\n[Scripts]\nantes / before\n"));
        anexar_ao_relatorio("Scripts", &["depois / after".to_string()]);
        assert!(std::fs::read_to_string(raiz.join(RELATORIO)).unwrap().ends_with("\n[Scripts]\ndepois / after\n"));
        assert_eq!(tweaks_do_boot(), [t]);
        *estado() = Estado {
            plugins: Vec::new(),
            relatorio: None, secoes: Vec::new(), requisitos: Vec::new(), modio: ModsDoModIo::vazio(), conflitos: None, slots_ausentes: BTreeSet::new(),
            avisos_de_variantes: BTreeSet::new(),
            archives_manuais: Vec::new(),
            avisos_de_archives_manuais: Vec::new(),
            penteados: Vec::new(),
            opcoes_cabelo: BTreeMap::new(),
        };
        super::super::lista_dos_mods::publicar(super::super::lista_dos_mods::ListaDosMods::vazia());
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// A seção da pasta nativa: contagem por via, aviso do save, o que saiu, e o que ficou fora do jogo com o motivo e a ação (antes da carga,
    /// o que a sincronização não pôs; depois, também o clone que o jogo não montou); o que ficou fora não conta como entrou nem disputa
    /// conflito; sem nada na pasta e nada fora, a seção não aparece.
    #[test]
    fn relatorio_da_pasta_nativa() {
        use super::super::pasta_nativa::{fora_do_jogo, MotivoDeFora, Sincronia, Via};
        let raiz = PathBuf::from("/jogo/Mods");
        let (a, b) = (raiz.join("A/a.archive"), raiz.join("A/b.archive"));
        let mut r = relatorio_de(&raiz, vec![ModDaPasta { nome: "A".into(), archives: vec![a.clone(), b.clone()], ..ModDaPasta::default() }]);
        let destino = PathBuf::from("/jogo/archive/Mac/mod/BWMS-Mods/0001/a.archive");
        let s = Sincronia {
            nativos: vec![(a.clone(), destino, Via::Clone)],
            fora: vec![(b.clone(), MotivoDeFora::NaoCopiou("sem espaço".into()))],
            removidos: 2,
            ..Sincronia::default()
        };
        // O caso forçado: o depot não mostra o clone de `a`.
        let fora = fora_do_jogo(&[a.clone(), b.clone()], &s, |_| false);
        r.nativa = Some(s);
        let texto = texto_do_relatorio(&r, &nada(), &[]);
        for linha in [
            "\n[Pasta do jogo / Game folder]\n1 .archive em archive/Mac/mod/BWMS-Mods, a pasta que o próprio jogo carrega (1 clone(s) APFS, sem espaço extra em \
             disco; 0 cópia(s); 0 já em dia)",
            "Saves: com archive nessa pasta o jogo marca o save como modded (ícone de mod na lista de saves do Mac)",
            "2 arquivo(s) saiu(saíram) de BWMS-Mods porque não corresponde(m) a um .archive atual da Mods",
            "não entrou / not loaded: A/b.archive — não deu para pôr o arquivo em archive/Mac/mod (sem espaço); confira o espaço livre e a permissão \
             da pasta do jogo e abra o jogo de novo / the file could not be placed in archive/Mac/mod (sem espaço)",
        ] {
            assert!(texto.contains(linha), "falta {linha:?} em:\n{texto}");
        }
        assert!(!texto.contains("A/a.archive —"), "antes da carga o clone posto não está fora:\n{texto}");
        // Depois da carga vale o que o depot mostrou: o clone que o jogo não montou também fica fora.
        r.recusados = Some(Vec::new());
        r.fora_do_jogo = fora;
        let texto = texto_do_relatorio(&r, &nada(), &[]);
        for linha in [
            "não entrou / not loaded: A/a.archive — o jogo não montou o arquivo da pasta archive/Mac/mod; baixe o mod de novo e abra o jogo de novo \
             / the game did not mount the file from archive/Mac/mod; download the mod again and start the game again\n",
            "não entrou / not loaded: A/b.archive — não deu para pôr o arquivo",
            "[A]\nentrou / loaded: nada / nothing\n",
        ] {
            assert!(texto.contains(linha), "falta {linha:?} em:\n{texto}");
        }
        assert!(!texto.contains("through BWMS"), "{texto}");
        assert_eq!(r.aceitos(), [(Caminho::Mods, "A".to_string(), Vec::<PathBuf>::new())]);
        let estados = estados_de(Some(&r), &EstadosDosMods::default(), &[]);
        let lista = super::super::lista_dos_mods::montar(Some(&raiz), &estados, &SEM_MODIO, &[], &[]);
        assert_eq!(lista.luzes, [ModStatus::Error]);
        assert!(lista.motivos[0].contains("A/a.archive") && lista.motivos[0].contains("A/b.archive"));
        r.nativa = Some(Sincronia::default());
        r.fora_do_jogo.clear();
        assert!(!texto_do_relatorio(&r, &nada(), &[]).contains("[Pasta do jogo"));
    }

    #[test]
    fn relatorio_distingue_copia_identica_de_archive_recusado() {
        use crate::localizacao::IdiomaDaInterface::{ChinesSimplificado, Ingles, Portugues};
        use super::super::pasta_nativa::{ColisaoDeNome, Sincronia};

        let raiz = Path::new("/jogo/Mods");
        let nomes = ["Primeiro", "Segundo", "Terceiro"];
        let arquivos = nomes.map(|n| raiz.join(n).join("mesmo.archive"));
        let [a, b, c] = &arquivos;
        let mods = nomes.into_iter().zip(&arquivos).map(|(nome, arquivo)| ModDaPasta {
            nome: nome.into(),
            archives: vec![arquivo.clone()],
            ..ModDaPasta::default()
        }).collect();
        let mut r = relatorio_de(raiz, mods);
        r.recusados = Some(vec![(c.clone(), Recusa::NomeRepetido)]);
        r.nativa = Some(Sincronia {
            colisoes_de_nome: vec![
                ColisaoDeNome { arquivo: b.clone(), primeiro: a.clone(), identico: true },
                ColisaoDeNome { arquivo: c.clone(), primeiro: a.clone(), identico: false },
            ],
            ..Sincronia::default()
        });
        let estados = estados_de(Some(&r), &EstadosDosMods::default(), &[]);
        let lista = super::super::lista_dos_mods::montar(Some(raiz), &estados, &SEM_MODIO, &[], &[]);
        assert_eq!(lista.luzes, [ModStatus::Ok, ModStatus::Warning, ModStatus::Error]);
        for (idioma, compartilhado, recusado) in [
            (Portugues, "cópia idêntica", "tem prioridade na ordem de carga"),
            (Ingles, "identical copy", "comes first in the load order"),
            (ChinesSimplificado, "文件内容相同", "在加载顺序中优先"),
        ] {
            for (i, trecho) in [(1, compartilhado), (2, recusado)] {
                let motivo = lista.motivo_no_idioma(&lista.motivos[i], idioma);
                assert!(motivo.contains(trecho) && motivo.contains("Primeiro/mesmo.archive"), "{motivo}");
            }
        }
        let aceitos = r.aceitos();
        assert_eq!(aceitos[0].2, [a.clone()]);
        assert!(aceitos[1].2.is_empty() && aceitos[2].2.is_empty());
        let relatorio = texto_do_relatorio(&r, &nada(), &[]);
        assert!(relatorio.contains("[Segundo]\nreaproveitado / reused: Segundo/mesmo.archive"));
        assert!(relatorio.contains("recusado / refused: Terceiro/mesmo.archive"));
        assert!(!relatorio.contains("renomeie"));
    }

    #[test]
    fn secao_anexada_troca_a_de_mesmo_titulo() {
        let mut secoes = Vec::new();
        anexar(&mut secoes, "Scripts", &["1".to_string()]);
        anexar(&mut secoes, "Outra", &["x".to_string()]);
        anexar(&mut secoes, "Scripts", &["2".to_string(), "3".to_string()]);
        assert_eq!(secoes, [("Scripts".to_string(), vec!["2".to_string(), "3".to_string()]), ("Outra".to_string(), vec!["x".to_string()])]);
        // A carga que não acha mais o problema manda a seção sem linhas, e ela sai.
        anexar(&mut secoes, "Outra", &[]);
        assert_eq!(secoes.len(), 1);
    }

    /// Cada mod da `Mods/` tem uma cor: o que o relatório põe como recusado, fora ou aviso deixa amarelo; scripts fora da compilação, ou só
    /// `.dll`/`.lua`, deixam vermelho; a marca nunca melhora a cor, e o mod do manifesto entra pelo estado dos scripts.
    #[test]
    fn estado_por_mod_junta_o_relatorio_os_scripts_e_os_patches() {
        let raiz = PathBuf::from("/jogo/Mods");
        let arq = |s: &str| raiz.join(s);
        let mods = vec![
            ModDaPasta { nome: "Archive".into(), archives: vec![arq("Archive/a.archive"), arq("Archive/b.archive")], ..ModDaPasta::default() },
            ModDaPasta { nome: "Bom".into(), archives: vec![arq("Bom/b.archive")], reds: vec![arq("Bom/b.reds")], ..ModDaPasta::default() },
            ModDaPasta { nome: "Lua".into(), luas: 2, ..ModDaPasta::default() },
            ModDaPasta {
                nome: "Misto".into(),
                archives: vec![arq("Misto/m.archive")],
                dlls: vec![arq("Misto/red4ext/plugins/mod_settings/mod_settings.dll")],
                ..ModDaPasta::default()
            },
            ModDaPasta { nome: "Quebrado".into(), reds: vec![arq("Quebrado/q.reds")], tweaks: vec![arq("Quebrado/t.yaml")], ..ModDaPasta::default() },
            ModDaPasta { nome: "Xl".into(), xls: vec![arq("Xl/x.xl")], ..ModDaPasta::default() },
        ];
        let mut r = relatorio_de(&raiz, mods);
        r.recusados = Some(vec![(arq("Archive/b.archive"), Recusa::Invalido)]);
        r.tweaks_recusados = vec![(arq("Quebrado/t.yaml"), "YAML inválido\n  linha 2: use espaços".into())];
        let mut scripts = EstadosDosMods::default();
        scripts.marcar(&arq("Quebrado"), CorDoMod::Vermelho, "não compilou / did not compile: q.reds:1: x");
        scripts.marcar(Path::new("/plugin/p.reds"), CorDoMod::Amarelo, "aviso / warning: p.reds:1: y");
        let patches = vec![("Mods/Xl/x".to_string(), "mod\\x.ent".to_string()), ("BWMS/outro/y".to_string(), "z.ent".to_string())];
        let e = estados_de(Some(&r), &scripts, &patches);
        let cor = |p: &Path| e.cor(p);
        assert_eq!(cor(&arq("Archive")), Some(CorDoMod::Amarelo));
        assert_eq!(cor(&arq("Bom")), Some(CorDoMod::Verde));
        assert_eq!(cor(&arq("Lua")), Some(CorDoMod::Verde), "só .lua: o BWMS roda");
        assert_eq!(cor(&arq("Misto")), Some(CorDoMod::Amarelo));
        assert!(e.motivos[e.raizes.iter().position(|p| *p == arq("Misto")).unwrap()]
            .contains("red4ext/plugins/mod_settings/mod_settings.dll"));
        assert_eq!(cor(&arq("Quebrado")), Some(CorDoMod::Vermelho), "o tweak recusado (amarelo) não melhora o vermelho dos scripts");
        assert_eq!(cor(&arq("Xl")), Some(CorDoMod::Amarelo), "patch que o depot não tem");
        assert_eq!(cor(Path::new("/plugin/p.reds")), Some(CorDoMod::Amarelo));
        assert_eq!(e.raizes.len(), 7, "o patch de fora da Mods não cria mod");
        let i = e.raizes.iter().position(|p| *p == arq("Quebrado")).unwrap();
        assert_eq!(e.motivos[i].lines().count(), 2);
        assert!(e.motivos[i].contains("t.yaml") && e.motivos[i].contains("q.reds:1"));
        assert!(e.motivos[i].contains("YAML inválido linha 2: use espaços"));
        assert!(e.motivos[e.raizes.iter().position(|p| *p == arq("Bom")).unwrap()].is_empty());
        for m in e.motivos.iter().flat_map(|m| m.lines()) {
            assert!(m.contains(" / "), "motivo sem as duas línguas: {m}");
        }
        // Sem o relatório (sem a pasta `Mods/`), só os scripts.
        let so_scripts = estados_de(None, &scripts, &patches);
        assert_eq!(so_scripts.raizes, scripts.raizes);
        assert_eq!(so_scripts.cores, scripts.cores);
        assert_eq!(so_scripts.motivos, scripts.motivos);
        assert_eq!(so_scripts.traducoes["não compilou / did not compile: q.reds:1: x"][2], "编译失败: q.reds:1: x");
    }

    /// `RDAR` v12 com o índice em `indice` (tamanho `tam_indice`) e `recursos` em `indice + 16`, num arquivo de `total` bytes.
    fn rdar(magic: &[u8; 4], indice: u64, tam_indice: u32, recursos: u32, total: usize) -> Vec<u8> {
        let mut b = vec![0u8; total];
        b[..4].copy_from_slice(magic);
        b[4..8].copy_from_slice(&12u32.to_le_bytes());
        b[8..16].copy_from_slice(&indice.to_le_bytes());
        b[16..20].copy_from_slice(&tam_indice.to_le_bytes());
        if (indice as usize + 20) <= total {
            b[indice as usize + 16..indice as usize + 20].copy_from_slice(&recursos.to_le_bytes());
        }
        b
    }

    #[test]
    fn archive_valido_confere_o_cabecalho_antes_do_motor() {
        let dir = pasta_de_teste("archive-valido");
        let caso = |nome: &str, bytes: Vec<u8>| {
            let p = dir.join(nome);
            std::fs::write(&p, bytes).unwrap();
            crate::arquivos_do_jogo::archive_valido(p.to_str().unwrap())
        };
        assert_eq!(caso("bom.archive", rdar(b"RDAR", 4096, 28, 3, 8192)), Some(3));
        assert_eq!(caso("magia.archive", rdar(b"XXXX", 4096, 28, 3, 8192)), None);
        assert_eq!(caso("desalinhado.archive", rdar(b"RDAR", 4000, 28, 3, 8192)), None);
        assert_eq!(caso("alem-do-fim.archive", rdar(b"RDAR", 8192, 28, 3, 8192)), None);
        assert_eq!(caso("indice-curto.archive", rdar(b"RDAR", 4096, 8, 3, 8192)), None);
        // Posição alinhada em que posição + tamanho estoura u64: recusado sem somar com estouro.
        assert_eq!(caso("estouro.archive", rdar(b"RDAR", 0xFFFF_FFFF_FFFF_F000, 0x1000, 3, 8192)), None);
        assert_eq!(caso("vazio.archive", Vec::new()), None);
        assert_eq!(crate::arquivos_do_jogo::archive_valido(dir.join("nao-existe.archive").to_str().unwrap()), None);
        // O índice declara 3 recursos e tem só o cabeçalho: válido para o motor, mas sem tabela de hashes.
        assert_eq!(crate::arquivos_do_jogo::hashes_do_archive(&dir.join("bom.archive")), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn boot_entrega_tags_de_roupa_e_remove_a_config_quando_o_mod_sai() {
        let jogo = pasta_de_teste("tags-de-roupa-no-jogo");
        std::fs::create_dir_all(jogo.join("archive/Mac/content")).unwrap();
        let mascara = b"overrides:\n  tags:\n    Teste:\n      manga: [ 3 ]\n";
        escrever_em(&jogo.join("Mods"), &[
            ("A/a.xl", mascara),
            ("B/b.xl", b"overrides:\n  tags:\n    Teste:\n      manga: [ 5 ]\n"),
            ("C/c.xl", mascara),
        ]);
        let modio = ModsDoModIo::vazio();
        let (r, s) = preparar_com_a_pasta_nativa(&jogo, apply::ler_pasta_mods(&jogo));
        let mut r = r.unwrap();
        let config = jogo.join(CONFIG_TAGS_DE_ROUPA);
        assert_eq!(s.jsons, [config.clone()]);
        r.nativa = Some(s);
        let texto = texto_do_relatorio(&r, &nada(), &[]);
        assert!(texto.contains("overrides.tags → JSON gravado para o jogo / JSON written for the game"));
        assert!(!texto.contains("overrides.tags ×"));
        assert!(texto.contains("overrides.tags.Teste.manga — prioridade de A/a.xl"));
        let estados = estados_de(Some(&r), &EstadosDosMods::default(), &[]);
        assert_eq!(estados.cor(&r.raiz.join("A")), Some(CorDoMod::Verde));
        assert_eq!(estados.cor(&r.raiz.join("B")), Some(CorDoMod::Amarelo));
        assert_eq!(estados.cor(&r.raiz.join("C")), Some(CorDoMod::Verde));
        let config_manual = "archive/Mac/mod/Manual/camisa.json";
        escrever_em(&jogo, &[(config_manual, br#"{"overrides":{"tags":{"Teste":{"outra_manga":[4]}}}}"#)]);
        let (r_externo, s) = preparar_com_a_pasta_nativa(&jogo, apply::ler_pasta_mods(&jogo));
        let mut r_externo = r_externo.unwrap();
        r_externo.nativa = Some(s);
        let texto = texto_do_relatorio(&r_externo, &nada(), &[]);
        assert!(texto.contains(&format!("overrides.tags.Teste também está definida em {config_manual}")));
        let estados = estados_de(Some(&r_externo), &EstadosDosMods::default(), &[]);
        let lista = super::super::lista_dos_mods::montar(Some(&r_externo.raiz), &estados, &modio, &[], &[]);
        assert_eq!(estados.cor(&r_externo.raiz.join("A")), Some(CorDoMod::Amarelo));
        assert!(lista.motivos.iter().any(|m| m.contains(config_manual)));
        for xl in ["A/a.xl", "B/b.xl", "C/c.xl"] {
            std::fs::remove_file(jogo.join("Mods").join(xl)).unwrap();
        }
        let (_, s) = preparar_com_a_pasta_nativa(&jogo, apply::ler_pasta_mods(&jogo));
        assert!(s.jsons.is_empty());
        assert!(!config.exists());
        let _ = std::fs::remove_dir_all(&jogo);
    }

    #[test]
    fn xl_de_nome_longo_nao_impede_gravacao_das_tags_de_outro_mod() {
        let jogo = pasta_de_teste("tags-e-factory-de-nome-longo");
        std::fs::create_dir_all(jogo.join("archive/Mac/content")).unwrap();
        let nome_longo = format!("F/{}.xl", "f".repeat(239));
        escrever_em(&jogo.join("Mods"), &[
            ("A/a.xl", b"overrides:\n  tags:\n    Teste:\n      manga: [ 3 ]\n"),
            (&nome_longo, b"factories: [ mod/factory.csv ]\n"),
        ]);
        let (r, s) = preparar_com_a_pasta_nativa(&jogo, apply::ler_pasta_mods(&jogo));
        assert_eq!(s.json_falhou, None);
        assert_eq!(s.jsons.len(), 2);
        assert!(jogo.join(CONFIG_TAGS_DE_ROUPA).is_file());
        assert!(s.jsons.iter().any(|destino| destino.ends_with("0002.json") && destino.is_file()));

        // Simula um erro de gravação para cobrir o estado que a aba Mods recebe da sincronização.
        let mut r = r.unwrap();
        r.nativa = Some(super::super::pasta_nativa::Sincronia {
            json_falhou: Some("Permission denied".into()),
            ..Default::default()
        });
        let texto = texto_do_relatorio(&r, &nada(), &[]);
        assert!(texto.contains("Permission denied"));
        assert!(texto.contains("overrides.tags → sem efeito / no effect"));
        let luzes = estados_de(Some(&r), &EstadosDosMods::default(), &[]);
        assert_eq!(luzes.cor(&r.raiz.join("A")), Some(CorDoMod::Amarelo));
        let lista = super::super::lista_dos_mods::montar(Some(&r.raiz), &luzes, &SEM_MODIO, &[], &[]);
        let i = lista.nomes.iter().position(|n| n == "A").unwrap();
        for (idioma, razao) in [
            (crate::localizacao::IdiomaDaInterface::Portugues, "não foi possível gravar"),
            (crate::localizacao::IdiomaDaInterface::Ingles, "could not write"),
            (crate::localizacao::IdiomaDaInterface::ChinesSimplificado, "无法写入"),
        ] {
            let motivo = lista.motivo_no_idioma(&lista.motivos[i], idioma);
            assert!(motivo.contains(razao) && motivo.contains("Permission denied"), "{motivo}");
        }
        let _ = std::fs::remove_dir_all(&jogo);
    }

    #[test]
    fn boot_exclui_o_bundle_windows_sem_excluir_o_mod_que_o_embutiu() {
        let jogo = pasta_de_teste("bundles-windows");
        std::fs::create_dir_all(jogo.join("archive/Mac/content")).unwrap();
        let raiz = pasta(&jogo);
        let archive_xl = "Acessorio/zip/red4ext/plugins/ArchiveXL";
        let archive_do_framework = format!("{archive_xl}/Bundle/ArchiveXL.archive");
        let xl_do_framework = format!("{archive_xl}/Bundle/VisualTags.xl");
        let archive_bytes = archive_com(&[0x1234]);
        escrever_em(&raiz, &[
            (&archive_do_framework, &archive_bytes),
            (&xl_do_framework, b"overrides:\n  tags:\n    DoFramework:\n      manga: [ 3 ]\n"),
            ("Acessorio/a.archive", &archive_bytes),
            ("Acessorio/r6/scripts/a.reds", b"func A() {}"),
            ("Acessorio/r6/scripts/Frameworks/Codeware.Global.reds", b"public native class Codeware {}"),
            ("Extensao/red4ext/plugins/ArchiveXL/MinhaTag.xl", b"overrides:\n  tags:\n    DoAcessorio:\n      manga: [ 5 ]\n"),
        ]);
        let (_, primeiro) = preparar_com_a_pasta_nativa(&jogo, apply::ler_pasta_mods(&jogo));
        let destino_velho = primeiro.nativos.iter().find(|(p, _, _)| p == &raiz.join(&archive_do_framework)).unwrap().1.clone();
        assert!(destino_velho.exists());
        assert!(std::fs::read_to_string(jogo.join(CONFIG_TAGS_DE_ROUPA)).unwrap().contains("DoFramework"));

        let dll = format!("{archive_xl}/archiveXL.DLL");
        escrever_em(&raiz, &[
            (&dll, b"MZ"),
            (&format!("{archive_xl}/Scripts/ArchiveXL.Global.reds"), b"public native class ArchiveXL {}"),
            ("TweakXL/red4ext/plugins/TweakXL/Scripts/TweakXL.Global.reds", b"public native class TweakXL {}"),
            ("Codeware/red4ext/plugins/Codeware/Codeware.dll", b"MZ"),
            ("Config/red4ext/plugins/mod_settings/mod_settings.dll", b"MZ"),
            ("Config/red4ext/plugins/mod_settings/packed.reds", b"public native class ModSettings {}"),
            ("Config/red4ext/plugins/mod_settings/ModSettings.archive", &archive_bytes),
        ]);
        let leitura = apply::ler_pasta_mods(&jogo);
        assert_eq!(leitura.frameworks_windows.len(), 5);
        assert_eq!(leitura.frameworks_windows.get(&raiz.join("Acessorio/r6/scripts/Frameworks/Codeware.Global.reds")), Some(&"Codeware"));
        assert_eq!(reds(&raiz), [raiz.join("Acessorio/r6/scripts/a.reds")]);
        let (r, s) = preparar_com_a_pasta_nativa(&jogo, leitura);
        assert_eq!(s.nativos.len(), 1);
        assert_eq!(s.nativos[0].0, raiz.join("Acessorio/a.archive"));
        assert!(!destino_velho.exists());
        assert!(raiz.join(&dll).exists() && raiz.join(&archive_do_framework).exists());
        let json = std::fs::read_to_string(jogo.join(CONFIG_TAGS_DE_ROUPA)).unwrap();
        assert!(!json.contains("DoFramework") && json.contains("DoAcessorio"), "{json}");

        let mut r = r.unwrap();
        r.nativa = Some(s);
        let luzes = estados_de(Some(&r), &EstadosDosMods::default(), &[]);
        for (nome, cor) in [
            ("Acessorio", CorDoMod::Amarelo), ("Extensao", CorDoMod::Verde),
            ("Codeware", CorDoMod::Vermelho), ("TweakXL", CorDoMod::Vermelho),
            ("Config", CorDoMod::Vermelho),
        ] {
            assert_eq!(luzes.cor(&raiz.join(nome)), Some(cor), "{nome}");
        }
        let texto = texto_do_relatorio(&r, &Sabido { luzes: &luzes, ..nada() }, &[]);
        assert_eq!(texto.matches("pacote de Windows do ArchiveXL ignorado").count(), 1, "{texto}");
        assert!(texto.contains("abra Configurações de mods no menu principal ou de pausa"), "{texto}");
        let _ = std::fs::remove_dir_all(&jogo);
    }

    /// O boot com `factories` na `Mods/`: cada `.xl` vai ao jogo num `.json` do 1º nível, sem tabela. O `.csv` que não está num archive da
    /// `Mods/` nem de um mod ligado do mod.io deixa o mod amarelo, com o motivo no bloco dele; sem `archive/Mac`, todo `factories` fica sem
    /// efeito.
    #[test]
    fn boot_entrega_os_factories_ao_jogo_e_marca_o_que_fica_sem_efeito() {
        use bwms_primitives::resource_path_hash;
        let jogo = pasta_de_teste("factories-no-jogo");
        let caminho_do_jogo = "base\\gameplay\\factories\\vehicles\\vehicles.csv";
        let archive_base = archive_com(&[resource_path_hash(caminho_do_jogo)]);
        escrever_em(&jogo.join("archive/Mac/content"), &[("basegame_4_gamedata.archive", &archive_base)]);
        let f = archive_com(&[resource_path_hash("f\\f.csv")]);
        escrever_em(
            &jogo.join("Mods"),
            &[
                ("F/f.archive", &f),
                ("F/f.archive.xl", b"factories:\n  - f\\f.csv\n"),
                ("G/g.archive.xl", b"factories: [ g\\g.csv, f\\f.csv ]\n"),
                ("M/m.xl", b"factories: m\\m.csv\n"),
                ("Z/base.xl", format!("factories: {caminho_do_jogo}\n").as_bytes()),
            ],
        );
        let pasta_do_modio = jogo.join("modio/1");
        escrever_em(&pasta_do_modio, &[("archive/m.archive", &archive_com(&[resource_path_hash("m\\m.csv")]))]);
        let modio = ModsDoModIo {
            pastas: vec![pasta_do_modio.clone()],
            ids: vec![Some(1)],
            rotulos: vec!["M (mod.io 1)".into()],
            ligados: vec![Some(true)],
            archives: vec![vec![pasta_do_modio.join("archive/m.archive")]],
            luzes: vec![ModStatus::Ok],
            motivos: vec![String::new()],
            traducoes: TraducoesDosMotivos::new(),
        };
        let (r, s) = preparar_com_a_pasta_nativa(&jogo, apply::ler_pasta_mods(&jogo));
        let mut r = r.unwrap();
        assert_eq!(s.json_falhou, None);
        let rel: Vec<String> = s.jsons.iter().map(|p| p.strip_prefix(&jogo).unwrap().display().to_string()).collect();
        assert_eq!(
            rel,
            ["archive/Mac/mod/BWMS-Mods/xl/0001-f.archive.json", "archive/Mac/mod/BWMS-Mods/xl/0002-g.archive.json", "archive/Mac/mod/BWMS-Mods/xl/0003-m.json",
             "archive/Mac/mod/BWMS-Mods/xl/0004-base.json"]
        );
        assert_eq!(std::fs::read_to_string(&s.jsons[1]).unwrap(), "{\n    \"factories\": [\n        \"g\\\\g.csv\",\n        \"f\\\\f.csv\"\n    ]\n}\n");
        assert!(!jogo.join("red4ext/bwms-factories.txt").exists());
        let g = r.raiz.join("G/g.archive.xl");
        assert!(r.factories_sem_efeito.is_empty());
        let montados: HashSet<_> = s.nativos.iter().map(|(_, p, _)| p).chain(modio.archives.iter().flatten())
            .chain([&jogo.join("archive/Mac/content/basegame_4_gamedata.archive")])
            .flat_map(|p| crate::arquivos_do_jogo::hashes_do_archive(p).into_iter().flatten()).collect();
        r.factories_sem_efeito = bwms_primitives::instalacao::xl_no_jogo::csvs_fora_do_jogo(
            &std::mem::take(&mut r.factories_a_conferir),
            |h| montados.contains(&h),
        );
        assert_eq!(r.factories_sem_efeito, [(g.clone(), Motivo::CsvForaDoJogo(vec!["g\\g.csv".into()]))]);
        let luzes = estados_de(Some(&r), &EstadosDosMods::default(), &[]);
        let cor = |m: &str| luzes.cor(&r.raiz.join(m));
        assert_eq!((cor("F"), cor("G"), cor("M"), cor("Z")),
            (Some(CorDoMod::Verde), Some(CorDoMod::Amarelo), Some(CorDoMod::Verde), Some(CorDoMod::Verde)));
        r.nativa = Some(s);
        let texto = texto_do_relatorio(&r, &nada(), &[]);
        for linha in [
            "seções / sections: f.archive.xl — factories → jogo / game\n",
            "4 .json em archive/Mac/mod/BWMS-Mods/xl para o jogo carregar os itens (factories) desses .xl",
            "aviso / warning: g.archive.xl — itens (factories) sem efeito no jogo / items (factories) have no effect in the game\n  detalhe / detail: g\\g.csv não está em nenhum .archive",
        ] {
            assert!(texto.contains(linha), "falta {linha:?} em:\n{texto}");
        }
        assert!(!texto.contains("textos (localization.onscreens) dos .xl da Mods"), "{texto}");

        // Sem `archive/Mac`: nenhum `.json`, e os quatro `factories` sem efeito.
        std::fs::remove_dir_all(jogo.join("archive")).unwrap();
        let (r, _) = preparar_com_a_pasta_nativa(&jogo, apply::ler_pasta_mods(&jogo));
        let r = r.unwrap();
        let motivos: Vec<&Motivo> = r.factories_sem_efeito.iter().map(|(_, m)| m).collect();
        assert_eq!(motivos, [&Motivo::SemPastaDoJogo; 4]);
        let texto = texto_do_relatorio(&r, &nada(), &[]);
        assert!(texto.contains("seções / sections: m.xl — factories → sem efeito / no effect\n"), "{texto}");
        let _ = std::fs::remove_dir_all(&jogo);
    }
}
