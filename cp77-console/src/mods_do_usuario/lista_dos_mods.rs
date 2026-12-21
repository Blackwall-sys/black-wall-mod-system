//! A lista da `Mods/`, do mod.io e dos avisos de instalações manuais, pronta para quem a desenha a
//! cada quadro: o selo do canto lê só a contagem (`contagem`, contadores atômicos) e a aba Mods do terminal lê a lista com os textos já
//! montados (`com_a_lista`). Quem muda o que se sabe dos mods (`pasta_mods::publicar`: abertura, carga dos archives, conflitos, seção de
//! scripts ou de recursos) monta a lista nova fora da trava (`montar`) e só a troca dentro dela (`publicar`): o quadro não varre pasta, não
//! lê arquivo e não formata texto de mod.

use super::mod_io::ModsDoModIo;
use super::pasta_mods::{Caminho, Conflito, EstadosDosMods};
use super::plugins::EstadoDePlugin;
use super::ModStatus;
use super::TraducoesDosMotivos;
use crate::localizacao::IdiomaDaInterface;
use std::cmp::Reverse;
use std::collections::BTreeSet;
use std::ffi::{c_char, c_void, CString};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

pub(crate) const MODS_POR_PAGINA: usize = 40;
pub(crate) const ORIGENS: [Caminho; 4] = [Caminho::Mods, Caminho::ModIo, Caminho::Manual, Caminho::Plugin];

/// Ordens prontas para a aba paginar sem ordenar nem consultar o disco por quadro.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Grupo {
    pub(crate) titulo: String,
    pub(crate) vazio: &'static str,
    pub(crate) indices: Vec<usize>,
    qtd_problemas: usize,
}

impl Grupo {
    const fn vazio() -> Self {
        Grupo { titulo: String::new(), vazio: "", indices: Vec::new(), qtd_problemas: 0 }
    }

    pub(crate) fn indices_da_visao(&self, so_problemas: bool) -> &[usize] {
        if so_problemas { &self.indices[..self.qtd_problemas] } else { &self.indices }
    }

    fn traduzir(&mut self, caminho: Caminho, n: usize, idioma: IdiomaDaInterface) {
        let (pasta, vazio) = match caminho {
            Caminho::Mods => (
                idioma.texto("Mods/ (pasta ao lado do jogo)", "Mods/ (folder next to the game)", "Mods/（游戏旁的文件夹）"),
                idioma.texto("Nenhum mod na pasta Mods/.", "No mods in the Mods/ folder.", "Mods/ 文件夹中没有模组。"),
            ),
            Caminho::ModIo => (
                idioma.texto("mod.io (menu Mods do jogo)", "mod.io (in-game Mods menu)", "mod.io（游戏内的模组菜单）"),
                idioma.texto("Nenhum mod do mod.io instalado.", "No mod.io mods installed.", "未安装 mod.io 模组。"),
            ),
            Caminho::Manual => (
                idioma.texto("Instalações manuais", "Manual installations", "手动安装"),
                "",
            ),
            Caminho::Plugin => (idioma.texto("Plugins nativos", "Native plugins", "原生插件"), ""),
        };
        self.titulo = match idioma {
            IdiomaDaInterface::Portugues | IdiomaDaInterface::Ingles => format!("{pasta}: {n} mod(s)"),
            IdiomaDaInterface::ChinesSimplificado => format!("{pasta}：{n} 个模组"),
        };
        self.vazio = vazio;
    }
}

/// A lista, coluna por coluna (índice `i` = um mod; primeiro os da `Mods/` na ordem de carga, depois os do mod.io na ordem do jogo).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ListaDosMods {
    pub(crate) caminhos: Vec<Caminho>,
    pub(crate) luzes: Vec<ModStatus>,
    pub(crate) nomes: Vec<String>,
    pub(crate) pastas: Vec<PathBuf>,
    pub(crate) setas: Vec<[String; 2]>,
    /// Motivos e detalhes do mod, uma linha por entrada.
    pub(crate) motivos: Vec<String>,
    traducoes: TraducoesDosMotivos,
    pub(crate) avisos_de_dependencia: Vec<String>,
    pub(crate) opcoes_cabelo: std::collections::BTreeMap<PathBuf, super::trocas_de_cabelo::OpcaoDeTroca>,
    /// Na ordem de ORIGENS.
    pub(crate) grupos: [Grupo; ORIGENS.len()],
    recentes: Vec<usize>,
    recentes_com_problema: Vec<usize>,
    /// Uma linha por conflito: quem vence quem, com o caminho de cada um.
    pub(crate) conflitos: Vec<String>,
    /// Por luz, `[ok, aviso, erro, inativo]`, nas origens exibidas pela aba.
    pub(crate) contagem: [usize; 4],
    /// Cada publicação troca a lista e o topo é traduzido quando a aba o usa.
    cabecalho_de: Option<IdiomaDaInterface>,
    pub(crate) cabecalho: String,
    /// As partes coloridas da contagem, as mesmas do selo: `*n` por luz com algum mod, ou `0` cinza sem nenhum.
    pub(crate) partes: Vec<(ModStatus, String)>,
}

impl ListaDosMods {
    pub(crate) const fn vazia() -> Self {
        ListaDosMods {
            caminhos: Vec::new(),
            luzes: Vec::new(),
            nomes: Vec::new(),
            pastas: Vec::new(),
            setas: Vec::new(),
            motivos: Vec::new(),
            traducoes: TraducoesDosMotivos::new(),
            avisos_de_dependencia: Vec::new(),
            opcoes_cabelo: std::collections::BTreeMap::new(),
            grupos: [const { Grupo::vazio() }; ORIGENS.len()],
            recentes: Vec::new(),
            recentes_com_problema: Vec::new(),
            conflitos: Vec::new(),
            contagem: [0; 4],
            cabecalho_de: None,
            cabecalho: String::new(),
            partes: Vec::new(),
        }
    }

    pub(crate) fn indices_mais_novos(&self, so_problemas: bool) -> &[usize] {
        if so_problemas { &self.recentes_com_problema } else { &self.recentes }
    }

    pub(super) fn acrescentar_avisos_de_dependencia(&mut self, avisos: Vec<super::MotivoLocalizado>) {
        for aviso in avisos {
            self.avisos_de_dependencia.push(aviso.original.clone());
            self.traducoes.insert(aviso.original, aviso.interface);
        }
    }

    pub(crate) fn motivo_no_idioma<'a>(&'a self, motivo: &'a str, idioma: IdiomaDaInterface) -> &'a str {
        self.traducoes.get(motivo).map_or(motivo, |[pt, en, zh]| idioma.texto(pt, en, zh))
    }

    pub(crate) fn preparar_cabecalho(&mut self, idioma: IdiomaDaInterface) {
        if self.cabecalho_de == Some(idioma) {
            return;
        }
        let [n_mods, n_modio, n_manuais, n_plugins] = self.grupos.each_ref().map(|g| g.indices.len());
        let total: usize = self.contagem.iter().sum();
        let prefixo = idioma.texto("Mods no jogo:", "Mods in game:", "游戏中的模组：");
        let rotulo_plugins = idioma.texto("plugins", "plugins", "插件");
        let manuais = if n_manuais == 0 {
            String::new()
        } else {
            let rotulo = idioma.texto("manuais", "manual", "手动");
            format!(", {rotulo} {n_manuais}")
        };
        self.cabecalho = format!("{prefixo} {total} (Mods/ {n_mods}, mod.io {n_modio}, {rotulo_plugins} {n_plugins}{manuais})");
        for (g, caminho) in self.grupos.iter_mut().zip(ORIGENS) {
            g.traduzir(caminho, g.indices.len(), idioma);
        }
        self.partes.clear();
        if total == 0 {
            self.partes.push((ModStatus::Inactive, "0".into()));
        } else {
            for (luz, n) in [ModStatus::Ok, ModStatus::Warning, ModStatus::Error, ModStatus::Inactive].into_iter().zip(self.contagem) {
                if n > 0 {
                    self.partes.push((luz, format!("*{n}")));
                }
            }
        }
        self.cabecalho_de = Some(idioma);
    }
}

/// `s` com o que a fonte do terminal (Latin-1) não desenha trocado pelo equivalente: travessão e seta dos textos do relatório. O resto fora do
/// Latin-1 sai `?`, como em todo texto do terminal.
fn para_o_terminal(s: &str) -> String {
    s.replace('—', "-").replace('→', "->").replace('×', "x")
}

/// Ordem de exibição: o que pede ação primeiro (vermelho, amarelo), depois o que está fora do jogo (cinza), depois o verde; empate na ordem
/// de carga.
fn ordem_de_exibicao(l: ModStatus) -> u8 {
    match l {
        ModStatus::Error => 0,
        ModStatus::Warning => 1,
        ModStatus::Inactive => 2,
        ModStatus::Ok => 3,
    }
}

fn tem_problema(luz: ModStatus) -> bool {
    matches!(luz, ModStatus::Error | ModStatus::Warning)
}

/// A data em que a entrada chegou ao diretório, mesmo quando uma cópia preserva a data de criação original.
fn adicionado_ao_diretorio(caminho: &Path) -> Option<SystemTime> {
    const ADDEDTIME: u32 = 0x1000_0000;
    const RETURNED_ATTRS: u32 = 0x8000_0000;
    const FSOPT_NOFOLLOW: usize = 1;
    #[repr(C)]
    struct AttrList {
        bitmap_count: u16,
        reserved: u16,
        common_attr: u32,
        other_attrs: [u32; 4],
    }
    extern "C" {
        fn getattrlist(path: *const c_char, attrs: *mut AttrList, buffer: *mut c_void, size: usize, options: usize) -> i32;
    }
    let caminho = CString::new(caminho.as_os_str().as_bytes()).ok()?;
    let mut atributos = AttrList { bitmap_count: 5, reserved: 0, common_attr: RETURNED_ATTRS | ADDEDTIME, other_attrs: [0; 4] };
    // Darwin empacota o tamanho (4 B), os atributos devolvidos (20 B) e o timespec (16 B).
    let mut dados = [0u8; 40];
    let estado = unsafe { getattrlist(caminho.as_ptr(), &mut atributos, dados.as_mut_ptr().cast(), dados.len(), FSOPT_NOFOLLOW) };
    if estado != 0 || u32::from_ne_bytes(dados[..4].try_into().ok()?) != dados.len() as u32
        || u32::from_ne_bytes(dados[4..8].try_into().ok()?) & ADDEDTIME == 0
    {
        return None;
    }
    let segundos = i64::from_ne_bytes(dados[24..32].try_into().ok()?);
    let nanos = i64::from_ne_bytes(dados[32..40].try_into().ok()?);
    if segundos <= 0 || !(0..1_000_000_000).contains(&nanos) {
        return None;
    }
    SystemTime::UNIX_EPOCH.checked_add(Duration::new(segundos as u64, nanos as u32))
}

/// Um resumo por instalação citada pelo SCC. O relatório mantém os
/// diagnósticos individuais e a aba conserva os demais motivos.
fn motivos_do_mod(
    texto: &str,
    jogo: &Path,
    pasta: &Path,
    limpar: &impl Fn(&str) -> String,
    traducoes: &mut TraducoesDosMotivos,
) -> String {
    let mut conflitos = BTreeSet::new();
    let mut outros = Vec::new();
    for linha in texto.lines() {
        if let Some(raiz) = crate::scripts::compilacao_no_lancamento::raiz_em_redefinicao(jogo, linha) {
            conflitos.insert(raiz);
        } else {
            outros.push(limpar(linha));
        }
    }
    let relativa = pasta.strip_prefix(jogo).ok();
    let mut linhas = Vec::with_capacity(conflitos.len() + outros.len());
    for raiz in conflitos {
        let motivo = if relativa == Some(raiz.as_path()) {
            super::MotivoLocalizado::bilingue([
                "Redefinições de tipos dentro desta instalação.".into(),
                "Type redefinitions within this installation.".into(),
                "此安装中的类型重复定义。".into(),
            ])
        } else {
            let nome = raiz.display();
            super::MotivoLocalizado::bilingue([
                format!("Conflito de scripts com {nome} por redefinição de tipos."),
                format!("Script conflict with {nome} due to type redefinitions."),
                format!("与 {nome} 的脚本冲突：类型重复定义。"),
            ])
        };
        let original = limpar(&motivo.original);
        traducoes.insert(original.clone(), motivo.interface.each_ref().map(|linha| limpar(linha)));
        linhas.push(original);
    }
    linhas.extend(outros);
    linhas.join("\n")
}

/// A lista com a luz de cada mod da `Mods/` e os avisos de instalações manuais (`luzes`),
/// os do mod.io (`modio`, com as perdas de conflito já marcadas) e os conflitos.
pub(crate) fn montar(raiz_mods: Option<&Path>, luzes: &EstadosDosMods, modio: &ModsDoModIo, conflitos: &[Conflito], plugins: &[EstadoDePlugin]) -> ListaDosMods {
    let mut l = ListaDosMods::vazia();
    let jogo = raiz_mods.and_then(Path::parent);
    let home = super::mod_io::home();
    let limpo = |s: &str| para_o_terminal(&super::pasta_mods::sem_caminho_da_maquina(s, jogo, home.as_deref()));
    for (original, idiomas) in luzes.traducoes.iter().chain(&modio.traducoes) {
        l.traducoes.insert(limpo(original), idiomas.each_ref().map(|texto| limpo(texto)));
    }
    if let (Some(raiz), Some(jogo)) = (raiz_mods, jogo) {
        for (i, pasta) in luzes.raizes.iter().enumerate() {
            if plugins.iter().any(|plugin| &plugin.caminho == pasta) {
                continue;
            }
            let (caminho, nome) = if let Ok(nome) = pasta.strip_prefix(raiz) {
                (Caminho::Mods, nome)
            } else if let Ok(nome) = pasta.strip_prefix(jogo) {
                #[cfg(feature = "lua")]
                let lua = nome.strip_prefix(crate::mods_lua::PASTA_DOS_MODS_LUA).ok();
                #[cfg(not(feature = "lua"))]
                let lua: Option<&Path> = None;
                if lua.is_none() && !nome.starts_with("r6/scripts") && !nome.starts_with("red4ext/plugins")
                    && !nome.starts_with(super::pasta_nativa::PASTA_NATIVA)
                {
                    continue;
                }
                (Caminho::Manual, lua.unwrap_or(nome))
            } else {
                continue;
            };
            l.caminhos.push(caminho);
            l.luzes.push(luzes.cores[i].into());
            l.nomes.push(para_o_terminal(&nome.display().to_string()));
            l.pastas.push(pasta.clone());
            l.motivos.push(motivos_do_mod(&luzes.motivos[i], jogo, pasta, &limpo, &mut l.traducoes));
        }
    }
    for i in 0..modio.len() {
        l.caminhos.push(Caminho::ModIo);
        l.luzes.push(modio.luzes[i]);
        l.nomes.push(para_o_terminal(&modio.rotulos[i]));
        l.pastas.push(modio.pastas[i].clone());
        l.motivos.push(limpo(&modio.motivos[i]));
    }
    for plugin in plugins {
        l.caminhos.push(Caminho::Plugin);
        let nome = plugin.caminho.file_name().unwrap_or(plugin.caminho.as_os_str()).to_string_lossy();
        l.nomes.push(para_o_terminal(&nome));
        l.pastas.push(plugin.caminho.clone());
        let mut motivos = Vec::new();
        for motivo in &plugin.motivos {
            let original = limpo(&motivo.original);
            l.traducoes.insert(original.clone(), motivo.interface.each_ref().map(|t| limpo(t)));
            motivos.push(original);
        }
        let mut luz = plugin.luz;
        if let Some(i) = luzes.raizes.iter().position(|p| p == &plugin.caminho) {
            let outra = luzes.cores[i].into();
            if ordem_de_exibicao(outra) < ordem_de_exibicao(luz) {
                luz = outra;
            }
            motivos.extend(luzes.motivos[i].lines().map(limpo));
        }
        l.luzes.push(luz);
        l.motivos.push(motivos.join("\n"));
    }
    for luz in &l.luzes {
        l.contagem[*luz as usize] += 1;
    }
    l.setas = (0..l.nomes.len()).map(|i| [format!(">##detalhe-mod-{i}"), format!("v##detalhe-mod-{i}")]).collect();
    l.recentes = (0..l.caminhos.len()).collect();
    l.recentes.sort_by_cached_key(|&i| {
        let pasta = &l.pastas[i];
        let data = adicionado_ao_diretorio(pasta).or_else(|| std::fs::symlink_metadata(pasta).ok()?.created().ok());
        Reverse(data)
    });
    l.recentes_com_problema = l.recentes.iter().copied().filter(|&i| tem_problema(l.luzes[i])).collect();
    for (g, caminho) in ORIGENS.into_iter().enumerate() {
        let mut indices: Vec<usize> = (0..l.caminhos.len()).filter(|&i| l.caminhos[i] == caminho).collect();
        indices.sort_by_key(|&i| ordem_de_exibicao(l.luzes[i]));
        let n = indices.len();
        let qtd_problemas = indices.partition_point(|&i| tem_problema(l.luzes[i]));
        l.grupos[g] = Grupo { indices, qtd_problemas, ..Grupo::vazio() };
        l.grupos[g].traduzir(caminho, n, IdiomaDaInterface::Portugues);
    }
    for c in conflitos {
        let (v, nv, p, np, n) = (&c.vence, c.vence_no.nome(), &c.perde, c.perde_no.nome(), c.recursos);
        let textos = [
            limpo(&format!("{v} ({nv}) vence {p} ({np}): {n} recurso(s) em comum")),
            limpo(&format!("{v} ({nv}) takes priority over {p} ({np}): {n} shared resource(s)")),
            limpo(&format!("{v}（{nv}）优先于 {p}（{np}）：共有 {n} 个资源冲突")),
        ];
        l.conflitos.push(textos[0].clone());
        l.traducoes.insert(textos[0].clone(), textos);
    }
    l
}

#[cfg(not(test))]
mod guardada {
    use super::ListaDosMods;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Mutex, PoisonError};

    static LISTA: Mutex<ListaDosMods> = Mutex::new(ListaDosMods::vazia());
    static CONTAGEM: [AtomicUsize; 4] = [const { AtomicUsize::new(0) }; 4];

    pub(super) fn publicar(l: ListaDosMods) {
        for (n, c) in l.contagem.iter().zip(&CONTAGEM) {
            c.store(*n, Ordering::Relaxed);
        }
        *LISTA.lock().unwrap_or_else(PoisonError::into_inner) = l;
    }

    pub(super) fn contagem() -> [usize; 4] {
        CONTAGEM.each_ref().map(|c| c.load(Ordering::Relaxed))
    }

    pub(super) fn com_a_lista<R>(f: impl FnOnce(&mut ListaDosMods) -> R) -> R {
        f(&mut LISTA.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// Nos testes a lista é da thread: a prova visual põe a lista de cada caso e desenha na mesma thread, e o teste do relatório que publica
/// não a troca no meio.
#[cfg(test)]
mod guardada {
    use super::ListaDosMods;
    use std::cell::RefCell;

    thread_local! {
        static LISTA: RefCell<ListaDosMods> = const { RefCell::new(ListaDosMods::vazia()) };
    }

    pub(super) fn publicar(l: ListaDosMods) {
        LISTA.with(|x| *x.borrow_mut() = l);
    }

    pub(super) fn contagem() -> [usize; 4] {
        LISTA.with(|x| x.borrow().contagem)
    }

    pub(super) fn com_a_lista<R>(f: impl FnOnce(&mut ListaDosMods) -> R) -> R {
        LISTA.with(|x| f(&mut x.borrow_mut()))
    }
}

/// Troca a lista em uso e a contagem do selo.
pub(crate) fn publicar(l: ListaDosMods) {
    guardada::publicar(l)
}

/// A contagem dos 2 caminhos por luz, `[ok, aviso, erro, inativo]`: o selo a lê a cada quadro.
pub(crate) fn contagem() -> [usize; 4] {
    guardada::contagem()
}

/// A aba Mods desenha com a lista em uso (a trava fica com ela durante o desenho dela, que não lê disco).
pub(crate) fn com_a_lista<R>(f: impl FnOnce(&mut ListaDosMods) -> R) -> R {
    guardada::com_a_lista(f)
}

/// O veredito de dev do comando `modslista` (canal do heartbeat): a contagem que o selo desenha, os mods de cada caminho com a luz e os
/// conflitos, numa linha. Só lê a lista pronta e os contadores.
#[cfg(any(test, feature = "devtools"))]
pub(crate) fn veredito() -> String {
    let selo = super::mod_counts();
    com_a_lista(|l| {
        let mut plugins = [0; 4];
        for (origem, luz) in l.caminhos.iter().zip(&l.luzes) {
            if *origem == Caminho::Plugin {
                plugins[*luz as usize] += 1;
            }
        }
        let luz = |s: ModStatus| match s {
            ModStatus::Ok => "verde",
            ModStatus::Warning => "amarelo",
            ModStatus::Error => "vermelho",
            ModStatus::Inactive => "cinza",
        };
        let grupo = |c: Caminho| {
            (0..l.caminhos.len()).filter(|&i| l.caminhos[i] == c).map(|i| format!("{}={}", l.nomes[i], luz(l.luzes[i]))).collect::<Vec<_>>()
        };
        let (mods, modio) = (grupo(Caminho::Mods), grupo(Caminho::ModIo));
        format!(
            "[modslista] selo ok={} aviso={} erro={} inativo={} (plugins {:?}) | Mods/ {}: {} | mod.io {}: {} | conflitos {}: {} | MODSLISTA OK",
            selo.0,
            selo.1,
            selo.2,
            selo.3,
            plugins,
            mods.len(),
            mods.join("; "),
            modio.len(),
            modio.join("; "),
            l.conflitos.len(),
            l.conflitos.join("; ")
        )
    })
}

#[cfg(test)]
pub(crate) mod exemplos {
    //! Listas para a prova visual da aba e para os testes de layout, montadas pelo `montar` do produto a partir de estados sintéticos.
    use super::*;
    use crate::mods_do_usuario::pasta_mods::CorDoMod;
    use std::path::PathBuf;

    const RAIZ: &str = "/jogo/Mods";

    fn mods_da_pasta(itens: &[(&str, CorDoMod, &str)]) -> EstadosDosMods {
        let mut e = EstadosDosMods::default();
        for (nome, cor, motivo) in itens {
            e.marcar(&Path::new(RAIZ).join(nome), *cor, motivo);
        }
        e
    }

    fn modio(itens: &[(&str, ModStatus, &str)]) -> ModsDoModIo {
        let mut m = ModsDoModIo::vazio();
        for (rotulo, luz, motivo) in itens {
            m.pastas.push(PathBuf::from("/home/Library/Application Support/mod.io/common/5784/mods").join(rotulo));
            m.ids.push(None);
            m.rotulos.push(rotulo.to_string());
            m.ligados.push(Some(*luz != ModStatus::Inactive));
            m.archives.push(Vec::new());
            m.luzes.push(*luz);
            m.motivos.push(motivo.to_string());
        }
        m
    }

    pub(crate) fn vazia() -> ListaDosMods {
        montar(Some(Path::new(RAIZ)), &EstadosDosMods::default(), &ModsDoModIo::vazio(), &[], &[])
    }

    pub(crate) fn um() -> ListaDosMods {
        montar(Some(Path::new(RAIZ)), &mods_da_pasta(&[("Loja Virtual", CorDoMod::Verde, "")]), &ModsDoModIo::vazio(), &[], &[])
    }

    /// 1 de cada cor na `Mods/`: verde, amarelo (archive recusado) e vermelho (só `.dll`).
    pub(crate) fn tres_cores() -> ListaDosMods {
        let e = mods_da_pasta(&[
            ("Guarda-Roupa", CorDoMod::Verde, ""),
            ("JB", CorDoMod::Amarelo, "recusado / refused: archive/pc/mod/jb.archive — não é um .archive válido; baixe o mod de novo / not a valid .archive; download the mod again"),
            ("input_loader", CorDoMod::Vermelho, "fora / left out: .dll (plugin de Windows) não carrega no Mac / Windows plugin, does not load on a Mac"),
        ]);
        montar(Some(Path::new(RAIZ)), &e, &ModsDoModIo::vazio(), &[], &[])
    }

    pub(crate) fn motivos_localizados() -> ListaDosMods {
        use super::super::MotivoLocalizado;
        let mut e = mods_da_pasta(&[("Guarda-Roupa", CorDoMod::Verde, "")]);
        e.marcar_localizado(&Path::new(RAIZ).join("JB"), CorDoMod::Amarelo, MotivoLocalizado::com_contexto("archive/pc/mod/jb.archive", [
            "não é um .archive válido; baixe o mod de novo", "not a valid .archive; download the mod again", ".archive 文件无效，请重新下载模组。",
        ]));
        e.marcar_localizado(&Path::new(RAIZ).join("input_loader"), CorDoMod::Vermelho, MotivoLocalizado::com_contexto("red4ext/plugins/input_loader.dll", [
            "plugin de Windows, não carrega no Mac", "Windows plugin, does not load on a Mac", "macOS 无法加载 Windows 的 .dll 插件",
        ]));
        montar(Some(Path::new(RAIZ)), &e, &ModsDoModIo::vazio(), &[], &[])
    }

    /// A `Mods/` de teste do roteiro e os 2 do mod.io do dono, com a cópia de um deles na `Mods/` vencendo o do mod.io.
    pub(crate) fn dois_caminhos() -> ListaDosMods {
        let c = Conflito {
            vence: "BWMS Teste ModIO".into(),
            perde: "Longer Car Delivery Timers (mod.io 6428265)".into(),
            recursos: 1,
            vence_no: Caminho::Mods,
            perde_no: Caminho::ModIo,
        };
        let e = mods_da_pasta(&[
            ("BWMS Teste ModIO", CorDoMod::Verde, ""),
            ("Guarda-Roupa", CorDoMod::Verde, ""),
            ("JB", CorDoMod::Verde, ""),
            ("Loja Virtual", CorDoMod::Verde, ""),
            ("Quadra Turbo R", CorDoMod::Verde, ""),
            ("input_loader", CorDoMod::Vermelho, "fora / left out: .dll (plugin de Windows) não carrega no Mac / Windows plugin, does not load on a Mac"),
        ]);
        let mut m = modio(&[
            ("Immersive Rippers (mod.io 6383233)", ModStatus::Ok, ""),
            ("Longer Car Delivery Timers (mod.io 6428265)", ModStatus::Ok, ""),
        ])
        .com_perdas(std::slice::from_ref(&c));
        // O cenário de referência também cobre o motivo bilíngue de registros antigos.
        m.traducoes.clear();
        montar(Some(Path::new(RAIZ)), &e, &m, &[c], &[])
    }

    /// `n` mods na `Mods/` (1 a cada 7 amarelo, 1 a cada 11 vermelho) e 3 do mod.io (1 desligado).
    pub(crate) fn muitos(n: usize) -> ListaDosMods {
        let mut e = EstadosDosMods::default();
        for i in 0..n {
            let (cor, motivo) = if i % 11 == 0 {
                (CorDoMod::Vermelho, "fora / left out: .dll (plugin de Windows) não carrega no Mac / Windows plugin, does not load on a Mac")
            } else if i % 7 == 0 {
                (CorDoMod::Amarelo, "aviso / warning: parte do .xl ficou sem efeito / part of the .xl has no effect")
            } else {
                (CorDoMod::Verde, "")
            };
            e.marcar(&Path::new(RAIZ).join(format!("Mod {i:05}")), cor, motivo);
        }
        let m = modio(&[
            ("Immersive Rippers (mod.io 6383233)", ModStatus::Ok, ""),
            ("Longer Car Delivery Timers (mod.io 6428265)", ModStatus::Ok, ""),
            ("Desligado (mod.io 6000001)", ModStatus::Inactive, "desligado no menu Mods do jogo / disabled in the game's Mods menu"),
        ]);
        montar(Some(Path::new(RAIZ)), &e, &m, &[], &[])
    }

    /// Nome e motivo longos, sem espaço e com espaço, e nome fora do Latin-1.
    pub(crate) fn nome_longo() -> ListaDosMods {
        let longo = "Um Mod Com Um Nome Muito Comprido Que Nao Cabe Na Largura Da Janela Do Terminal De Jeito Nenhum - Edicao Definitiva v2.0.1";
        let sem_espaco = "NomeSemEspacoNenhumQueAtravessaAJanelaInteiraSemPontoDeQuebraNenhumParaVerOndeOTextoCorta_0123456789_0123456789";
        let e = mods_da_pasta(&[
            (longo, CorDoMod::Amarelo, "aviso / warning: archive/pc/mod/um_arquivo_com_nome_comprido_tambem_para_a_quebra.archive — parte do mod ficou de fora porque o arquivo não é um .archive válido; baixe o mod de novo / part of the mod was left out"),
            (sem_espaco, CorDoMod::Verde, ""),
            // Seis caracteres fora do atlas para o caso de referência manter a cobertura do fallback.
            ("😀😀😀😀😀😀", CorDoMod::Verde, ""),
        ]);
        montar(Some(Path::new(RAIZ)), &e, &ModsDoModIo::vazio(), &[], &[])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mods_do_usuario::pasta_mods::CorDoMod;

    /// O grupo mantém todos os mods e o filtro deixa só os que pedem ação, mesmo com outra ordenação.
    #[test]
    fn monta_os_dois_caminhos_com_contagem_ordem_e_filtro() {
        let l = exemplos::dois_caminhos();
        assert_eq!(l.contagem, [6, 1, 1, 0], "5 verdes da Mods + Immersive Rippers; o mod.io que perde fica amarelo; input_loader vermelho");
        assert_eq!(l.nomes[l.grupos[0].indices[0]], "input_loader", "vermelho primeiro");
        assert_eq!(l.grupos[0].titulo, "Mods/ (pasta ao lado do jogo): 6 mod(s)");
        assert_eq!(l.grupos[1].titulo, "mod.io (menu Mods do jogo): 2 mod(s)");
        let perdeu = l.grupos[1].indices[0];
        assert_eq!((l.nomes[perdeu].as_str(), l.luzes[perdeu]), ("Longer Car Delivery Timers (mod.io 6428265)", ModStatus::Warning));
        assert!(l.motivos[perdeu].starts_with("perde 1 recurso(s) para BWMS Teste ModIO (Mods) no .archive"), "{}", l.motivos[perdeu]);
        assert_eq!(l.conflitos, ["BWMS Teste ModIO (Mods) vence Longer Car Delivery Timers (mod.io 6428265) (mod.io): 1 recurso(s) em comum"]);
        assert!(l.motivos.iter().all(|m| !m.contains('—')), "o travessão sai trocado: a fonte do terminal é Latin-1");

        let muitos = exemplos::muitos(10_000);
        assert_eq!(muitos.contagem.iter().sum::<usize>(), 10_003);
        assert_eq!(muitos.grupos[0].indices.len(), 10_000);
        for problemas in [muitos.grupos[0].indices_da_visao(true), muitos.indices_mais_novos(true)] {
            assert_eq!(problemas.len(), muitos.contagem[1] + muitos.contagem[2]);
            assert!(problemas.iter().all(|&i| tem_problema(muitos.luzes[i])));
        }
        assert!(muitos.grupos[1].indices_da_visao(true).is_empty());
        assert_eq!(exemplos::vazia().contagem, [0; 4]);
        assert_eq!(exemplos::vazia().grupos[0].titulo, "Mods/ (pasta ao lado do jogo): 0 mod(s)");
    }

    #[test]
    fn mais_novos_ordena_pela_entrada_na_pasta() {
        use std::{fs, time::{Duration, SystemTime}};
        let id = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_nanos();
        let base = std::env::temp_dir().join(format!("bwms-ordem-{id}-{}", std::process::id()));
        let mods = base.join("Mods");
        let origem = base.join("Nova");
        let anterior = mods.join("Anterior");
        let nova = mods.join("Nova");
        let externa = base.join("mod.io/4000001");
        let link = base.join("r6/scripts/Ultimo.reds");
        fs::create_dir_all(&mods).unwrap();
        fs::create_dir(&origem).unwrap();
        fs::create_dir(&anterior).unwrap();
        let alvo = anterior.join("Mod.reds");
        fs::write(&alvo, "").unwrap();
        std::thread::sleep(Duration::from_millis(20));
        fs::rename(&origem, &nova).unwrap();
        std::thread::sleep(Duration::from_millis(20));
        fs::create_dir_all(&externa).unwrap();
        std::thread::sleep(Duration::from_millis(20));
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&alvo, &link).unwrap();

        let mut luzes = EstadosDosMods::default();
        luzes.marcar(&anterior, CorDoMod::Vermelho, "erro");
        luzes.marcar(&nova, CorDoMod::Amarelo, "aviso");
        luzes.marcar(&link, CorDoMod::Amarelo, "aviso no script ligado");
        let mut modio = ModsDoModIo::vazio();
        modio.pastas.push(externa.clone());
        modio.rotulos.push("Externo (mod.io 4000001)".into());
        modio.luzes.push(ModStatus::Warning);
        modio.motivos.push("aviso".into());
        let lista = montar(Some(&mods), &luzes, &modio, &[], &[]);
        fs::remove_dir(&externa).unwrap();
        fs::remove_dir(externa.parent().unwrap()).unwrap();
        fs::remove_file(&link).unwrap();
        fs::remove_dir(link.parent().unwrap()).unwrap();
        fs::remove_dir(base.join("r6")).unwrap();
        fs::remove_dir(&nova).unwrap();
        fs::remove_file(alvo).unwrap();
        fs::remove_dir(&anterior).unwrap();
        fs::remove_dir(&mods).unwrap();
        fs::remove_dir(&base).unwrap();
        let grupo = &lista.grupos[0];
        assert_eq!(grupo.indices_da_visao(true), [0, 1]);
        assert_eq!(lista.indices_mais_novos(false), [2, 3, 1, 0]);
        assert_eq!(lista.indices_mais_novos(true), [2, 3, 1, 0]);
    }

    /// O topo da aba só se refaz quando a contagem com os plugins muda, e mostra o que o selo mostra.
    #[test]
    fn cabecalho_segue_o_selo_e_so_refaz_quando_muda() {
        let mut l = exemplos::tres_cores();
        l.preparar_cabecalho(IdiomaDaInterface::Portugues);
        assert_eq!(l.cabecalho, "Mods no jogo: 3 (Mods/ 3, mod.io 0, plugins 0)");
        assert_eq!(l.partes, [(ModStatus::Ok, "*1".to_string()), (ModStatus::Warning, "*1".into()), (ModStatus::Error, "*1".into())]);
        let antes = l.cabecalho.as_ptr();
        l.preparar_cabecalho(IdiomaDaInterface::Portugues);
        assert_eq!(l.cabecalho.as_ptr(), antes, "mesma contagem: nada refeito");
        l.preparar_cabecalho(IdiomaDaInterface::ChinesSimplificado);
        assert!(l.cabecalho.starts_with("游戏中的模组： 3"));
        assert!(l.grupos[0].titulo.ends_with("3 个模组"));
        assert_eq!(l.grupos[1].vazio, "未安装 mod.io 模组。");
        l.preparar_cabecalho(IdiomaDaInterface::Ingles);
        assert_eq!(l.cabecalho, "Mods in game: 3 (Mods/ 3, mod.io 0, plugins 0)");
        let mut vazia = exemplos::vazia();
        vazia.preparar_cabecalho(IdiomaDaInterface::Portugues);
        assert_eq!(vazia.partes, [(ModStatus::Inactive, "0".to_string())], "sem mod nenhum, o 0 cinza do selo");
    }

    #[test]
    fn motivo_traduzido_mantem_o_arquivo_e_o_diagnostico_original() {
        use super::super::MotivoLocalizado;
        let raiz = Path::new("/Volumes/X/Cyberpunk 2077/Mods");
        let mut e = EstadosDosMods::default();
        let arquivo = "/Volumes/X/Cyberpunk 2077/Mods/Q/r6/scripts/q.reds";
        let erro = "[UNRESOLVED_FN] Args / Native";
        e.marcar_localizado(&raiz.join("Q"), CorDoMod::Vermelho, MotivoLocalizado::com_contexto(arquivo, [
            &format!("não compilou: {erro}"), &format!("did not compile: {erro}"), &format!("编译失败：{erro}"),
        ]));
        let l = montar(Some(raiz), &e, &ModsDoModIo::vazio(), &[], &[]);
        let original = &l.motivos[0];
        assert_eq!(l.motivo_no_idioma(original, IdiomaDaInterface::Ingles), format!("Mods/Q/r6/scripts/q.reds: did not compile: {erro}"));
        assert_eq!(l.motivo_no_idioma(original, IdiomaDaInterface::ChinesSimplificado), format!("Mods/Q/r6/scripts/q.reds: 编译失败：{erro}"));
        assert_eq!(l.motivo_no_idioma("mensagem antiga / old message", IdiomaDaInterface::Ingles), "mensagem antiga / old message");
    }

    #[test]
    fn junta_redefinicoes_por_instalacao_na_aba_mods() {
        use crate::localizacao::IdiomaDaInterface::{ChinesSimplificado, Ingles, Portugues};
        use crate::mods_do_usuario::pasta_mods::CorDoMod;

        let pasta = Path::new("/jogo/Mods");
        let recente = pasta.join("Roupa nova");
        let manual = Path::new("/jogo/r6/scripts/Roupa: Antiga");
        let mut scripts = EstadosDosMods::default();
        scripts.marcar(manual, CorDoMod::Verde, "");
        for arquivo in ["Modelo", "Editor"] {
            let erro = format!(
                "não compilou / did not compile: /jogo/Mods/Roupa nova/{arquivo}.reds:4: [SYM_REDEFINITION] \
                 the name of this type conflicts with a type defined at '/jogo/r6/scripts/Roupa: Antiga/{arquivo}.reds:7:2'"
            );
            scripts.marcar(&recente, CorDoMod::Vermelho, &erro);
        }
        let invalido = "não compilou / did not compile: /jogo/Mods/Roupa nova/C.reds:9: [UNRESOLVED_FN] function 'AUSENTE' not found";
        scripts.marcar(&recente, CorDoMod::Vermelho, invalido);
        let lista = montar(Some(pasta), &scripts, &ModsDoModIo::vazio(), &[], &[]);
        let i = lista.pastas.iter().position(|p| p == &recente).unwrap();
        assert_eq!(lista.luzes[i], ModStatus::Error);
        let motivos: Vec<_> = lista.motivos[i].lines().collect();
        assert_eq!(motivos.len(), 2);
        for (idioma, rotulo) in [(Portugues, "Conflito de scripts com"), (Ingles, "Script conflict with"), (ChinesSimplificado, "脚本冲突")] {
            let texto = lista.motivo_no_idioma(motivos[0], idioma);
            assert!(texto.contains(rotulo) && texto.contains("r6/scripts/Roupa: Antiga"), "{texto}");
        }
        assert!(motivos[1].contains("UNRESOLVED_FN") && motivos[1].contains("AUSENTE"));
        assert_eq!(lista.luzes[lista.pastas.iter().position(|p| p == manual).unwrap()], ModStatus::Ok);
    }

    /// O caminho da máquina sai dos motivos: o do jogo fica relativo a ele.
    #[test]
    fn motivo_sem_caminho_da_maquina() {
        let _trava = crate::vr::painel::UM_POR_VEZ.lock().unwrap_or_else(|e| e.into_inner());
        let mut e = EstadosDosMods::default();
        e.marcar(Path::new("/Volumes/X/Cyberpunk 2077/Mods/Q"), CorDoMod::Vermelho, "erro / error: /Volumes/X/Cyberpunk 2077/Mods/Q/r6/scripts/q.reds:5: [UNRESOLVED_FN] f");
        let l = montar(Some(Path::new("/Volumes/X/Cyberpunk 2077/Mods")), &e, &ModsDoModIo::vazio(), &[], &[]);
        assert_eq!(l.motivos, ["erro / error: Mods/Q/r6/scripts/q.reds:5: [UNRESOLVED_FN] f"]);
        assert_eq!(contagem(), [0; 4], "montar não publica");
        publicar(l);
        assert_eq!(contagem(), [0, 0, 1, 0]);
        publicar(ListaDosMods::vazia());
    }

    /// O veredito traz a contagem, a luz de cada mod e os conflitos.
    #[test]
    fn veredito_do_modslista() {
        let _trava = crate::vr::painel::UM_POR_VEZ.lock().unwrap_or_else(|e| e.into_inner());
        publicar(exemplos::dois_caminhos());
        let v = veredito();
        assert!(v.starts_with("[modslista] selo ok=6 aviso=1 erro=1 inativo=0"), "{v}");
        assert!(v.contains("| Mods/ 6: BWMS Teste ModIO=verde; Guarda-Roupa=verde; JB=verde; Loja Virtual=verde; Quadra Turbo R=verde; input_loader=vermelho |"), "{v}");
        assert!(v.contains("| mod.io 2: Immersive Rippers (mod.io 6383233)=verde; Longer Car Delivery Timers (mod.io 6428265)=amarelo |"), "{v}");
        assert!(v.ends_with("| conflitos 1: BWMS Teste ModIO (Mods) vence Longer Car Delivery Timers (mod.io 6428265) (mod.io): 1 recurso(s) em comum | MODSLISTA OK"), "{v}");
        publicar(ListaDosMods::vazia());
    }
}
