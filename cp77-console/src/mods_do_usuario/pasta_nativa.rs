//! Os `.archive` da `Mods/` entregues à pasta que o próprio jogo monta, `<jogo>/archive/Mac/mod/`: sem gancho, sem conta e sem rede, o jogo
//! a carrega no scope 6, acima de `patch`/`ep1`/`content` (`relatorios/A.md`, RE do `InitializeArchives` `0x10151a118` → `0x10151bc90`).
//!
//! Cada archive vira um clone APFS (`clonefile(2)`, sem dado copiado) em `archive/Mac/mod/BWMS-Mods/<NNNN>/<nome>`, com `NNNN` a posição na
//! ordem de carga da `Mods/` (vence o 1º). A ordem sai do nome sem `modlist.txt`: o jogo lista a pasta com glob recursivo, ordena pelo
//! caminho inteiro com `strcmp` (`0x10151e5e4` → `0x1000303d8` → `_strcmp`) e, dentro do conjunto, o 1º archive que tem o recurso serve
//! (`RequestResource` `0x10151a748`). O `modlist.txt` da pasta é do usuário: só entradas dele vêm antes, e ele não é lido nas subpastas. O nome
//! do arquivo fica o mesmo da `Mods/` porque o `ArchiveExists` dos mods compara o nome.
//!
//! `BWMS-Mods/` é do BWMS (o nome é nosso) e, a cada abertura, espelha a `Mods/` atual: o que está lá dentro e não é o destino de um
//! `.archive` aceito da `Mods/` sai, por caminho exato, sem seguir link (o link sai, o alvo dele fica). Sem lista do que foi posto: o jogo
//! carrega todo `*.archive` da pasta, então o que importa é o que está nela, e um clone que uma lista perdeu ficaria montado sem o BWMS
//! saber. Fora de `BWMS-Mods/` nada é tocado. O que não chega à pasta (sem `archive/Mac/`, clone e cópia que falham) e o clone que o jogo não
//! montou ficam fora do jogo: o relatório da `Mods/` diz qual e por quê (`pasta_mods::conferir_montagem`).
//!
//! A mesma passada põe em `BWMS-Mods/xl/` os `.json` da parte dos `.xl` que o jogo aplica (`bwms_primitives::instalacao::xl_no_jogo`), no mesmo
//! espelho: `.json` que o plano não pede sai. É tudo ou nada: com um `.json` que não gravou, os outros saem; os textos o BWMS aplica (as
//! tabelas só os tiram com todos no disco, `xl_no_jogo::no_disco`), e o `factories` fica sem efeito, com o mod amarelo (`pasta_mods`).

use crate::arquivos_do_jogo::Recusa;
use super::trocas_de_cabelo::{self, Troca};
use bwms_primitives::instalacao::xl_no_jogo::ConfigDoJogo;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::ffi::{c_char, c_int, c_void, CString, OsStr};
use std::fs::Metadata;
use std::io::{self, Read};
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// A pasta de archives de mod que o jogo monta sozinho (`0x10442f338` + `0x10151c340`: `<base>/archive/mac/mod`; o APFS não distingue caixa).
pub(crate) const PASTA_NATIVA: &str = "archive/Mac/mod";

/// A subpasta do BWMS dentro dela.
pub(crate) const PASTA_DO_BWMS: &str = "BWMS-Mods";

/// `CLONE_NOFOLLOW` de `<sys/clonefile.h>`.
const CLONE_NOFOLLOW: u32 = 0x0001;

const XATTR_NOFOLLOW: c_int = 0x0001;
const MARCA_DA_ORIGEM: &std::ffi::CStr = c"com.blackwall.bwms.archive-source-v1";

extern "C" {
    fn clonefile(src: *const c_char, dst: *const c_char, flags: u32) -> c_int;
    fn getxattr(path: *const c_char, name: *const c_char, value: *mut c_void, size: usize, position: u32, options: c_int) -> isize;
    fn fsetxattr(fd: c_int, name: *const c_char, value: *const c_void, size: usize, position: u32, options: c_int) -> c_int;
}

/// Como o archive chegou à pasta nativa.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Via {
    /// Clone APFS: o arquivo divide os blocos com o da `Mods/`.
    Clone,
    /// Cópia normal: o volume não faz clone.
    Copia,
    /// Já estava lá e continua correspondente ao arquivo da `Mods/`.
    Mantido,
    /// A instalação manual já entrega o mesmo archive com o mesmo nome.
    Manual,
}

/// Por que um archive aceito ficou fora do jogo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum MotivoDeFora {
    /// O jogo não tem `archive/Mac/`.
    SemPastaDoJogo,
    /// Clone e cópia falharam.
    NaoCopiou(String),
    /// O jogo não montou o clone (`pasta_mods::conferir_montagem`).
    JogoNaoMontou,
}

impl MotivoDeFora {
    /// `(PT-BR, inglês)`, cada um com a ação.
    pub(crate) fn texto(&self) -> (String, String) {
        match self {
            MotivoDeFora::SemPastaDoJogo => (
                "o jogo não tem a pasta archive/Mac; verifique a integridade dos arquivos do jogo na Steam e abra o jogo de novo".into(),
                "the game has no archive/Mac folder; verify the integrity of the game files in Steam and start the game again".into(),
            ),
            MotivoDeFora::NaoCopiou(e) => (
                format!(
                    "não deu para pôr o arquivo em archive/Mac/mod ({e}); confira o espaço livre e a permissão da pasta do jogo e abra o jogo de novo"
                ),
                format!(
                    "the file could not be placed in archive/Mac/mod ({e}); check the free space and permissions of the game folder and start the \
                     game again"
                ),
            ),
            MotivoDeFora::JogoNaoMontou => (
                "o jogo não montou o arquivo da pasta archive/Mac/mod; baixe o mod de novo e abra o jogo de novo".into(),
                "the game did not mount the file from archive/Mac/mod; download the mod again and start the game again".into(),
            ),
        }
    }
}

/// O resultado da sincronização de uma abertura.
#[derive(Debug, Default)]
pub(crate) struct Sincronia {
    /// `(archive da Mods/, destino na pasta nativa, via)` na ordem de carga: o que está na pasta agora.
    pub(crate) nativos: Vec<(PathBuf, PathBuf, Via)>,
    /// Os archives aceitos que não chegaram à pasta, na ordem de carga.
    pub(crate) fora: Vec<(PathBuf, MotivoDeFora)>,
    /// Os que não entram por caminho nenhum.
    pub(crate) recusados: Vec<(PathBuf, Recusa)>,
    pub(crate) colisoes_de_nome: Vec<ColisaoDeNome>,
    /// Entradas que saíram de `BWMS-Mods/` (arquivo ou link; pasta não conta) porque não são destino de um `.archive` nem de um `.json` atual.
    pub(crate) removidos: usize,
    /// Os `.json` do plano que estão no disco agora, com o conteúdo do plano.
    pub(crate) jsons: Vec<PathBuf>,
    /// O erro do `.json` que não gravou; com ele, nenhum `.json` fica.
    pub(crate) json_falhou: Option<String>,
    pub(crate) trocas_de_cabelo: std::collections::HashMap<PathBuf, PathBuf>,
    pub(crate) avisos_de_troca: Vec<(PathBuf, String)>,
    pub(crate) configuracao_de_troca_invalida: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ColisaoDeNome {
    pub(crate) arquivo: PathBuf,
    pub(crate) primeiro: PathBuf,
    pub(crate) identico: bool,
}

/// O destino de cada archive, relativo ao jogo: `archive/Mac/mod/BWMS-Mods/<NNNN>/<nome>`, `NNNN` a posição (de 1) com o mesmo número de
/// dígitos para todos (no mínimo 4): o `strcmp` do jogo põe `0010` depois de `0009`, e não `10` antes de `9`.
fn destinos(nomes: &[&std::ffi::OsStr]) -> Vec<PathBuf> {
    let digitos = nomes.len().to_string().len().max(4);
    nomes
        .iter()
        .enumerate()
        .map(|(i, n)| Path::new(PASTA_NATIVA).join(PASTA_DO_BWMS).join(format!("{:0digitos$}", i + 1)).join(n))
        .collect()
}

/// O inode detecta a troca por outro arquivo e o ctime detecta a regravação do mesmo inode, mesmo preservando o mtime.
fn geracao(meta: &Metadata) -> [u8; 32] {
    let mut dados = [0; 32];
    for (campo, valor) in dados.chunks_exact_mut(8).zip([meta.dev(), meta.ino(), meta.ctime() as u64, meta.ctime_nsec() as u64]) {
        campo.copy_from_slice(&valor.to_le_bytes());
    }
    dados
}

fn marca_do_espelho(destino: &Path) -> io::Result<([u8; 64], usize)> {
    let caminho = CString::new(destino.as_os_str().as_bytes()).map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
    let mut marca = [0; 64];
    let n = unsafe { getxattr(caminho.as_ptr(), MARCA_DA_ORIGEM.as_ptr(), marca.as_mut_ptr().cast(), marca.len(), 0, XATTR_NOFOLLOW) };
    if n < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok((marca, n as usize))
}

fn marcar_geracao(arquivo: &std::fs::File, marca: &[u8]) {
    // Volumes sem xattr são atendidos pela comparação de conteúdo.
    unsafe { fsetxattr(arquivo.as_raw_fd(), MARCA_DA_ORIGEM.as_ptr(), marca.as_ptr().cast(), marca.len(), 0, 0) };
}

pub(super) fn archives_iguais(origem: &Path, copia: &Path, tamanho: u64) -> io::Result<bool> {
    let mut copia = std::fs::File::open(copia)?;
    conteudo_da_copia(origem, &mut copia, tamanho, None)
}

fn conteudo_da_copia(origem: &Path, copia: &mut std::fs::File, tamanho: u64, troca: Option<&Troca>) -> io::Result<bool> {
    use std::io::{Seek, SeekFrom};
    let mut origem = std::fs::File::open(origem)?;
    if origem.metadata()?.len() != tamanho || copia.metadata()?.len() != tamanho {
        return Ok(false);
    }
    let mut faltam = tamanho;
    if let Some(troca) = troca {
        // Só o índice difere. Compara a transformação esperada sem alterar nem clonar o archive.
        let (posicao, indice) = trocas_de_cabelo::indice_remapeado(&mut origem, troca)?;
        let fim = posicao.checked_add(indice.len() as u64).filter(|&n| n <= tamanho)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "índice fora do archive"))?;
        origem.rewind()?;
        if !mesmos_bytes(&mut origem, copia, posicao)? || !mesmos_bytes(&mut indice.as_slice(), copia, indice.len() as u64)? {
            return Ok(false);
        }
        origem.seek(SeekFrom::Start(fim))?;
        faltam -= fim;
    }
    Ok(mesmos_bytes(&mut origem, copia, faltam)? && origem.read(&mut [0])? == 0 && copia.read(&mut [0])? == 0)
}

fn mesmos_bytes(origem: &mut impl Read, copia: &mut std::fs::File, mut faltam: u64) -> io::Result<bool> {
    let mut a = [0u8; 16 * 1024];
    let mut b = [0u8; 16 * 1024];
    while faltam > 0 {
        let n = faltam.min(a.len() as u64) as usize;
        origem.read_exact(&mut a[..n])?;
        copia.read_exact(&mut b[..n])?;
        if a[..n] != b[..n] {
            return Ok(false);
        }
        faltam -= n as u64;
    }
    Ok(true)
}

fn marca_da_copia(meta: &Metadata, troca: Option<&Troca>) -> ([u8; 64], usize) {
    let mut marca = [0; 64];
    marca[..32].copy_from_slice(&geracao(meta));
    let Some(troca) = troca else { return (marca, 32) };
    for (index, (origem, destino)) in troca.pares.iter().enumerate() {
        let i = 32 + index * 16;
        marca[i..i + 8].copy_from_slice(&origem.to_le_bytes());
        marca[i + 8..i + 16].copy_from_slice(&destino.to_le_bytes());
    }
    (marca, 64)
}

fn em_dia(origem: &Path, meta: &Metadata, destino: &Path, troca: Option<&Troca>) -> bool {
    let Ok(espelho) = std::fs::symlink_metadata(destino) else { return false };
    if !espelho.is_file() || meta.len() != espelho.len() || !meta.modified().ok().is_some_and(|m| espelho.modified().ok() == Some(m)) {
        return false;
    }
    let origem_atual = geracao(meta);
    let (marca, tamanho) = marca_da_copia(meta, troca);
    match marca_do_espelho(destino) {
        Ok((gravada, n)) if n == tamanho && gravada == marca => true,
        // O macOS pode mudar o ctime sem regravar os dados. Só com o mesmo volume, inode
        // e remapeamento vale conferir o conteúdo em vez de descartar a cópia.
        Ok((gravada, n)) if n == tamanho && gravada[..16] == marca[..16] && gravada[32..] == marca[32..] => {
            let Ok(mut arquivo) = std::fs::File::open(destino) else { return false };
            if !conteudo_da_copia(origem, &mut arquivo, meta.len(), troca).unwrap_or(false)
                || !std::fs::symlink_metadata(origem).is_ok_and(|m| geracao(&m) == origem_atual)
                || !arquivo.metadata().is_ok_and(|m| geracao(&m) == geracao(&espelho) && m.nlink() == 1)
            {
                return false;
            }
            marcar_geracao(&arquivo, &marca[..tamanho]);
            true
        }
        Ok(_) => false,
        Err(e) if e.kind() == io::ErrorKind::Unsupported && troca.is_none() => {
            archives_iguais(origem, destino, meta.len()).unwrap_or(false)
                && std::fs::metadata(origem).is_ok_and(|m| geracao(&m) == origem_atual)
        }
        // Na atualização, clones antigos sem a marca são recriados uma vez, sem ler todo o archive.
        Err(_) => false,
    }
}

fn conferir_origem_da_copia(origem: &Path, destino: &Path, antes: &Metadata, atual: &Metadata) -> io::Result<()> {
    if atual.is_file() && atual.dev() == antes.dev() && atual.ino() == antes.ino()
        && atual.len() == antes.len() && atual.modified()? == antes.modified()?
        && archives_iguais(origem, destino, atual.len())?
        && geracao(&std::fs::symlink_metadata(origem)?) == geracao(atual)
    {
        return Ok(());
    }
    Err(io::Error::other("o archive mudou durante a sincronização"))
}

/// Clona `origem` em `destino` (que não existe); sem clone no volume, copia. A data de modificação fica a da origem nos dois casos, para o
/// `em_dia` da abertura seguinte.
fn clonar_ou_copiar(origem: &Path, meta: &Metadata, destino: &Path, troca: Option<&Troca>) -> std::io::Result<Via> {
    let (Ok(o), Ok(d)) = (CString::new(origem.as_os_str().as_bytes()), CString::new(destino.as_os_str().as_bytes())) else {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "caminho com byte nulo"));
    };
    // SAFETY: os dois caminhos são `CString` válidos até o fim da chamada.
    let via = if unsafe { clonefile(o.as_ptr(), d.as_ptr(), CLONE_NOFOLLOW) } == 0 {
        Via::Clone
    } else {
        std::fs::copy(origem, destino)?;
        Via::Copia
    };
    let atual = std::fs::symlink_metadata(origem)?;
    if geracao(&atual) != geracao(meta) {
        conferir_origem_da_copia(origem, destino, meta, &atual)?;
    }
    let mut arquivo = std::fs::File::options().read(troca.is_some()).write(true).open(destino)?;
    if let Some(troca) = troca {
        trocas_de_cabelo::remapear(&mut arquivo, troca)?;
    }
    arquivo.set_modified(meta.modified()?)?;
    let (marca, tamanho) = marca_da_copia(&atual, troca);
    marcar_geracao(&arquivo, &marca[..tamanho]);
    Ok(via)
}

/// Põe `origem` em `destino` por um temporário oculto ao lado (o glob `*.archive` do jogo não o vê) e `rename`, trocando o que estava lá.
fn por(origem: &Path, destino: &Path, troca: Option<&Troca>) -> std::io::Result<Via> {
    let meta = std::fs::metadata(origem)?;
    if em_dia(origem, &meta, destino, troca) {
        return Ok(Via::Mantido);
    }
    let pai = destino.parent().ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidInput, "destino sem pasta"))?;
    std::fs::create_dir_all(pai)?;
    let tmp = temporario(destino);
    let _ = std::fs::remove_file(&tmp);
    let via = clonar_ou_copiar(origem, &meta, &tmp, troca);
    match via {
        Ok(v) => std::fs::rename(&tmp, destino).map(|_| v).inspect_err(|_| {
            let _ = std::fs::remove_file(&tmp);
        }),
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(e)
        }
    }
}

fn temporario(destino: &Path) -> PathBuf {
    let nome = destino.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    destino.with_file_name(format!(".{nome}.bwms-tmp"))
}

/// Tira de `dir` tudo que não é um arquivo comum num caminho de `manter`, sem seguir link: o tipo vem da entrada (`lstat`), o link sai com
/// `unlink` e a pasta é descida e sai se ficou vazia. Devolve quantas entradas que não são pasta saíram.
fn limpar(dir: &Path, manter: &HashSet<PathBuf>) -> usize {
    // A lista inteira antes de apagar: apagar durante o `readdir` deixa a leitura seguinte indefinida (POSIX) e pode pular entrada.
    let Ok(entradas) = std::fs::read_dir(dir).map(|l| l.flatten().collect::<Vec<_>>()) else { return 0 };
    let mut tiradas = 0;
    for e in entradas {
        let p = e.path();
        let Ok(tipo) = e.file_type() else { continue };
        if tipo.is_dir() {
            tiradas += limpar(&p, manter);
            let _ = std::fs::remove_dir(&p);
        } else if !(tipo.is_file() && manter.contains(&p)) {
            match std::fs::remove_file(&p) {
                Ok(()) => tiradas += 1,
                Err(erro) => crate::log_dev!("[mods] {} não saiu de {PASTA_DO_BWMS}: {erro}", p.display()),
            }
        }
    }
    tiradas
}

/// Deixa em `raiz` (`BWMS-Mods/`) só os arquivos comuns de `manter`. `raiz` que é link ou arquivo sai inteira: o nome é do BWMS, e sair por
/// `unlink` não toca o alvo.
fn espelhar(raiz: &Path, manter: &HashSet<PathBuf>) -> usize {
    match std::fs::symlink_metadata(raiz) {
        Err(_) => 0,
        Ok(m) if m.is_dir() => limpar(raiz, manter),
        Ok(_) => usize::from(std::fs::remove_file(raiz).is_ok()),
    }
}

/// As entradas salvas para um mesmo penteado compartilham a pasta do mod e os pares de hashes.
fn grupo_de_troca<'a>(archive: &'a Path, troca: &Troca) -> (&'a OsStr, [(u64, u64); 2]) {
    (archive.iter().next().unwrap_or_default(), troca.pares)
}

/// A árvore manual, sem seguir links internos nem entrar no espelho do BWMS.
/// Uma raiz redirecionada ou incompleta ainda serve ao diagnóstico.
pub(super) fn archives_manuais(jogo: &Path) -> (Vec<PathBuf>, bool) {
    let raiz = jogo.join(PASTA_NATIVA);
    let Ok(meta) = raiz.symlink_metadata() else { return (Vec::new(), false) };
    if !meta.is_dir() && !meta.file_type().is_symlink() {
        return (Vec::new(), false);
    }
    let mut completa = meta.is_dir();
    let mut pastas = vec![raiz.clone()];
    let mut archives = Vec::new();
    while let Some(pasta) = pastas.pop() {
        let Ok(entradas) = std::fs::read_dir(&pasta) else {
            completa = false;
            continue;
        };
        for entrada in entradas {
            let Ok(entrada) = entrada else {
                completa = false;
                continue;
            };
            if pasta == raiz && entrada.file_name().eq_ignore_ascii_case(PASTA_DO_BWMS) {
                continue;
            }
            let caminho = entrada.path();
            match entrada.file_type() {
                Ok(tipo) if tipo.is_dir() => pastas.push(caminho),
                Ok(tipo) if tipo.is_symlink() => completa = false,
                Ok(tipo) if tipo.is_file() && caminho.extension().is_some_and(|e| e.eq_ignore_ascii_case("archive")) => archives.push(caminho),
                Ok(_) => {}
                Err(_) => completa = false,
            }
        }
    }
    archives.sort_unstable_by(|a, b| a.as_os_str().as_bytes().cmp(b.as_os_str().as_bytes()));
    (archives, completa)
}

fn archive_identico(origem: &Path, copia: &Path, meta: &Metadata) -> bool {
    if copia.to_str().is_none() {
        return false;
    }
    let Ok(m) = copia.symlink_metadata() else { return false };
    if !m.is_file() || meta.len() != m.len() {
        return false;
    }
    let mesmo_arquivo = (meta.dev(), meta.ino()) == (m.dev(), m.ino());
    (mesmo_arquivo || archives_iguais(origem, copia, meta.len()).unwrap_or(false))
        && origem.metadata().is_ok_and(|agora| geracao(&agora) == geracao(meta))
        && copia.symlink_metadata().is_ok_and(|agora| geracao(&agora) == geracao(&m))
}

fn reaproveitar_manuais(
    jogo: &Path,
    origens: &[&Path],
    espelhos: &[PathBuf],
    pasta_mods: &Path,
    trocas: &BTreeMap<PathBuf, Troca>,
) -> HashMap<PathBuf, PathBuf> {
    if origens.is_empty() || !jogo.join(PASTA_NATIVA).join("modlist.txt").symlink_metadata().is_err_and(|e| e.kind() == io::ErrorKind::NotFound) {
        return HashMap::new();
    }
    let (manuais, completa) = archives_manuais(jogo);
    if !completa || manuais.is_empty() {
        return HashMap::new();
    }
    let troca_de = |origem: &Path| origem.strip_prefix(pasta_mods).ok().and_then(|rel| trocas.get(rel));
    let mut por_nome: HashMap<&OsStr, Vec<&Path>> = HashMap::new();
    for manual in &manuais {
        if let Some(nome) = manual.file_name() {
            por_nome.entry(nome).or_default().push(manual);
        }
    }
    let mut recursos = HashMap::<&Path, Option<Vec<u64>>>::new();
    let mut reaproveitados = HashMap::new();
    for (&origem, espelho) in origens.iter().zip(espelhos) {
        let Some(candidatos) = origem.file_name().and_then(|nome| por_nome.get(nome)) else { continue };
        if troca_de(origem).is_some() {
            continue;
        }
        let Ok(meta) = origem.metadata() else { continue };
        let Some(&manual) = candidatos.iter().find(|p| archive_identico(origem, p, &meta)) else { continue };
        let ordem = |caminho: &Path| {
            espelho.as_os_str().as_bytes() < caminho.as_os_str().as_bytes()
                && caminho.as_os_str().as_bytes() < manual.as_os_str().as_bytes()
        };
        let entre = origens.iter().copied().zip(espelhos.iter().map(PathBuf::as_path))
            .chain(manuais.iter().map(|p| (p.as_path(), p.as_path())))
            .filter(|(_, destino)| ordem(destino));
        let mut entre = entre.peekable();
        if entre.peek().is_some() {
            let Some(hashes) = crate::arquivos_do_jogo::hashes_do_archive(origem) else { continue };
            let hashes: HashSet<_> = hashes.into_iter().collect();
            // O espelho deixa de vencer um recurso apenas se for seguido por um
            // concorrente antes da instalação manual. Inclui o resultado possível
            // de um remapeamento, que ainda pode falhar e manter os hashes de origem.
            if entre.any(|(outro, destino)| {
                recursos.entry(outro).or_insert_with(|| {
                    let mut h = crate::arquivos_do_jogo::hashes_do_archive(outro)?;
                    if outro != destino {
                        if let Some(troca) = troca_de(outro) {
                            let possiveis = troca.pares.map(|(de, para)| h.contains(&de).then_some(para));
                            h.extend(possiveis.into_iter().flatten());
                        }
                    }
                    Some(h)
                }).as_ref().is_none_or(|h| h.iter().any(|hash| hashes.contains(hash)))
            }) {
                continue;
            }
        }
        reaproveitados.insert(origem.to_path_buf(), manual.to_path_buf());
    }
    reaproveitados
}

/// Sincroniza `archives` (os da `Mods/`, na ordem de carga) e os `.json` de `configs` com `<jogo>/archive/Mac/mod/BWMS-Mods/`. Roda no
/// `on_load`, antes do `InitializeArchives` do jogo e da leitura das configs (`0x101cbd304`).
pub(crate) fn sincronizar(jogo: &Path, archives: &[PathBuf], configs: &[ConfigDoJogo]) -> Sincronia {
    let mut s = Sincronia::default();
    let raiz = jogo.join(PASTA_NATIVA).join(PASTA_DO_BWMS);
    let pasta_do_jogo = jogo.join(PASTA_NATIVA).parent().is_some_and(Path::is_dir);
    let pasta_mods = super::pasta_mods::pasta(jogo);
    let trocas = if pasta_do_jogo {
        trocas_de_cabelo::ler(jogo).unwrap_or_else(|e| {
            s.configuracao_de_troca_invalida = Some(e);
            Default::default()
        })
    } else {
        Default::default()
    };
    let tem_troca = |p: &Path| p.strip_prefix(&pasta_mods).is_ok_and(|rel| trocas.contains_key(rel));
    // Só o primeiro archive válido com cada nome pode entrar; o ArchiveExists distingue archives pelo nome.
    let mut primeiro_por_nome = HashMap::<&OsStr, &Path>::new();
    let mut aceitos = Vec::<&Path>::new();
    for arquivo in archives {
        let nome = arquivo.file_name().unwrap_or_default();
        if arquivo.to_str().and_then(crate::arquivos_do_jogo::archive_valido).is_none() {
            s.recusados.push((arquivo.clone(), Recusa::Invalido));
        } else if let Some(&primeiro) = primeiro_por_nome.get(nome) {
            // Bytes iguais só representam o mesmo conteúdo se nenhum espelho receber uma troca.
            let identico = !tem_troca(arquivo) && !tem_troca(primeiro)
                && arquivo.metadata().is_ok_and(|meta| archive_identico(arquivo, primeiro, &meta));
            s.colisoes_de_nome.push(ColisaoDeNome { arquivo: arquivo.clone(), primeiro: primeiro.to_path_buf(), identico });
            if !identico {
                s.recusados.push((arquivo.clone(), Recusa::NomeRepetido));
            }
        } else {
            primeiro_por_nome.insert(nome, arquivo);
            aceitos.push(arquivo);
        }
    }
    let alvos: Vec<PathBuf> =
        destinos(&aceitos.iter().map(|a| a.file_name().unwrap_or_default()).collect::<Vec<_>>()).iter().map(|d| jogo.join(d)).collect();
    let manuais = reaproveitar_manuais(jogo, &aceitos, &alvos, &pasta_mods, &trocas);
    let jsons: Vec<(PathBuf, &str)> =
        if pasta_do_jogo { configs.iter().map(|c| (jogo.join(&c.destino), c.conteudo.as_str())).collect() } else { Vec::new() };
    let espelhos = aceitos.iter().zip(&alvos).filter(|(origem, _)| !manuais.contains_key(**origem)).map(|(_, p)| p.clone());
    s.removidos = espelhar(&raiz, &espelhos.chain(jsons.iter().map(|(p, _)| p.clone())).collect());
    match por_jsons(&jsons) {
        Ok(()) => s.jsons = jsons.into_iter().map(|(p, _)| p).collect(),
        Err(e) => {
            for (p, _) in &jsons {
                let _ = std::fs::remove_file(p);
            }
            s.json_falhou = Some(e.to_string());
        }
    }
    if !pasta_do_jogo {
        s.fora = aceitos.iter().map(|a| (a.to_path_buf(), MotivoDeFora::SemPastaDoJogo)).collect();
        return s;
    }
    let destinos_de_troca: HashMap<_, _> = aceitos.iter().zip(&alvos).filter_map(|(&origem, destino)| {
        let rel = origem.strip_prefix(&pasta_mods).ok()?;
        trocas.contains_key(rel).then_some((rel, (origem, destino)))
    }).collect();
    let mut falharam = HashSet::new();
    for (rel, troca) in &trocas {
        if !destinos_de_troca.contains_key(rel.as_path()) {
            falharam.insert(grupo_de_troca(rel, troca));
            s.avisos_de_troca.push((pasta_mods.join(rel), "archive da troca não encontrado ou recusado".into()));
        }
    }
    // O depot abre só depois da sincronização. Se um arquivo falhar, a passagem
    // final repõe os espelhos anteriores do grupo pelos originais da Mods/.
    let mut remapeados = HashMap::new();
    for (rel, troca) in &trocas {
        let grupo = grupo_de_troca(rel, troca);
        if falharam.contains(&grupo) {
            continue;
        }
        let Some(&(origem, destino)) = destinos_de_troca.get(rel.as_path()) else { continue };
        match por(origem, destino, Some(troca)) {
            Ok(via) => { remapeados.insert(rel.as_path(), via); }
            Err(erro) => {
                falharam.insert(grupo);
                s.avisos_de_troca.push((origem.to_path_buf(), erro.to_string()));
            }
        }
    }
    for (origem, destino) in aceitos.iter().zip(alvos) {
        if let Some(manual) = manuais.get(*origem) {
            s.nativos.push((origem.to_path_buf(), manual.clone(), Via::Manual));
            continue;
        }
        let remapeado = origem.strip_prefix(&pasta_mods).ok().and_then(|rel| {
            let troca = trocas.get(rel)?;
            if falharam.contains(&grupo_de_troca(rel, troca)) {
                return None;
            }
            remapeados.get(rel).copied()
        });
        let resultado = match remapeado {
            Some(via) => {
                s.trocas_de_cabelo.insert(origem.to_path_buf(), destino.clone());
                Ok(via)
            }
            None => por(origem, &destino, None),
        };
        match resultado {
            Ok(via) => s.nativos.push((origem.to_path_buf(), destino, via)),
            Err(e) => {
                // O que estava no destino é de outra versão do archive: com ele lá o jogo montaria o conteúdo velho, e o relatório diria
                // que o archive ficou fora.
                let _ = std::fs::remove_file(&destino);
                if let Some(pai) = destino.parent() {
                    let _ = std::fs::remove_dir(pai);
                }
                s.fora.push((origem.to_path_buf(), MotivoDeFora::NaoCopiou(e.to_string())));
            }
        }
    }
    if s.nativos.is_empty() {
        let _ = std::fs::remove_dir(&raiz);
    }
    s
}

/// Grava cada `.json` cujo conteúdo no disco difere, por um temporário oculto ao lado (o glob `*.json` do jogo não o vê) e `rename`. Para no 1º
/// erro.
fn por_jsons(jsons: &[(PathBuf, &str)]) -> std::io::Result<()> {
    for (destino, conteudo) in jsons {
        if std::fs::read(destino).is_ok_and(|d| d == conteudo.as_bytes()) {
            continue;
        }
        let pai = destino.parent().ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidInput, "destino sem pasta"))?;
        std::fs::create_dir_all(pai)?;
        let tmp = temporario(destino);
        std::fs::write(&tmp, conteudo).and_then(|()| std::fs::rename(&tmp, destino)).inspect_err(|_| {
            let _ = std::fs::remove_file(&tmp);
        })?;
    }
    Ok(())
}

/// O sufixo pelo qual o depot mostra o destino: `/BWMS-Mods/<NNNN>/<nome>` em minúsculas. O jogo monta a raiz como `archive/mac/mod`, com a
/// caixa dele, e a pasta do jogo que ele vê pode vir por outro caminho que o da dylib.
pub(crate) fn sufixo_no_depot(destino: &Path) -> String {
    let partes: Vec<String> = destino.components().rev().take(3).map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    partes.iter().rev().fold(String::new(), |mut s, p| {
        s.push('/');
        s.push_str(p);
        s
    })
    .to_lowercase()
}

/// Um archive manual pode estar em uma subpasta de qualquer profundidade. O
/// caminho desde archive/Mac/mod distingue instalações com finais iguais.
pub(super) fn sufixo_no_depot_da_pasta(jogo: &Path, destino: &Path) -> String {
    let nativa = jogo.join(PASTA_NATIVA);
    if destino.starts_with(&nativa) && !destino.starts_with(nativa.join(PASTA_DO_BWMS)) {
        if let Ok(relativo) = destino.strip_prefix(jogo) {
            return format!("/{}", relativo.display()).to_lowercase();
        }
    }
    sufixo_no_depot(destino)
}

/// Os archives de `s` que ficaram fora do jogo, na ordem de carga de `ordem`: os que a sincronização não pôs e os nativos que o jogo não
/// montou (`montado` olha o depot).
pub(crate) fn fora_do_jogo(ordem: &[PathBuf], s: &Sincronia, mut montado: impl FnMut(&Path) -> bool) -> Vec<(PathBuf, MotivoDeFora)> {
    let mut montagem = HashMap::new();
    ordem
        .iter()
        .filter_map(|a| {
            let origem = s.colisoes_de_nome.iter().find(|c| c.identico && c.arquivo == *a).map_or(a, |c| &c.primeiro);
            if let Some((_, m)) = s.fora.iter().find(|(r, _)| r == origem) {
                return Some((a.clone(), m.clone()));
            }
            let (_, destino, _) = s.nativos.iter().find(|(o, _, _)| o == origem)?;
            (!*montagem.entry(destino).or_insert_with(|| montado(destino))).then(|| (a.clone(), MotivoDeFora::JogoNaoMontou))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jogo_de_teste(nome: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("bwms-pasta-nativa-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(p.join("archive/Mac/content")).unwrap();
        p
    }

    /// `RDAR` v12 com o índice em 4096 e `marca` no corpo, para dois archives válidos terem conteúdo diferente.
    fn archive(marca: u8) -> Vec<u8> {
        let mut indice = vec![0u8; 16];
        indice.extend_from_slice(&0u32.to_le_bytes());
        indice.extend_from_slice(&[0u8; 8]);
        let mut b = vec![marca; 4096];
        b[..4].copy_from_slice(b"RDAR");
        b[4..8].copy_from_slice(&12u32.to_le_bytes());
        b[8..16].copy_from_slice(&4096u64.to_le_bytes());
        b[16..20].copy_from_slice(&(indice.len() as u32).to_le_bytes());
        b.extend_from_slice(&indice);
        b
    }

    fn archive_de_penteado(hashes: &[u64]) -> Vec<u8> {
        use bwms_primitives::rdar;
        let mut dados = archive(0);
        for hash in hashes {
            let mut item = [0; rdar::TAMANHO_DO_RECURSO];
            item[..8].copy_from_slice(&hash.to_le_bytes());
            dados.extend_from_slice(&item);
        }
        let tamanho_indice = (dados.len() - 4096) as u32;
        dados[16..20].copy_from_slice(&tamanho_indice.to_le_bytes());
        dados[4112..4116].copy_from_slice(&(hashes.len() as u32).to_le_bytes());
        let crc = bwms_primitives::crc64(&dados[4112..]);
        dados[4104..4112].copy_from_slice(&crc.to_le_bytes());
        dados
    }

    fn escrever(p: &Path, conteudo: &[u8]) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, conteudo).unwrap();
    }

    /// Os archives da pasta nativa como o jogo os ordena: caminho inteiro, `strcmp`.
    fn ordem_do_jogo(jogo: &Path) -> Vec<String> {
        fn andar(d: &Path, v: &mut Vec<PathBuf>) {
            for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
                let p = e.path();
                if p.is_dir() {
                    andar(&p, v);
                } else if p.extension().is_some_and(|x| x == "archive") {
                    v.push(p);
                }
            }
        }
        let mut v = Vec::new();
        andar(&jogo.join(PASTA_NATIVA), &mut v);
        v.sort_by(|a, b| a.as_os_str().as_bytes().cmp(b.as_os_str().as_bytes()));
        v.iter().map(|p| p.strip_prefix(jogo.join(PASTA_NATIVA)).unwrap().to_string_lossy().into_owned()).collect()
    }

    /// Tudo o que há em `BWMS-Mods/`, pasta e link inclusive, relativo a ela, sem seguir link.
    fn conteudo_do_bwms(jogo: &Path) -> Vec<String> {
        fn andar(raiz: &Path, d: &Path, v: &mut Vec<String>) {
            for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
                let p = e.path();
                let rel = p.strip_prefix(raiz).unwrap().to_string_lossy().into_owned();
                if e.file_type().unwrap().is_dir() {
                    v.push(format!("{rel}/"));
                    andar(raiz, &p, v);
                } else {
                    v.push(rel);
                }
            }
        }
        let raiz = jogo.join(PASTA_NATIVA).join(PASTA_DO_BWMS);
        let mut v = Vec::new();
        andar(&raiz, &raiz, &mut v);
        v.sort();
        v
    }

    /// O que está fora de `BWMS-Mods/` e o teste confere que fica: archive solto do usuário, `modlist.txt` e um archive do jogo.
    fn por_arquivos_do_usuario(jogo: &Path) {
        escrever(&jogo.join(PASTA_NATIVA).join("do-usuario.archive"), b"dele");
        escrever(&jogo.join(PASTA_NATIVA).join("modlist.txt"), b"do-usuario.archive\n");
        escrever(&jogo.join("archive/Mac/content/basegame_1.archive"), b"jogo");
    }

    fn arquivos_do_usuario_intactos(jogo: &Path) -> bool {
        std::fs::read(jogo.join(PASTA_NATIVA).join("do-usuario.archive")).is_ok_and(|c| c == b"dele")
            && std::fs::read(jogo.join(PASTA_NATIVA).join("modlist.txt")).is_ok_and(|c| c == b"do-usuario.archive\n")
            && std::fs::read(jogo.join("archive/Mac/content/basegame_1.archive")).is_ok_and(|c| c == b"jogo")
    }

    #[test]
    fn reutiliza_archive_manual_identico_e_mantem_o_json_do_mod() {
        let jogo = jogo_de_teste("archive-manual-identico");
        let fonte = jogo.join("Mods/Colares/roupa.archive");
        let manual = jogo.join(PASTA_NATIVA).join("importados/roupa.archive");
        let dados = archive_de_penteado(&[7, 9]);
        escrever(&fonte, &dados);
        let arquivos = [fonte.clone()];
        let config = ConfigDoJogo {
            xl: jogo.join("Mods/Colares/roupa.xl"),
            destino: PathBuf::from("archive/Mac/mod/BWMS-Mods/xl/Colares.json"),
            conteudo: "{\"factories\":[\"colares.csv\"]}".into(),
            onscreens: Vec::new(),
            factories: vec!["colares.csv".into()],
        };
        let configs = [config];
        let antes = sincronizar(&jogo, &arquivos, &configs);
        let espelho = antes.nativos[0].1.clone();
        assert!(espelho.is_file());
        escrever(&manual, &dados);
        let depois = sincronizar(&jogo, &arquivos, &configs);
        assert_eq!(depois.nativos, [(fonte.clone(), manual.clone(), Via::Manual)]);
        assert!(!espelho.exists());
        assert_eq!(depois.jsons, [jogo.join(&configs[0].destino)]);
        assert_eq!(std::fs::read_to_string(&depois.jsons[0]).unwrap(), configs[0].conteudo);
        assert_eq!(std::fs::read(&fonte).unwrap(), dados);
        assert_eq!(std::fs::read(&manual).unwrap(), dados);
        assert!(fora_do_jogo(&arquivos, &depois, |p| {
            sufixo_no_depot_da_pasta(&jogo, p) == "/archive/mac/mod/importados/roupa.archive"
        }).is_empty());
        std::fs::remove_file(&manual).unwrap();
        let voltou = sincronizar(&jogo, &arquivos, &configs);
        assert_eq!(voltou.nativos[0].1, espelho);
        assert!(espelho.is_file());
        std::fs::remove_dir_all(jogo).unwrap();
    }

    #[test]
    fn preserva_o_espelho_quando_o_manual_mudaria_a_prioridade() {
        let jogo = jogo_de_teste("archive-manual-prioridade");
        let fonte = jogo.join("Mods/A/roupa.archive");
        let outro = jogo.join("Mods/B/outro.archive");
        let manual = jogo.join(PASTA_NATIVA).join("z-manual/roupa.archive");
        let dados = archive_de_penteado(&[7, 9]);
        escrever(&fonte, &dados);
        escrever(&outro, &archive_de_penteado(&[9, 10]));
        escrever(&manual, &dados);
        let arquivos = [fonte.clone(), outro];
        let s = sincronizar(&jogo, &arquivos, &[]);
        assert_ne!(s.nativos[0].2, Via::Manual);
        assert_eq!(ordem_do_jogo(&jogo), ["BWMS-Mods/0001/roupa.archive", "BWMS-Mods/0002/outro.archive", "z-manual/roupa.archive"]);

        let manual_primeiro = jogo.join(PASTA_NATIVA).join("A-manual/roupa.archive");
        std::fs::create_dir_all(manual_primeiro.parent().unwrap()).unwrap();
        std::fs::rename(&manual, &manual_primeiro).unwrap();
        let s = sincronizar(&jogo, &arquivos, &[]);
        assert_eq!(s.nativos[0], (fonte, manual_primeiro, Via::Manual));
        assert_eq!(ordem_do_jogo(&jogo), ["A-manual/roupa.archive", "BWMS-Mods/0002/outro.archive"]);
        std::fs::remove_dir_all(jogo).unwrap();
    }

    #[test]
    fn modlist_ou_outro_conteudo_mantem_a_copia_da_mods() {
        let jogo = jogo_de_teste("archive-manual-versao-e-modlist");
        let fonte = jogo.join("Mods/A/roupa.archive");
        let manual = jogo.join(PASTA_NATIVA).join("roupa.archive");
        let modlist = jogo.join(PASTA_NATIVA).join("modlist.txt");
        let original = archive_de_penteado(&[7, 9]);
        let outro = archive_de_penteado(&[7, 10]);
        escrever(&fonte, &original);
        escrever(&manual, &outro);
        let arquivos = [fonte.clone()];
        let s = sincronizar(&jogo, &arquivos, &[]);
        assert_ne!(s.nativos[0].2, Via::Manual);
        assert_eq!(std::fs::read(&manual).unwrap(), outro);
        escrever(&manual, &original);
        escrever(&modlist, b"roupa.archive\n");
        let s = sincronizar(&jogo, &arquivos, &[]);
        assert_ne!(s.nativos[0].2, Via::Manual);
        assert_eq!(std::fs::read(&modlist).unwrap(), b"roupa.archive\n");
        std::fs::remove_dir_all(jogo).unwrap();
    }

    #[test]
    fn pasta_nativa_redirecionada_conserva_o_diagnostico_manual() {
        let jogo = jogo_de_teste("archives-manuais-raiz-redirecionada");
        let raiz = jogo.join(PASTA_NATIVA);
        let destino = jogo.join("archive-manual");
        let dados = archive_de_penteado(&[7, 9]);
        escrever(&destino.join("roupa.archive"), &dados);
        std::os::unix::fs::symlink(&destino, &raiz).unwrap();
        let manual = raiz.join("roupa.archive");
        assert_eq!(archives_manuais(&jogo), (vec![manual.clone()], false));
        let fonte = jogo.join("Mods/Colares/roupa.archive");
        escrever(&fonte, &dados);
        let s = sincronizar(&jogo, &[fonte], &[]);
        assert_ne!(s.nativos[0].2, Via::Manual);
        assert_eq!(std::fs::read(&manual).unwrap(), dados);
        std::fs::remove_dir_all(jogo).unwrap();
    }

    #[test]
    fn archive_com_penteado_remapeado_nao_reusa_copia_manual_sem_remapeamento() {
        use bwms_primitives::slots_cabelo::{recursos_do_slot, Corpo};
        let jogo = jogo_de_teste("archive-manual-penteado");
        let fonte = jogo.join("Mods/Cabelo/estilo.archive");
        let manual = jogo.join(PASTA_NATIVA).join("estilo.archive");
        let configuracao = jogo.join(bwms_primitives::PASTA_DO_RUNTIME).join(trocas_de_cabelo::ARQUIVO);
        let inicial = recursos_do_slot(Corpo::Feminino, 9).unwrap().0;
        let alvo = recursos_do_slot(Corpo::Feminino, 10).unwrap().0;
        let original = archive_de_penteado(&[inicial]);
        escrever(&fonte, &original);
        escrever(&manual, &original);
        let arquivos = [fonte.clone()];
        assert_eq!(sincronizar(&jogo, &arquivos, &[]).nativos[0].2, Via::Manual);
        escrever(&configuracao, br#"[{"archive":"Cabelo/estilo.archive","corpo":"feminino","origem":10,"destino":11}]"#);
        let s = sincronizar(&jogo, &arquivos, &[]);
        let remapeado = &s.trocas_de_cabelo[&fonte];
        assert_eq!(crate::arquivos_do_jogo::hashes_do_archive(remapeado).unwrap(), [alvo]);
        assert_eq!(std::fs::read(&manual).unwrap(), original);
        std::fs::remove_dir_all(jogo).unwrap();
    }

    #[test]
    fn prefere_o_espelho_remapeado_e_volta_ao_original_sem_alterar_a_origem() {
        use bwms_primitives::slots_cabelo::{recursos_do_slot, Corpo};
        let jogo = jogo_de_teste("troca-cabelo");
        let fonte = jogo.join("Mods/Cabelo/estilo.archive");
        let configuracao = jogo.join(bwms_primitives::PASTA_DO_RUNTIME).join(trocas_de_cabelo::ARQUIVO);
        let tpp = |n: usize| recursos_do_slot(Corpo::Feminino, n - 1).unwrap().0;
        let original = archive_de_penteado(&[tpp(10)]);
        escrever(&fonte, &original);

        let sincronia = || sincronizar(&jogo, std::slice::from_ref(&fonte), &[]);
        let arquivos = |caminho: &Path| crate::arquivos_do_jogo::hashes_do_archive(caminho).unwrap();
        let inicial = sincronia();
        let espelho = inicial.nativos[0].1.clone();
        assert_eq!(arquivos(&espelho), [tpp(10)]);
        let mods = [(super::super::pasta_mods::Caminho::Mods, "Cabelo".into(), vec![fonte.clone()])];
        let opcoes = trocas_de_cabelo::opcoes(&jogo, &mods);
        let opcao = &opcoes[&jogo.join("Mods/Cabelo")];
        escrever(&configuracao, br#"[{"archive":"Outro/estilo.archive","corpo":"feminino","origem":12,"destino":13}]"#);
        assert_eq!(opcao.agendamento().unwrap(), (None, false));
        let antes = std::fs::read(&configuracao).unwrap();
        assert!(opcao.salvar(Some(51)).is_err());
        assert_eq!(std::fs::read(&configuracao).unwrap(), antes);
        opcao.salvar(Some(11)).unwrap();
        assert_eq!(opcao.agendamento().unwrap(), (Some(11), true));
        assert!(trocas_de_cabelo::ler(&jogo).unwrap().contains_key(Path::new("Outro/estilo.archive")));
        assert_eq!(arquivos(&espelho), [tpp(10)], "a escolha só vale depois de sincronizar");
        let aplicado = sincronia();
        assert_eq!(aplicado.trocas_de_cabelo.get(&fonte), Some(&espelho));
        assert_eq!(arquivos(&espelho), [tpp(11)]);
        assert_eq!(std::fs::read(&fonte).unwrap(), original);
        assert_eq!(sincronia().nativos[0].2, Via::Mantido);
        opcao.salvar(None).unwrap();
        assert_eq!(opcao.agendamento().unwrap(), (None, false));
        assert_eq!(trocas_de_cabelo::ler(&jogo).unwrap().len(), 1);
        let restaurado = sincronia();
        assert!(restaurado.trocas_de_cabelo.is_empty());
        assert_eq!(arquivos(&espelho), [tpp(10)]);

        escrever(&configuracao, br#"[{"archive":"Cabelo/estilo.archive","corpo":"feminino","origem":9,"destino":11}]"#);
        let recusado = sincronia();
        assert!(recusado.trocas_de_cabelo.is_empty());
        assert_eq!(recusado.avisos_de_troca[0].0, fonte);
        assert!(recusado.fora.is_empty());
        assert_eq!(arquivos(&espelho), [tpp(10)]);

        escrever(&configuracao, br#"[{"archive":"../fora.archive","corpo":"feminino","origem":10,"destino":11}]"#);
        assert!(sincronia().configuracao_de_troca_invalida.is_some());
        assert_eq!(std::fs::read(espelho).unwrap(), original);
        std::fs::remove_dir_all(jogo).unwrap();
    }

    #[test]
    fn troca_de_penteado_reverte_o_conjunto_se_um_archive_falhar() {
        use bwms_primitives::slots_cabelo::{recursos_do_slot, Corpo};
        use super::super::pasta_mods::Caminho;

        let jogo = jogo_de_teste("troca-cabelo-conjunto");
        let terceira = jogo.join("Mods/Cabelo/01-terceira.archive");
        let primeira = jogo.join("Mods/Cabelo/02-primeira.archive");
        let independente = jogo.join("Mods/Outro/outro.archive");
        let (tpp10, fpp10) = recursos_do_slot(Corpo::Feminino, 9).unwrap();
        let (tpp11, fpp11) = recursos_do_slot(Corpo::Feminino, 10).unwrap();
        let (tpp12, _) = recursos_do_slot(Corpo::Feminino, 11).unwrap();
        escrever(&terceira, &archive_de_penteado(&[tpp10]));
        escrever(&primeira, &archive_de_penteado(&[fpp10]));
        escrever(&independente, &archive_de_penteado(&[tpp10]));
        let mods = [
            (Caminho::Mods, "Cabelo".into(), vec![terceira.clone(), primeira.clone()]),
            (Caminho::Mods, "Outro".into(), vec![independente.clone()]),
        ];
        let opcoes = trocas_de_cabelo::opcoes(&jogo, &mods);
        opcoes[&jogo.join("Mods/Cabelo")].salvar(Some(11)).unwrap();
        opcoes[&jogo.join("Mods/Outro")].salvar(Some(12)).unwrap();
        let todos = [terceira.clone(), primeira.clone(), independente.clone()];
        let inicial = sincronizar(&jogo, &todos, &[]);
        let hashes = |s: &Sincronia, arquivo: &Path| {
            let espelho = &s.nativos.iter().find(|(origem, _, _)| origem == arquivo).unwrap().1;
            crate::arquivos_do_jogo::hashes_do_archive(espelho).unwrap()
        };
        assert_eq!(hashes(&inicial, &terceira), [tpp11]);
        assert_eq!(hashes(&inicial, &primeira), [fpp11]);
        assert_eq!(hashes(&inicial, &independente), [tpp12]);

        let atualizado = archive_de_penteado(&[fpp10, fpp11]);
        escrever(&primeira, &atualizado);
        let recusado = sincronizar(&jogo, &todos, &[]);
        assert!(recusado.fora.is_empty(), "{:?}", recusado.fora);
        assert_eq!(hashes(&recusado, &terceira), [tpp10]);
        let mut fpp = hashes(&recusado, &primeira);
        fpp.sort_unstable();
        let mut ambos = [fpp10, fpp11];
        ambos.sort_unstable();
        assert_eq!(fpp, ambos);
        assert_eq!(hashes(&recusado, &independente), [tpp12]);
        assert_eq!(recusado.trocas_de_cabelo.len(), 1);
        assert!(recusado.avisos_de_troca.iter().any(|(arquivo, _)| arquivo == &primeira));
        assert_eq!(std::fs::read(&primeira).unwrap(), atualizado);
        assert_eq!(std::fs::read(&terceira).unwrap(), archive_de_penteado(&[tpp10]));

        let ausente = sincronizar(&jogo, &[terceira.clone(), independente.clone()], &[]);
        assert_eq!(hashes(&ausente, &terceira), [tpp10]);
        assert_eq!(hashes(&ausente, &independente), [tpp12]);
        assert_eq!(ausente.trocas_de_cabelo.len(), 1);
        assert!(ausente.avisos_de_troca.iter().any(|(arquivo, _)| arquivo == &primeira));
        std::fs::remove_dir_all(jogo).unwrap();
    }

    /// Ordem de carga preservada pelo nome, nome do arquivo intacto, conteúdo igual ao da `Mods/`; inválido e nome repetido ficam fora.
    #[test]
    fn poe_na_pasta_nativa_na_ordem_de_carga() {
        let jogo = jogo_de_teste("ordem");
        let mods = jogo.join("Mods");
        let (z, a, ruim, repetido) = (mods.join("Z mod/z.archive"), mods.join("A mod/archive/pc/mod/a.archive"), mods.join("B/ruim.archive"), mods.join("C/a.archive"));
        escrever(&z, &archive(1));
        escrever(&a, &archive(2));
        escrever(&ruim, b"nao e archive");
        escrever(&repetido, &archive(3));
        // A ordem de carga da `Mods/` (`pasta_mods::archives`) é a que chega aqui, não a alfabética do nome.
        let s = sincronizar(&jogo, &[z.clone(), a.clone(), ruim.clone(), repetido.clone()], &[]);
        assert_eq!(s.recusados, [(ruim, Recusa::Invalido), (repetido, Recusa::NomeRepetido)]);
        assert!(s.fora.is_empty(), "{:?}", s.fora);
        assert_eq!(ordem_do_jogo(&jogo), ["BWMS-Mods/0001/z.archive", "BWMS-Mods/0002/a.archive"]);
        // O `temp_dir` do macOS é APFS: o caminho do `clonefile` é o exercitado.
        assert!(s.nativos.iter().all(|(_, _, v)| *v == Via::Clone), "{:?}", s.nativos);
        assert_eq!(std::fs::read(jogo.join(PASTA_NATIVA).join("BWMS-Mods/0002/a.archive")).unwrap(), archive(2));
        // A 2ª abertura sem mudança só confere.
        let s = sincronizar(&jogo, &[z.clone(), a.clone()], &[]);
        assert!(s.nativos.iter().all(|(_, _, v)| *v == Via::Mantido), "{:?}", s.nativos);
        assert_eq!(s.removidos, 0);
        let _ = std::fs::remove_dir_all(&jogo);
    }

    /// Sem lista nenhuma do que foi posto, os clones de uma abertura anterior que não batem com a `Mods/` atual saem (o defeito do boot de
    /// 2026-10-23: a lista sumiu e os clones ficaram montados pelo jogo); o que está fora de `BWMS-Mods/` fica.
    #[test]
    fn sem_lista_os_clones_orfaos_saem() {
        let jogo = jogo_de_teste("orfaos");
        por_arquivos_do_usuario(&jogo);
        let bwms = jogo.join(PASTA_NATIVA).join(PASTA_DO_BWMS);
        escrever(&bwms.join("0001/velho.archive"), &archive(7));
        escrever(&bwms.join("0002/a.archive"), &archive(8));
        escrever(&bwms.join("0003/c.archive"), &archive(9));
        let a = jogo.join("Mods/A/a.archive");
        escrever(&a, &archive(1));
        let s = sincronizar(&jogo, &[a.clone()], &[]);
        assert_eq!(s.removidos, 3);
        assert_eq!(conteudo_do_bwms(&jogo), ["0001/", "0001/a.archive"]);
        assert_eq!(std::fs::read(bwms.join("0001/a.archive")).unwrap(), archive(1));
        assert!(arquivos_do_usuario_intactos(&jogo));
        let _ = std::fs::remove_dir_all(&jogo);
    }

    #[test]
    fn mesmo_archive_em_dois_mods_monta_uma_copia_sem_recusa() {
        let jogo = jogo_de_teste("mesmo-archive-em-dois-mods");
        let a = jogo.join("Mods/Primeiro/EquipmentEx.archive");
        let b = jogo.join("Mods/Segundo/EquipmentEx.archive");
        let c = jogo.join("Mods/Terceiro/EquipmentEx.archive");
        let bytes = archive(7);
        escrever(&a, &bytes);
        escrever(&b, &bytes);
        escrever(&c, &archive(8));
        let sincronizados = sincronizar(&jogo, &[a.clone(), b.clone()], &[]);
        assert_eq!(sincronizados.nativos.len(), 1);
        assert_eq!(sincronizados.nativos[0].0, a);
        assert!(sincronizados.recusados.is_empty(), "{:?}", sincronizados.recusados);
        assert_eq!(std::fs::read(&b).unwrap(), bytes);
        let s = sincronizar(&jogo, &[a.clone(), b.clone(), c.clone()], &[]);
        assert_eq!(s.recusados, [(c.clone(), Recusa::NomeRepetido)]);
        assert_eq!(s.colisoes_de_nome, [
            ColisaoDeNome { arquivo: b.clone(), primeiro: a.clone(), identico: true },
            ColisaoDeNome { arquivo: c.clone(), primeiro: a.clone(), identico: false },
        ]);
        let mut consultas = 0;
        assert_eq!(fora_do_jogo(&[a.clone(), b.clone(), c], &s, |_| {
            consultas += 1;
            false
        }), [(a, MotivoDeFora::JogoNaoMontou), (b, MotivoDeFora::JogoNaoMontou)]);
        assert_eq!(consultas, 1);
        let _ = std::fs::remove_dir_all(&jogo);
    }

    /// `Mods/` esvaziada (ou ausente: `pasta_mods::preparar_no_boot` chama com a lista vazia): `BWMS-Mods/` fica vazia e some.
    #[test]
    fn mods_vazia_tira_a_pasta_do_bwms() {
        let jogo = jogo_de_teste("vazia");
        por_arquivos_do_usuario(&jogo);
        let (a, b) = (jogo.join("Mods/A/a.archive"), jogo.join("Mods/B/b.archive"));
        escrever(&a, &archive(1));
        escrever(&b, &archive(2));
        assert_eq!(sincronizar(&jogo, &[a, b], &[]).nativos.len(), 2);
        let s = sincronizar(&jogo, &[], &[]);
        assert_eq!((s.removidos, s.nativos.len(), s.fora.len()), (2, 0, 0));
        assert!(std::fs::symlink_metadata(jogo.join(PASTA_NATIVA).join(PASTA_DO_BWMS)).is_err());
        assert!(arquivos_do_usuario_intactos(&jogo));
        assert_eq!(ordem_do_jogo(&jogo), ["do-usuario.archive"]);
        let _ = std::fs::remove_dir_all(&jogo);
    }

    /// Arquivo que não é destino de archive atual sai, qualquer que seja o nome: texto, `.DS_Store`, temporário largado, archive numa pasta
    /// que o BWMS não usa, pasta no lugar de um destino e arquivo diferente no destino (trocado pelo clone).
    #[test]
    fn arquivo_estranho_dentro_da_pasta_do_bwms_sai() {
        let jogo = jogo_de_teste("estranho");
        por_arquivos_do_usuario(&jogo);
        let bwms = jogo.join(PASTA_NATIVA).join(PASTA_DO_BWMS);
        escrever(&bwms.join("leia.txt"), b"x");
        escrever(&bwms.join("0001/.DS_Store"), b"x");
        escrever(&bwms.join("0001/.a.archive.bwms-tmp"), b"x");
        escrever(&bwms.join("outra/sub/a.archive"), &archive(5));
        escrever(&bwms.join("0001/a.archive/dentro.archive"), &archive(6));
        escrever(&bwms.join("0002/b.archive"), b"alheio");
        let (a, b) = (jogo.join("Mods/A/a.archive"), jogo.join("Mods/B/b.archive"));
        escrever(&a, &archive(1));
        escrever(&b, &archive(2));
        let s = sincronizar(&jogo, &[a, b], &[]);
        assert_eq!(s.removidos, 5);
        assert!(s.fora.is_empty(), "{:?}", s.fora);
        assert_eq!(conteudo_do_bwms(&jogo), ["0001/", "0001/a.archive", "0002/", "0002/b.archive"]);
        assert_eq!(std::fs::read(bwms.join("0001/a.archive")).unwrap(), archive(1));
        assert_eq!(std::fs::read(bwms.join("0002/b.archive")).unwrap(), archive(2));
        assert!(arquivos_do_usuario_intactos(&jogo));
        let _ = std::fs::remove_dir_all(&jogo);
    }

    /// Link dentro de `BWMS-Mods/` sai sem ser seguido: o alvo (arquivo ou pasta, fora dela) fica inteiro, link no lugar de um destino vira o
    /// clone, link quebrado sai. `BWMS-Mods` que é ela mesma um link sai pelo link e vira pasta.
    #[test]
    fn link_simbolico_nao_e_seguido() {
        use std::os::unix::fs::symlink;
        let jogo = jogo_de_teste("link");
        let fora = jogo.join("fora");
        escrever(&fora.join("vitima.archive"), &archive(7));
        escrever(&fora.join("sub/outra.archive"), &archive(8));
        let bwms = jogo.join(PASTA_NATIVA).join(PASTA_DO_BWMS);
        std::fs::create_dir_all(bwms.join("0001")).unwrap();
        symlink(fora.join("vitima.archive"), bwms.join("0001/a.archive")).unwrap();
        symlink(&fora, bwms.join("pasta-link")).unwrap();
        symlink(jogo.join("nao-existe.archive"), bwms.join("quebrado.archive")).unwrap();
        let a = jogo.join("Mods/A/a.archive");
        escrever(&a, &archive(1));
        let s = sincronizar(&jogo, &[a.clone()], &[]);
        assert_eq!(s.removidos, 3);
        assert_eq!(conteudo_do_bwms(&jogo), ["0001/", "0001/a.archive"]);
        assert!(std::fs::symlink_metadata(bwms.join("0001/a.archive")).unwrap().file_type().is_file());
        assert_eq!(std::fs::read(bwms.join("0001/a.archive")).unwrap(), archive(1));
        assert_eq!(std::fs::read(fora.join("vitima.archive")).unwrap(), archive(7));
        assert_eq!(std::fs::read(fora.join("sub/outra.archive")).unwrap(), archive(8));

        // A própria `BWMS-Mods` como link para outra pasta.
        let outra = jogo.join("outra-pasta");
        escrever(&outra.join("0001/a.archive"), &archive(9));
        std::fs::remove_dir_all(&bwms).unwrap();
        symlink(&outra, &bwms).unwrap();
        let s = sincronizar(&jogo, &[a], &[]);
        assert_eq!(s.removidos, 1);
        assert!(std::fs::symlink_metadata(&bwms).unwrap().is_dir());
        assert_eq!(std::fs::read(bwms.join("0001/a.archive")).unwrap(), archive(1));
        assert_eq!(std::fs::read(outra.join("0001/a.archive")).unwrap(), archive(9));
        let _ = std::fs::remove_dir_all(&jogo);
    }

    /// Archive trocado na `Mods/` (tamanho ou data) é posto de novo; a posição muda quando entra um mod antes dele.
    #[test]
    fn troca_o_que_mudou_e_renumera() {
        let jogo = jogo_de_teste("troca");
        let mods = jogo.join("Mods");
        let b = mods.join("B/b.archive");
        escrever(&b, &archive(1));
        sincronizar(&jogo, &[b.clone()], &[]);
        let mut novo = archive(9);
        novo.extend_from_slice(b"mais");
        escrever(&b, &novo);
        let a = mods.join("A/a.archive");
        escrever(&a, &archive(2));
        let s = sincronizar(&jogo, &[a.clone(), b.clone()], &[]);
        assert_eq!(s.removidos, 1);
        assert_eq!(ordem_do_jogo(&jogo), ["BWMS-Mods/0001/a.archive", "BWMS-Mods/0002/b.archive"]);
        assert_eq!(std::fs::read(jogo.join(PASTA_NATIVA).join("BWMS-Mods/0002/b.archive")).unwrap(), novo);
        let s = sincronizar(&jogo, &[a, b], &[]);
        assert!(s.nativos.iter().all(|(_, _, v)| *v == Via::Mantido));
        let _ = std::fs::remove_dir_all(&jogo);
    }

    #[test]
    fn ctime_distinto_so_mantem_penteado_quando_todos_os_bytes_conferem() {
        use bwms_primitives::slots_cabelo::{recursos_do_slot, Corpo};
        let jogo = jogo_de_teste("ctime-penteado");
        let origem = jogo.join("Mods/A/a.archive");
        let espelho = jogo.join("espelho.archive");
        let mut dados = archive_de_penteado(&[recursos_do_slot(Corpo::Feminino, 9).unwrap().0]);
        dados.extend_from_slice(&[1, 2, 3]);
        escrever(&origem, &dados);
        escrever(&jogo.join(bwms_primitives::PASTA_DO_RUNTIME).join(trocas_de_cabelo::ARQUIVO),
            br#"[{"archive":"A/a.archive","corpo":"feminino","origem":10,"destino":11}]"#);
        let trocas = trocas_de_cabelo::ler(&jogo).unwrap();
        let troca = &trocas[Path::new("A/a.archive")];
        let data = std::fs::metadata(&origem).unwrap().modified().unwrap();
        let divergir_ctime = || {
            let (mut marca, n) = marca_da_copia(&std::fs::metadata(&origem).unwrap(), Some(troca));
            marca[16] ^= 1;
            marcar_geracao(&std::fs::File::open(&espelho).unwrap(), &marca[..n]);
            assert_eq!(marca_do_espelho(&espelho).unwrap(), (marca, n));
        };
        por(&origem, &espelho, Some(troca)).unwrap();
        divergir_ctime();
        assert_eq!(por(&origem, &espelho, Some(troca)).unwrap(), Via::Mantido);
        assert_eq!(marca_do_espelho(&espelho).unwrap(), marca_da_copia(&std::fs::metadata(&origem).unwrap(), Some(troca)));

        for i in [128, dados.len() - 1] {
            dados[i] ^= 1;
            escrever(&origem, &dados);
            std::fs::File::options().write(true).open(&origem).unwrap().set_modified(data).unwrap();
            divergir_ctime();
            assert_ne!(por(&origem, &espelho, Some(troca)).unwrap(), Via::Mantido);
            assert_eq!(std::fs::read(&espelho).unwrap()[i], dados[i]);
        }
        assert_eq!(std::fs::read(&origem).unwrap(), dados);
        std::fs::remove_dir_all(jogo).unwrap();
    }

    #[test]
    fn durante_a_copia_so_aceita_o_mesmo_arquivo_com_conteudo_identico() {
        let jogo = jogo_de_teste("ctime-clone");
        let origem = jogo.join("a.archive");
        let copia = jogo.join("b.archive");
        escrever(&origem, &archive(1));
        escrever(&copia, &archive(1));
        let antes = std::fs::metadata(&origem).unwrap();
        let testar = || conferir_origem_da_copia(&origem, &copia, &antes, &std::fs::metadata(&origem).unwrap());
        assert!(testar().is_ok());
        escrever(&copia, &archive(2));
        assert!(testar().is_err());
        std::fs::File::options().write(true).open(&copia).unwrap().set_modified(antes.modified().unwrap()).unwrap();
        std::fs::rename(&copia, &origem).unwrap();
        escrever(&copia, &archive(2));
        assert!(testar().is_err());
        std::fs::remove_dir_all(jogo).unwrap();
    }

    #[test]
    fn atualiza_archive_de_mesmo_tamanho_e_data() {
        let jogo = jogo_de_teste("mesmo-tamanho-e-data");
        por_arquivos_do_usuario(&jogo);
        let origem = jogo.join("Mods/A/a.archive");
        let preparado = jogo.join("Mods/A/a.tmp");
        let espelho = jogo.join(PASTA_NATIVA).join("BWMS-Mods/0001/a.archive");
        let data = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
        let gravar = |caminho: &Path, marca| {
            escrever(caminho, &archive(marca));
            std::fs::File::options().write(true).open(caminho).unwrap().set_modified(data).unwrap();
        };
        gravar(&origem, 1);
        gravar(&preparado, 2);
        gravar(&espelho, 9);
        let primeira = sincronizar(&jogo, std::slice::from_ref(&origem), &[]);
        assert_eq!(primeira.nativos[0].2, Via::Clone);
        assert_eq!(std::fs::read(&espelho).unwrap(), archive(1));

        std::fs::rename(preparado, &origem).unwrap();
        let troca = sincronizar(&jogo, std::slice::from_ref(&origem), &[]);
        assert_eq!(troca.nativos[0].2, Via::Clone);
        assert_eq!(std::fs::read(&espelho).unwrap(), archive(2));

        gravar(&origem, 3);
        let regravacao = sincronizar(&jogo, std::slice::from_ref(&origem), &[]);
        assert_eq!(regravacao.nativos[0].2, Via::Clone);
        assert_eq!(std::fs::read(&espelho).unwrap(), archive(3));
        let em_dia = sincronizar(&jogo, &[origem], &[]);
        assert_eq!(em_dia.nativos[0].2, Via::Mantido);
        assert!(arquivos_do_usuario_intactos(&jogo));
        std::fs::remove_dir_all(jogo).unwrap();
    }

    /// Sem `archive/Mac/` tudo fica fora, com o motivo, e nada é criado.
    #[test]
    fn sem_pasta_do_jogo_fica_tudo_fora() {
        let jogo = std::env::temp_dir().join(format!("bwms-pasta-nativa-sem-mac-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&jogo);
        let a = jogo.join("Mods/A/a.archive");
        escrever(&a, &archive(1));
        let s = sincronizar(&jogo, &[a.clone()], &[]);
        assert_eq!(s.fora, [(a, MotivoDeFora::SemPastaDoJogo)]);
        assert!(!jogo.join("archive").exists());
        let _ = std::fs::remove_dir_all(&jogo);
    }

    /// Mais de 9999 archives: todos com 5 dígitos, e a ordem do `strcmp` segue a de carga.
    #[test]
    fn digitos_iguais_para_todos() {
        let nomes: Vec<std::ffi::OsString> = (0..10_000).map(|i| format!("{i}.archive").into()).collect();
        let refs: Vec<&std::ffi::OsStr> = nomes.iter().map(|n| n.as_os_str()).collect();
        let d = destinos(&refs);
        assert_eq!(d[0], Path::new("archive/Mac/mod/BWMS-Mods/00001/0.archive"));
        assert!(d.windows(2).all(|w| w[0].as_os_str().as_bytes() < w[1].as_os_str().as_bytes()));
        assert_eq!(destinos(&refs[..3])[2], Path::new("archive/Mac/mod/BWMS-Mods/0003/2.archive"));
    }

    /// Fora do jogo: os que a sincronização não pôs e os nativos que o jogo não montou, na ordem de carga; o sufixo casa o caminho do depot com
    /// a caixa do jogo.
    #[test]
    fn fora_do_jogo_na_ordem_de_carga() {
        let (a, b, c) = (PathBuf::from("/j/Mods/a.archive"), PathBuf::from("/j/Mods/b.archive"), PathBuf::from("/j/Mods/c.archive"));
        let destino = |n: &str| PathBuf::from(format!("/j/archive/Mac/mod/BWMS-Mods/{n}"));
        let nao_copiou = MotivoDeFora::NaoCopiou("sem espaço".into());
        let s = Sincronia {
            nativos: vec![(a.clone(), destino("0001/a.archive"), Via::Clone), (c.clone(), destino("0002/c.archive"), Via::Mantido)],
            fora: vec![(b.clone(), nao_copiou.clone())],
            ..Sincronia::default()
        };
        let no_depot = ["/Volumes/X/Cyberpunk 2077/archive/mac/mod/bwms-mods/0002/c.archive".to_string()];
        let montado = |d: &Path| no_depot.iter().any(|n| n.to_lowercase().ends_with(&sufixo_no_depot(d)));
        assert_eq!(sufixo_no_depot(&destino("0001/a.archive")), "/bwms-mods/0001/a.archive");
        assert_eq!(fora_do_jogo(&[a.clone(), b.clone(), c.clone()], &s, montado), [(a, MotivoDeFora::JogoNaoMontou), (b, nao_copiou)]);
    }
    fn config(destino: &str, conteudo: &str) -> ConfigDoJogo {
        ConfigDoJogo { xl: PathBuf::from("/j/Mods/x.xl"), destino: PathBuf::from(destino), conteudo: conteudo.into(), onscreens: Vec::new(), factories: Vec::new() }
    }

    /// Os `.json` do plano entram na `BWMS-Mods` junto dos clones, no mesmo espelho: o que o plano não pede mais sai (a pasta da corrente que
    /// esvaziou também), o temporário largado sai, e o mesmo conteúdo não é regravado (mtime igual).
    #[test]
    fn jsons_do_plano_no_mesmo_espelho() {
        let jogo = jogo_de_teste("jsons");
        por_arquivos_do_usuario(&jogo);
        let a = jogo.join("Mods/A/a.archive");
        escrever(&a, &archive(1));
        let raso = config("archive/Mac/mod/BWMS-Mods/xl/0002-b.archive.json", "{\"localization\": 2}\n");
        let fundo = config("archive/Mac/mod/BWMS-Mods/xl/xl/0001-a.archive.json", "{\"localization\": 1}\n");
        escrever(&jogo.join("archive/Mac/mod/BWMS-Mods/xl/.0002-b.archive.json.bwms-tmp"), b"largado");
        let s = sincronizar(&jogo, &[a.clone()], &[raso.clone(), fundo.clone()]);
        assert_eq!((s.jsons.len(), s.json_falhou.clone()), (2, None));
        assert_eq!(s.removidos, 1);
        assert_eq!(conteudo_do_bwms(&jogo), ["0001/", "0001/a.archive", "xl/", "xl/0002-b.archive.json", "xl/xl/", "xl/xl/0001-a.archive.json"]);
        assert_eq!(std::fs::read_to_string(jogo.join(&fundo.destino)).unwrap(), fundo.conteudo);
        let antes = std::fs::metadata(jogo.join(&raso.destino)).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        sincronizar(&jogo, &[a.clone()], &[raso.clone(), fundo.clone()]);
        assert_eq!(std::fs::metadata(jogo.join(&raso.destino)).unwrap().modified().unwrap(), antes);
        // O `.xl` saiu da `Mods/`: o `.json` dele sai, e a corrente encolhe.
        let s = sincronizar(&jogo, &[a], &[raso]);
        assert_eq!(s.removidos, 1);
        assert_eq!(conteudo_do_bwms(&jogo), ["0001/", "0001/a.archive", "xl/", "xl/0002-b.archive.json"]);
        assert!(arquivos_do_usuario_intactos(&jogo));
        let _ = std::fs::remove_dir_all(&jogo);
    }

    /// Um `.json` que não grava tira os outros: o BWMS aplica a seção de todos (`xl_no_jogo::no_disco`), e um `.json` sobrando seria a mesma
    /// seção aplicada duas vezes. Sem `archive/Mac/`, nenhum `.json` é posto.
    #[test]
    fn json_que_falha_tira_todos() {
        let jogo = jogo_de_teste("json-falha");
        let ok = config("archive/Mac/mod/BWMS-Mods/xl/0002-b.archive.json", "{}\n");
        // Byte nulo no nome: a gravação do 2º falha depois de o 1º estar no disco.
        let ruim = config("archive/Mac/mod/BWMS-Mods/xl/xl/0001-a\0.archive.json", "{}\n");
        let s = sincronizar(&jogo, &[], &[ok.clone(), ruim.clone()]);
        assert!(s.json_falhou.is_some(), "{s:?}");
        assert!(s.jsons.is_empty());
        assert!(!jogo.join(&ok.destino).exists() && !jogo.join(&ruim.destino).exists());
        let _ = std::fs::remove_dir_all(&jogo);
        let sem_mac = std::env::temp_dir().join(format!("bwms-pasta-nativa-json-sem-mac-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&sem_mac);
        let s = sincronizar(&sem_mac, &[], &[ok]);
        assert!(s.jsons.is_empty() && s.json_falhou.is_none());
        assert!(!sem_mac.join("archive").exists());
        let _ = std::fs::remove_dir_all(&sem_mac);
    }
}
