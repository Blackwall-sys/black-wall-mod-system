//! Metadados do Mod Settings presentes no cache que o compilador entregou ao jogo.

use super::blob::{Blob, TIPO_CAMPO, TIPO_CLASSE, TIPO_ENUM, TIPO_TIPO, TIPO_VALOR_DE_ENUM};
use crate::rtti;
use std::collections::BTreeMap;
use std::ffi::c_void;
use std::sync::OnceLock;

mod ouvintes;
pub(crate) use ouvintes::tramp_escutar;
#[cfg(feature = "devtools")]
pub(crate) mod edicao;
#[cfg(feature = "devtools")]
pub(crate) mod variaveis;

const ATRIBUTO_MOD: &str = "ModSettings.mod";
const CAMPO_COM_HINT: u16 = 1 << 5;
const COLUNA_ROTULO_ENUM_ATUAL: u64 = 10;
const PRIMEIRA_COLUNA_ESCOLHA_ENUM: u64 = 11;

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Configuracao<'a> {
    pub(crate) modulo: &'a str,
    pub(crate) classe: &'a str,
    pub(crate) campo: &'a str,
    pub(crate) tipo: &'a str,
    pub(crate) atributos: Vec<(&'a str, &'a str)>,
    pub(crate) valores_iniciais: Vec<(&'a str, &'a str)>,
}

fn consumir<'a>(dados: &mut &'a [u8], n: usize) -> Result<&'a [u8], &'static str> {
    let (inicio, resto) = dados.split_at_checked(n).ok_or("campo truncado")?;
    *dados = resto;
    Ok(inicio)
}

fn u16_do_campo(dados: &mut &[u8]) -> Result<u16, &'static str> {
    let [a, b] = *consumir(dados, 2)?.first_chunk().ok_or("u16 truncado")?;
    Ok(u16::from_le_bytes([a, b]))
}

fn u32_do_campo(dados: &mut &[u8]) -> Result<u32, &'static str> {
    let [a, b, c, d] = *consumir(dados, 4)?.first_chunk().ok_or("u32 truncado")?;
    Ok(u32::from_le_bytes([a, b, c, d]))
}

fn texto<'a>(dados: &mut &'a [u8]) -> Result<&'a str, &'static str> {
    let tamanho = u16_do_campo(dados)?;
    std::str::from_utf8(consumir(dados, usize::from(tamanho))?).map_err(|_| "atributo do campo não está em UTF-8")
}

fn propriedades<'a>(dados: &mut &'a [u8]) -> Result<Vec<(&'a str, &'a str)>, &'static str> {
    let quantidade = u32_do_campo(dados)? as usize;
    if quantidade > dados.len() / 4 {
        return Err("lista de atributos truncada");
    }
    (0..quantidade).map(|_| Ok((texto(dados)?, texto(dados)?))).collect()
}

pub(crate) fn ler(blob: &Blob) -> Result<Vec<Configuracao<'_>>, String> {
    let mut configuracoes = Vec::new();
    for campo in blob.defs.iter().filter(|def| def.tipo == TIPO_CAMPO) {
        let offset = campo.offset as usize;
        let Some(mut dados) = blob.bytes.get(offset..).and_then(|d| d.get(..campo.tamanho as usize)) else {
            return Err(format!("definição truncada de {}", blob.nome(campo.nome)));
        };
        // Evita interpretar atributos de milhares de campos do jogo que não pertencem a mods.
        let marcador = ATRIBUTO_MOD.as_bytes();
        if !dados.windows(marcador.len()).any(|janela| janela == marcador) {
            continue;
        }
        let nome = blob.nome(campo.nome);
        let erro = |motivo: &str| format!("{nome}: {motivo}");
        consumir(&mut dados, 1).map_err(erro)?;
        let tipo = u32_do_campo(&mut dados).map_err(erro)?;
        let flags = u16_do_campo(&mut dados).map_err(erro)?;
        if flags & CAMPO_COM_HINT != 0 {
            texto(&mut dados).map_err(erro)?;
        }
        let atributos = propriedades(&mut dados).map_err(erro)?;
        let Some((_, modulo)) = atributos.iter().copied().find(|(chave, valor)| *chave == ATRIBUTO_MOD && !valor.is_empty()) else {
            continue;
        };
        let valores_iniciais = propriedades(&mut dados).map_err(erro)?;
        let classe = blob.defs.get(campo.pai as usize).filter(|d| d.tipo == TIPO_CLASSE).ok_or_else(|| erro("classe ausente"))?;
        let tipo = blob.defs.get(tipo as usize).filter(|d| d.tipo == TIPO_TIPO).ok_or_else(|| erro("tipo ausente"))?;
        configuracoes.push(Configuracao {
            modulo,
            classe: blob.nome(classe.nome),
            campo: nome,
            tipo: blob.nome(tipo.nome),
            atributos,
            valores_iniciais,
        });
    }
    Ok(configuracoes)
}

fn cache_compilado() -> Result<Blob, String> {
    let jogo = crate::arquivos_do_jogo::game_dir_from_dylib().ok_or("pasta do jogo indisponível")?;
    let cache = std::path::Path::new(&jogo).join("r6/cache/final.redscripts");
    super::blob::ler(&cache)
}

struct CampoConfiguravel {
    modulo: String,
    categoria: String,
    ordem_da_categoria: u32,
    ordem: u32,
    ordem_declarada: usize,
    rotulo: String,
    descricao: String,
    inicial: String,
    valores_enum: Vec<String>,
    rotulos_enum: BTreeMap<String, String>,
    dependencia: Option<String>,
    tipo: String,
    minimo: Option<String>,
    maximo: Option<String>,
    passo: Option<String>,
}

type CamposPorClasse = BTreeMap<String, BTreeMap<String, CampoConfiguravel>>;

#[derive(Default)]
struct CatalogoDeOpcoes {
    classes: CamposPorClasse,
    modulos: Vec<(String, Vec<String>)>,
}

impl CatalogoDeOpcoes {
    fn nome(&self, modulo: Option<&str>, indice: usize) -> Option<&str> {
        match modulo {
            None => self.modulos.get(indice).map(|(nome, _)| nome.as_str()),
            Some(modulo) => {
                let posicao = self.modulos.binary_search_by(|(nome, _)| nome.as_str().cmp(modulo)).ok()?;
                self.modulos[posicao].1.get(indice).map(String::as_str)
            }
        }
    }
}

static CAMPOS_CONFIGURAVEIS: OnceLock<CatalogoDeOpcoes> = OnceLock::new();

fn indexar_campos(blob: &Blob) -> Result<CatalogoDeOpcoes, String> {
    let mut classes = CamposPorClasse::new();
    let mut modulos = BTreeMap::<String, Vec<String>>::new();
    let mut enums: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for d in blob.defs.iter().filter(|d| d.tipo == TIPO_VALOR_DE_ENUM) {
        if let Some(pai) = blob.defs.get(d.pai as usize).filter(|p| p.tipo == TIPO_ENUM) {
            enums.entry(blob.nome(pai.nome)).or_default().push(blob.nome(d.nome));
        }
    }
    let mut ordens_por_classe = BTreeMap::new();
    for (ordem_declarada, c) in ler(blob)?.into_iter().enumerate() {
        let atributo = |nome: &str| c.atributos.iter().find_map(|&(chave, valor)| (chave == nome).then_some(valor));
        let categoria = atributo("ModSettings.category").filter(|&nome| nome != "None").unwrap_or_default();
        // A primeira declaração da categoria na classe fixa sua ordem. Sem atributo, o padrão é zero.
        let ordem_da_categoria = *ordens_por_classe.entry((c.modulo, c.classe, categoria))
            .or_insert_with(|| atributo("ModSettings.category.order").and_then(|valor| valor.parse().ok()).unwrap_or(0));
        if !modulos.contains_key(c.modulo) {
            modulos.insert(c.modulo.to_owned(), Vec::new());
        }
        let valores_enum = enums.get(c.tipo);
        if valores_enum.is_none() && !matches!(c.tipo, "Bool" | "Int32" | "Uint32" | "Float" | "CName") {
            continue;
        }
        let atributo = |nome: &str| atributo(nome).map(str::to_owned);
        let rotulos_enum = c.atributos.iter().filter_map(|(chave, rotulo)| {
            let membro = chave.strip_prefix("ModSettings.displayValues.")?;
            valores_enum.filter(|valores| valores.contains(&membro))?;
            (!rotulo.is_empty()).then(|| (membro.to_string(), rotulo.to_string()))
        }).collect();
        classes.entry(c.classe.to_string()).or_default().insert(c.campo.to_string(), CampoConfiguravel {
            modulo: c.modulo.to_string(),
            categoria: categoria.to_owned(),
            ordem_da_categoria,
            ordem: atributo("ModSettings.order").and_then(|s| s.parse().ok()).unwrap_or(u32::MAX),
            ordem_declarada,
            rotulo: atributo("ModSettings.displayName").unwrap_or_else(|| c.campo.to_string()),
            descricao: atributo("ModSettings.description").unwrap_or_default(),
            inicial: c.valores_iniciais.iter().find(|(classe, _)| *classe == c.classe).map(|(_, valor)| valor.to_string())
                .unwrap_or_else(|| match c.tipo { "Bool" => "false", "Int32" | "Uint32" | "Float" => "0", _ => "" }.to_string()),
            valores_enum: valores_enum.into_iter().flatten().map(|v| v.to_string()).collect(),
            rotulos_enum,
            dependencia: atributo("ModSettings.dependency"),
            tipo: c.tipo.to_string(),
            minimo: atributo("ModSettings.min"),
            maximo: atributo("ModSettings.max"),
            passo: atributo("ModSettings.step"),
        });
    }
    // A consulta segue a mesma ordem do menu e inclui módulos sem opções de tipo suportado.
    for (_, _, campo) in ordenar_opcoes(&classes) {
        if let Some(categorias) = modulos.get_mut(&campo.modulo) {
            if !campo.categoria.is_empty() && categorias.last() != Some(&campo.categoria) {
                categorias.push(campo.categoria.clone());
            }
        }
    }
    Ok(CatalogoDeOpcoes { classes, modulos: modulos.into_iter().collect() })
}

impl CampoConfiguravel {
    fn valor_persistido<'a>(&self, salvo: &'a str) -> Option<&'a str> {
        let valor = salvo.strip_prefix("v:")?;
        let valido = match self.tipo.as_str() {
            "Bool" | "Int32" | "Uint32" | "Float" => self.valor_numerico(valor).is_some(),
            "CName" => !valor.contains('\0'),
            _ => self.membro_declarado(valor).is_some(),
        };
        valido.then_some(valor)
    }

    fn valor_efetivo<'a>(&'a self, salvo: &'a str) -> &'a str {
        self.valor_persistido(salvo).unwrap_or(&self.inicial)
    }

    fn membro_declarado<'a>(&self, valor: &'a str) -> Option<&'a str> {
        membro_do_enum(&self.tipo, valor).filter(|membro| self.valores_enum.iter().any(|v| v == membro))
    }

    fn rotulo_enum(&self, entrada: &str) -> Option<&str> {
        let membro = membro_do_enum(&self.tipo, entrada)?;
        self.rotulos_enum.get(membro).map(String::as_str)
    }

    /// Uma coluna para o identificador aceito na gravação e outra para o rótulo, que pode conter vírgulas.
    fn escolha_enum_do_menu(&self, coluna: u64) -> Option<&str> {
        let deslocamento = coluna.checked_sub(PRIMEIRA_COLUNA_ESCOLHA_ENUM)?;
        let membro = self.valores_enum.get(usize::try_from(deslocamento / 2).ok()?)?;
        if deslocamento % 2 == 0 { Some(membro) } else { self.rotulo_enum(membro) }
    }

    fn limites(&self) -> Option<(&str, &str)> {
        let (minimo, maximo) = match self.tipo.as_str() {
            "Int32" | "Uint32" => ("0", "10"),
            "Float" => ("0.0", "1.0"),
            _ => return None,
        };
        Some((self.minimo.as_deref().unwrap_or(minimo), self.maximo.as_deref().unwrap_or(maximo)))
    }

    fn dentro_da_faixa<T: Copy + PartialOrd + std::str::FromStr>(&self, valor: T) -> bool {
        let Some((minimo, maximo)) = self.limites() else { return false };
        matches!((minimo.parse::<T>(), maximo.parse::<T>()), (Ok(min), Ok(max)) if min <= valor && valor <= max)
    }

    fn valor_numerico(&self, entrada: &str) -> Option<(u64, u32)> {
        match self.tipo.as_str() {
            "Bool" => match entrada {
                "true" => Some((1, 1)),
                "false" => Some((0, 1)),
                _ => None,
            },
            "Int32" => {
                let v: i32 = entrada.parse().ok()?;
                self.dentro_da_faixa(v).then_some((u64::from(v as u32), 4))
            }
            "Uint32" => {
                let v: u32 = entrada.parse().ok()?;
                self.dentro_da_faixa(v).then_some((u64::from(v), 4))
            }
            "Float" => {
                let v: f32 = entrada.parse().ok()?;
                (v.is_finite() && self.dentro_da_faixa(v)).then_some((u64::from(v.to_bits()), 4))
            }
            _ => None,
        }
    }

    fn passo_do_menu(&self) -> Option<&str> {
        let passo = self.passo.as_deref()?;
        match self.tipo.as_str() {
            "Int32" => passo.parse::<i32>().ok().filter(|v| *v > 0).map(|_| passo),
            "Uint32" => passo.parse::<u32>().ok().filter(|v| *v > 0).map(|_| passo),
            "Float" => passo.parse::<f32>().ok().filter(|v| v.is_finite() && *v > 0.0).map(|_| passo),
            _ => None,
        }
    }

    fn respeita_passo_do_menu(&self, atual: &str, entrada: &str) -> bool {
        let Some(passo) = self.passo_do_menu() else { return true };
        let Some((minimo, maximo)) = self.limites() else { return false };
        // O seletor soma o passo ao valor atual. Ao chegar a um limite, ele
        // trava nesse valor e pode voltar dele em novos passos.
        if self.tipo == "Float" {
            let (Ok(valor), Ok(min), Ok(max), Ok(passo)) =
                (entrada.parse::<f32>(), minimo.parse::<f64>(), maximo.parse::<f64>(), passo.parse::<f64>())
            else {
                return false;
            };
            let atual = atual.parse::<f64>().ok().filter(|&v| min <= v && v <= max);
            return [Some(min), Some(max), atual].into_iter().flatten().any(|origem| {
                // Aceita o valor digitado em decimal e o resultado de uma soma nativa em Float.
                let indice = ((f64::from(valor) - origem) / passo).round();
                passo.mul_add(indice, origem) as f32 == valor
                    || origem as f32 + passo as f32 == valor
                    || origem as f32 - passo as f32 == valor
            });
        }
        let (Ok(valor), Ok(min), Ok(max), Ok(passo)) = (entrada.parse::<i64>(), minimo.parse::<i64>(), maximo.parse::<i64>(), passo.parse::<i64>()) else {
            return false;
        };
        let atual = atual.parse::<i64>().ok().filter(|&v| min <= v && v <= max);
        [Some(min), Some(max), atual].into_iter().flatten()
            .any(|origem| valor.checked_sub(origem).is_some_and(|delta| delta % passo == 0))
    }
}

fn membro_do_enum<'a>(tipo: &str, entrada: &'a str) -> Option<&'a str> {
    match entrada.rsplit_once('.') {
        None if !entrada.is_empty() => Some(entrada),
        Some((qualificador, membro)) if !membro.is_empty() && (qualificador == tipo || tipo.rsplit('.').next() == Some(qualificador)) => Some(membro),
        _ => None,
    }
}

fn carregar_catalogo(catalogo: &OnceLock<CatalogoDeOpcoes>, ler: impl FnOnce() -> Result<CatalogoDeOpcoes, String>) -> Option<&CatalogoDeOpcoes> {
    if let Some(campos) = catalogo.get() {
        return Some(campos);
    }
    let campos = ler().ok()?;
    Some(catalogo.get_or_init(|| campos))
}

fn catalogo_completo() -> Option<&'static CatalogoDeOpcoes> {
    carregar_catalogo(&CAMPOS_CONFIGURAVEIS, || cache_compilado().and_then(|blob| indexar_campos(&blob)))
}

fn catalogo() -> Option<&'static CamposPorClasse> {
    catalogo_completo().map(|catalogo| &catalogo.classes)
}

unsafe fn classe_configurada(reg: &rtti::Registry, classe: &str) -> *mut c_void {
    let nativa = reg.class_by_name(classe);
    if nativa.is_null() { reg.class_by_script_name(classe) } else { nativa }
}

unsafe fn classe_compativel(reg: &rtti::Registry, classe_do_alvo: *mut c_void, classe: &str) -> Option<*mut c_void> {
    let classe_do_campo = classe_configurada(reg, classe);
    let hash = rtti::type_name_hash(classe_do_campo);
    (hash != 0 && crate::register::classe_deriva_de_nome(classe_do_alvo, hash)).then_some(classe_do_campo)
}

struct EscritaDeOpcao {
    destino: *mut c_void,
    tipo: *mut c_void,
    valor: u64,
    largura: usize,
}

impl EscritaDeOpcao {
    unsafe fn mudou(&self) -> bool {
        let bytes = self.valor.to_le_bytes();
        std::slice::from_raw_parts(self.destino.cast::<u8>(), self.largura) != &bytes[..self.largura]
    }

    unsafe fn aplicar(&self) -> bool {
        rtti::type_assign(self.tipo, self.destino, (&self.valor as *const u64).cast())
    }

    unsafe fn aplicar_e_salvar(&self, entrada: &str, salvar: impl FnOnce(&str) -> bool) -> bool {
        if entrada.contains(['\r', '\n']) {
            return false;
        }
        let mut anterior = 0u64;
        core::ptr::copy_nonoverlapping(self.destino.cast::<u8>(), (&mut anterior as *mut u64).cast(), self.largura);
        if !self.aplicar() {
            return false;
        }
        // O prefixo distingue um CName vazio de uma configuração que nunca foi salva.
        if salvar(&format!("v:{entrada}")) {
            return true;
        }
        if !rtti::type_assign(self.tipo, self.destino, (&anterior as *const u64).cast()) {
            crate::log_dev!("[modsettings] falhou ao restaurar a opção depois de erro de gravação");
        }
        false
    }
}

unsafe fn preparar_escrita(
    reg: &rtti::Registry,
    alvo: *mut c_void,
    classe_do_campo: *mut c_void,
    campo: &str,
    configuracao: &CampoConfiguravel,
    entrada: &str,
) -> Option<EscritaDeOpcao> {
    let propriedade = rtti::find_property_in_class(classe_do_campo, campo);
    let (destino, tipo) = rtti::campo_e_tipo(alvo, propriedade)?;
    let largura = rtti::type_size(tipo);
    let (esperado, valor, tamanho) = codificar_opcao(reg, configuracao, entrada)?;
    if esperado != tipo || tamanho != largura || !crate::memoria::is_readable(destino, largura as usize) {
        return None;
    }
    Some(EscritaDeOpcao { destino, tipo, valor, largura: largura as usize })
}

unsafe fn codificar_opcao(reg: &rtti::Registry, configuracao: &CampoConfiguravel, entrada: &str) -> Option<(*mut c_void, u64, u32)> {
    match configuracao.tipo.as_str() {
        "Bool" | "Int32" | "Uint32" | "Float" | "CName" => {
            let tipo = reg.type_by_name(&configuracao.tipo);
            let (valor, tamanho) = if configuracao.tipo == "CName" {
                if entrada.contains('\0') {
                    return None;
                }
                (crate::cname::registrar_no_pool(entrada), 8)
            } else {
                configuracao.valor_numerico(entrada)?
            };
            (!tipo.is_null()).then_some((tipo, valor, tamanho))
        }
        nome_do_tipo => {
            let membro = configuracao.membro_declarado(entrada)?;
            let mut tipo = reg.enum_by_name(nome_do_tipo);
            if tipo.is_null() {
                tipo = reg.enum_by_script_name(nome_do_tipo);
            }
            let largura = rtti::type_size(tipo);
            if !matches!(largura, 1 | 2 | 4 | 8) {
                return None;
            }
            Some((tipo, rtti::enum_valor(tipo.cast(), crate::cname::cname(membro))?, largura))
        }
    }
}

fn chave_da_opcao(classe: &str, campo: &str) -> String {
    format!("modsettings.{classe}.{campo}")
}

/// Atualiza só um padrão escalar já registrado no RTTI. Também é usado quando
/// o mod não tem uma instância inscrita para receber a alteração do menu.
unsafe fn atualizar_padrao(classe: *mut c_void, campo: &str, (tipo, valor, largura): (*mut c_void, u64, u32)) -> bool {
    let Some(variante) = rtti::class_default_variant(classe, campo) else { return false };
    let Some((tipo_do_padrao, destino)) = rtti::variante_partes(variante) else { return false };
    tipo == tipo_do_padrao
        && matches!(largura, 1 | 2 | 4 | 8)
        && destino == variante.add(8).cast()
        && rtti::type_assign(tipo, destino, (&valor as *const u64).cast())
}

pub(crate) unsafe fn restaurar_padroes_no_boot(reg: &rtti::Registry) {
    let Some(persistido) = crate::configuracao::modconfig_snapshot() else { return };
    if !persistido.lines().any(|linha| linha.starts_with("modsettings.")) {
        return;
    }
    let Some(classes) = catalogo() else { return };
    for (nome, campos) in classes {
        let classe = classe_configurada(reg, nome);
        if classe.is_null() {
            continue;
        }
        for (campo, config) in campos {
            let salvo = crate::configuracao::config_get_from(&persistido, &chave_da_opcao(nome, campo));
            if let Some(valor) = config.valor_persistido(&salvo).and_then(|entrada| codificar_opcao(reg, config, entrada)) {
                atualizar_padrao(classe, campo, valor);
            }
        }
    }
}

/// Vincula opções do redscript a botões XML com o mesmo overridableUI, antes de o motor abrir os INIs.
pub(crate) fn teclas_no_boot() -> BTreeMap<String, String> {
    let (Some(classes), Some(persistido)) = (catalogo(), crate::configuracao::modconfig_snapshot()) else { return BTreeMap::new() };
    teclas_configuradas(classes, |chave| crate::configuracao::config_get_from(&persistido, chave))
}

fn teclas_configuradas(classes: &CamposPorClasse, ler: impl Fn(&str) -> String) -> BTreeMap<String, String> {
    let mut por_nome = BTreeMap::new();
    for (classe, campos) in classes {
        for (campo, config) in campos.iter().filter(|(_, config)| config.tipo == "EInputKey") {
            let salva = ler(&chave_da_opcao(classe, campo));
            let tecla = config.membro_declarado(config.valor_efetivo(&salva));
            // Dois campos com o mesmo overridableUI não identificam um atalho de forma única.
            por_nome.entry(campo.clone()).and_modify(|v| *v = None).or_insert_with(|| tecla.map(str::to_owned));
        }
    }
    por_nome.into_iter().filter_map(|(nome, tecla)| Some((nome, tecla?))).collect()
}

fn resolver_dependencia<'a>(
    classes: &'a CamposPorClasse,
    classe: &'a str,
    config: &'a CampoConfiguravel,
) -> Option<(&'a str, &'a str, &'a CampoConfiguravel, &'a str)> {
    let texto = config.dependencia.as_deref()?;
    let (referencia, esperado) = texto.split_once('=').map_or((texto, "true"), |(r, v)| (r, v.trim()));
    let (classe_dependente, campo) = referencia.trim().rsplit_once('.')
        .map_or((classe, referencia.trim()), |(c, f)| (c.trim(), f.trim()));
    if campo.is_empty() || classe_dependente.is_empty() {
        return None;
    }
    let buscar = |campos: &'a BTreeMap<String, CampoConfiguravel>| campos.get(campo).filter(|c| c.modulo == config.modulo);
    if let Some(dep) = classes.get(classe_dependente).and_then(buscar) {
        return Some((classe_dependente, campo, dep, esperado));
    }

    // Uma classe sem namespace precisa ser única entre as classes do próprio mod.
    if classe_dependente.contains('.') {
        return None;
    }
    let mut achadas = classes.iter().filter_map(|(nome, campos)| {
        (nome.rsplit('.').next() == Some(classe_dependente))
            .then(|| buscar(campos)).flatten().map(|dep| (nome.as_str(), campo, dep, esperado))
    });
    let dep = achadas.next()?;
    achadas.next().is_none().then_some(dep)
}

fn bloqueio_da_opcao(
    classes: &CamposPorClasse,
    classe: &str,
    config: &CampoConfiguravel,
    ler_valor: impl FnOnce(&str) -> String,
) -> Option<String> {
    let (classe_dep, campo, dep, esperado) = resolver_dependencia(classes, classe, config)?;
    let salvo = ler_valor(&chave_da_opcao(classe_dep, campo));
    let atual = dep.valor_efetivo(&salvo);
    (!equivalentes(dep, atual, esperado)).then(|| format!("{} = {esperado}", dep.rotulo))
}

fn equivalentes(config: &CampoConfiguravel, a: &str, b: &str) -> bool {
    a == b || match config.tipo.as_str() {
        "Int32" | "Uint32" | "Float" => config.valor_numerico(a).is_some_and(|v| Some(v) == config.valor_numerico(b)),
        _ if !config.valores_enum.is_empty() => membro_do_enum(&config.tipo, a).is_some_and(|m| Some(m) == membro_do_enum(&config.tipo, b)),
        _ => false,
    }
}

type ItemDoMenu<'a> = (&'a str, &'a str, &'a CampoConfiguravel);

fn ordenar_opcoes(classes: &CamposPorClasse) -> Vec<ItemDoMenu<'_>> {
    let mut categorias = BTreeMap::new();
    let mut itens = Vec::new();
    for (classe, campos) in classes {
        for (campo, config) in campos {
            let ordem = categorias.entry((config.modulo.as_str(), config.categoria.as_str())).or_insert(config.ordem_da_categoria);
            *ordem = (*ordem).min(config.ordem_da_categoria);
            itens.push((classe.as_str(), campo.as_str(), config));
        }
    }
    itens.sort_unstable_by_key(|(_, _, config)| {
        let grupo = (config.modulo.as_str(), config.categoria.as_str());
        (grupo.0, !grupo.1.is_empty(), categorias.get(&grupo).copied().unwrap_or(u32::MAX), grupo.1, config.ordem, config.ordem_declarada)
    });
    itens
}

fn itens_do_menu() -> Option<&'static [ItemDoMenu<'static>]> {
    static ITENS: OnceLock<Vec<ItemDoMenu<'static>>> = OnceLock::new();
    let classes = catalogo()?;
    Some(ITENS.get_or_init(|| ordenar_opcoes(classes)))
}

fn item_do_menu(indice: u64) -> Option<ItemDoMenu<'static>> {
    itens_do_menu()?.get(indice as u32 as usize).copied()
}

pub(crate) unsafe extern "C" fn tramp_nome_do_catalogo(_ctx: *mut c_void, frame: *mut c_void, out: *mut c_void, _rt: i64) {
    let (args, textos) = rtti::read_params_consuming_with_strings(crate::register::current_native_func(), frame);
    let texto = (|| {
        let indice = usize::try_from(args.get(1)?.0 as i32).ok()?;
        let modulo = match args.get(2)?.0 {
            0 => Some(textos.first()?.as_deref()?),
            _ => None,
        };
        catalogo_completo()?.nome(modulo, indice)
    })();
    crate::register::write_cstring_inline_ret(out, texto.unwrap_or_default());
}

pub(crate) unsafe extern "C" fn tramp_opcoes_contagem(_ctx: *mut c_void, frame: *mut c_void, out: *mut c_void, _rt: i64) {
    rtti::read_params_consuming(crate::register::current_native_func(), frame);
    let quantidade = itens_do_menu().map(<[_]>::len);
    crate::register::write_i32_ret(out, quantidade.map_or(-1, |n| n.min(i32::MAX as usize) as i32));
}

pub(crate) unsafe extern "C" fn tramp_opcao_texto(_ctx: *mut c_void, frame: *mut c_void, out: *mut c_void, _rt: i64) {
    let args = rtti::read_params_consuming(crate::register::current_native_func(), frame);
    let texto = (|| {
        let (classe, campo, config) = item_do_menu(args.first()?.0)?;
        let coluna = args.get(1)?.0;
        Some(match coluna {
            0 => config.modulo.clone(),
            1 => config.rotulo.clone(),
            2 | COLUNA_ROTULO_ENUM_ATUAL => {
                let salvo = crate::configuracao::modconfig_get(&chave_da_opcao(classe, campo));
                let valor = config.valor_efetivo(&salvo);
                if coluna == 2 { valor } else { config.rotulo_enum(valor).unwrap_or_default() }.to_string()
            }
            3 => config.tipo.clone(),
            4 if config.valores_enum.len() <= 12 => config.valores_enum.join(", "),
            5 => bloqueio_da_opcao(catalogo()?, classe, config, crate::configuracao::modconfig_get).unwrap_or_default(),
            6 => config.categoria.clone(),
            7 => config.descricao.clone(),
            8 => config.limites().map(|(min, max)| format!("{min}–{max}")).unwrap_or_default(),
            9 => config.passo_do_menu().unwrap_or_default().to_string(),
            _ => config.escolha_enum_do_menu(coluna).unwrap_or_default().to_string(),
        })
    })().unwrap_or_default();
    crate::register::write_cstring_inline_ret(out, &texto);
}

pub(crate) unsafe extern "C" fn tramp_gravar_opcao_do_menu(_ctx: *mut c_void, frame: *mut c_void, out: *mut c_void, _rt: i64) {
    let (args, textos) = rtti::read_params_consuming_with_strings(crate::register::current_native_func(), frame);
    let escrito = (|| {
        let (classe, campo, config) = item_do_menu(args.first()?.0)?;
        let entrada = textos.get(1)?.as_deref()?;
        if entrada.contains(['\r', '\n']) || bloqueio_da_opcao(catalogo()?, classe, config, crate::configuracao::modconfig_get).is_some() {
            return None;
        }
        let reg = rtti::Registry::obtain()?;
        let novo = codificar_opcao(&reg, config, entrada)?;
        let chave = chave_da_opcao(classe, campo);
        let salvo = crate::configuracao::modconfig_get(&chave);
        let atual = config.valor_efetivo(&salvo);
        let mudou = codificar_opcao(&reg, config, atual) != Some(novo);
        if mudou && !config.respeita_passo_do_menu(atual, entrada) {
            return None;
        }
        if mudou {
            ouvintes::solicitar_alteracao(&config.modulo, classe, campo);
        }
        if !crate::configuracao::modconfig_set(&chave, &format!("v:{entrada}")) {
            return None;
        }
        atualizar_padrao(classe_configurada(&reg, classe), campo, novo);
        ouvintes::entregar_alteracao(&reg, std::ptr::null_mut(), classe, campo, config, entrada, mudou);
        Some(())
    })();
    crate::register::write_bool_ret(out, escrito.is_some());
}

unsafe fn editar_opcao(frame: *mut c_void, salvar: bool) -> Option<()> {
    let mut textos = Vec::new();
    let (_, referencia) = rtti::read_params_consuming_retendo_ref(
        crate::register::current_native_func(), frame, 0, Some(&mut textos),
    );
    let referencia = referencia?;
    let alvo = referencia.objeto();
    let classe = textos.get(1)?.as_deref()?;
    let campo = textos.get(2)?.as_deref()?;
    let entrada = textos.get(3)?.as_deref()?;
    if salvar && entrada.contains(['\r', '\n']) {
        return None;
    }
    let configuracao = catalogo()?.get(classe)?.get(campo)?;
    let reg = rtti::Registry::obtain()?;
    let classe_do_campo = classe_compativel(&reg, rtti::class_of(alvo), classe)?;
    let mut escrita = preparar_escrita(&reg, alvo, classe_do_campo, campo, configuracao, entrada)?;
    let aplicada = if salvar {
        let mudou = escrita.mudou();
        if mudou {
            ouvintes::solicitar_alteracao(&configuracao.modulo, classe, campo);
            escrita = preparar_escrita(&reg, alvo, classe_do_campo, campo, configuracao, entrada)?;
        }
        let chave = chave_da_opcao(classe, campo);
        if !escrita.aplicar_e_salvar(entrada, |valor| crate::configuracao::modconfig_set(&chave, valor)) {
            return None;
        }
        atualizar_padrao(classe_do_campo, campo, (escrita.tipo, escrita.valor, escrita.largura as u32));
        ouvintes::entregar_alteracao(&reg, alvo, classe, campo, configuracao, entrada, mudou);
        true
    } else {
        escrita.aplicar()
    };
    aplicada.then_some(())
}

pub(crate) unsafe extern "C" fn tramp_aplicar_opcao(_ctx: *mut c_void, frame: *mut c_void, out: *mut c_void, _rt: i64) {
    crate::register::write_bool_ret(out, editar_opcao(frame, false).is_some());
}

pub(crate) unsafe extern "C" fn tramp_salvar_opcao(_ctx: *mut c_void, frame: *mut c_void, out: *mut c_void, _rt: i64) {
    crate::register::write_bool_ret(out, editar_opcao(frame, true).is_some());
}

unsafe fn restaurar_opcoes(alvo: *mut c_void) -> Option<i32> {
    if !rtti::sane(alvo) {
        return None;
    }
    let reg = rtti::Registry::obtain()?;
    let classe_do_alvo = rtti::class_of(alvo);
    let persistido = crate::configuracao::modconfig_snapshot()?;
    let mut restauradas = 0;
    for (classe, campos) in catalogo()? {
        let Some(classe_do_campo) = classe_compativel(&reg, classe_do_alvo, classe) else { continue };
        for (campo, configuracao) in campos {
            let texto = crate::configuracao::config_get_from(&persistido, &chave_da_opcao(classe, campo));
            let Some(entrada) = configuracao.valor_persistido(&texto) else { continue };
            if preparar_escrita(&reg, alvo, classe_do_campo, campo, configuracao, entrada).is_some_and(|escrita| escrita.aplicar()) {
                restauradas += 1;
            }
        }
    }
    Some(restauradas)
}

pub(crate) unsafe extern "C" fn tramp_restaurar_opcoes(_ctx: *mut c_void, frame: *mut c_void, out: *mut c_void, _rt: i64) {
    let (_, referencia) = rtti::read_params_consuming_retendo_ref(crate::register::current_native_func(), frame, 0, None);
    let restauradas = referencia.as_ref().and_then(|alvo| restaurar_opcoes(alvo.objeto())).unwrap_or(-1);
    crate::register::write_i32_ret(out, restauradas);
}

#[cfg(feature = "devtools")]
pub(crate) fn registrar_no_log() -> Result<(), String> {
    let blob = cache_compilado()?;
    let configuracoes = ler(&blob)?;
    crate::log_dev!("[modsettings] {} opções no cache compilado", configuracoes.len());
    for c in configuracoes {
        let categoria = c.atributos.iter().find_map(|(chave, valor)| (*chave == "ModSettings.category").then_some(*valor)).unwrap_or("");
        crate::log_dev!("[modsettings] {} / {}: {}.{} ({}) {:?}", c.modulo, categoria, c.classe, c.campo, c.tipo, c.valores_iniciais);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn falha_ao_carregar_opcoes_permite_tentar_novamente() {
        let catalogo = OnceLock::new();
        assert!(carregar_catalogo(&catalogo, || Err("cache indisponível".into())).is_none());
        assert!(catalogo.get().is_none());
        assert!(carregar_catalogo(&catalogo, || Ok(CatalogoDeOpcoes::default())).is_some_and(|c| c.classes.is_empty()));
        assert!(carregar_catalogo(&catalogo, || panic!("o catálogo válido já foi carregado")).is_some());
    }

    #[test]
    #[ignore = "requer a fixture compilada com os atributos de catálogo ModSettings"]
    fn consultas_usam_as_categorias_do_menu_e_listam_mod_sem_opcoes_suportadas() {
        let arquivo = std::env::var_os("BWMS_PROVA_CATALOGO_MODSETTINGS").expect("informe a fixture compilada");
        let blob = super::super::blob::ler(std::path::Path::new(&arquivo)).unwrap();
        let catalogo = indexar_campos(&blob).unwrap();
        let mods: Vec<_> = (0..).map_while(|i| catalogo.nome(None, i)).collect();
        assert_eq!(mods, ["Mais grupos", "Prova apenas tipo ignorado", "Prova de ordem"]);
        let categorias = |modulo| (0..).map_while(|i| catalogo.nome(Some(modulo), i)).collect::<Vec<_>>();
        assert_eq!(categorias("Prova de ordem"), ["Categoria sem ordem", "Categoria ordem um"]);
        assert_eq!(categorias("Mais grupos"), ["Categoria, original", "Outra categoria"]);
        assert!(categorias("Prova apenas tipo ignorado").is_empty());
        assert!(categorias("Mod não instalado").is_empty());
    }

    fn opcao(t: &str, inicial: &str, dependencia: Option<&str>) -> CampoConfiguravel {
        CampoConfiguravel {
            modulo: "Mod".into(),
            categoria: String::new(),
            ordem_da_categoria: u32::MAX,
            ordem: u32::MAX,
            ordem_declarada: 0,
            rotulo: "Opção principal".into(),
            descricao: String::new(),
            inicial: inicial.into(),
            valores_enum: Vec::new(),
            rotulos_enum: BTreeMap::new(),
            dependencia: dependencia.map(str::to_string),
            tipo: t.into(),
            minimo: None,
            maximo: None,
            passo: None,
        }
    }

    #[test]
    fn menu_agrupa_mod_e_respeita_a_ordem_das_categorias_e_opcoes() {
        let mut classes = CamposPorClasse::new();
        for (classe, campo, modulo, categoria, cat_ordem, ordem, declaracao) in [
            ("Z", "principal", "B", "", u32::MAX, 0, 0),
            ("A", "ordem_7", "A", "Segunda", 7, 0, 1),
            ("Z", "ordem_2", "A", "Primeira", 2, 10, 2),
            ("B", "ordem_1", "A", "Primeira", u32::MAX, 1, 3),
            ("C", "sem_categoria", "A", "", u32::MAX, 0, 4),
            ("W", "sem_ordem_b", "A", "Primeira", u32::MAX, u32::MAX, 6),
            ("X", "sem_ordem_a", "A", "Primeira", u32::MAX, u32::MAX, 5),
        ] {
            let mut config = opcao("Bool", "false", None);
            config.modulo = modulo.into();
            config.categoria = categoria.into();
            config.ordem_da_categoria = cat_ordem;
            config.ordem = ordem;
            config.ordem_declarada = declaracao;
            classes.entry(classe.into()).or_default().insert(campo.into(), config);
        }
        let campos: Vec<_> = ordenar_opcoes(&classes).into_iter().map(|(_, campo, _)| campo).collect();
        assert_eq!(campos, ["sem_categoria", "ordem_1", "ordem_2", "sem_ordem_a", "sem_ordem_b", "ordem_7", "principal"]);
    }

    #[test]
    fn atalhos_usam_enum_persistido_e_preservam_nomes_ambiguos() {
        let mut classes = CamposPorClasse::new();
        let mut tecla = opcao("EInputKey", "EInputKey.IK_A", None);
        tecla.valores_enum = vec!["IK_A".into(), "IK_F8".into()];
        let mut outra = opcao("EInputKey", "IK_A", None);
        outra.valores_enum = tecla.valores_enum.clone();
        let campos = classes.entry("UI.Options".into()).or_default();
        campos.insert("CameraKey".into(), tecla);
        campos.insert("SharedKey".into(), outra);
        let mut outra = opcao("EInputKey", "IK_F8", None);
        outra.valores_enum = vec!["IK_F8".into()];
        classes.entry("Another.Options".into()).or_default().insert("SharedKey".into(), outra);
        let configuradas = teclas_configuradas(&classes, |chave| {
            if chave == "modsettings.UI.Options.CameraKey" { "v:EInputKey.IK_F8".into() } else { String::new() }
        });
        assert_eq!(configuradas, BTreeMap::from([("CameraKey".into(), "IK_F8".into())]));
        let configuradas = teclas_configuradas(&classes, |_| "v:EInputKey.IK_Removed".into());
        assert_eq!(configuradas, BTreeMap::from([("CameraKey".into(), "IK_A".into())]));
    }

    #[test]
    fn dependencia_usa_valor_salvo_ou_valor_inicial() {
        let mut classes = CamposPorClasse::new();
        classes.entry("UI.Opcoes".into()).or_default().insert("active".into(), opcao("Bool", "false", None));
        let dependente = opcao("Float", "0", Some("active"));
        assert_eq!(bloqueio_da_opcao(&classes, "UI.Opcoes", &dependente, |_| String::new()).as_deref(), Some("Opção principal = true"));
        assert_eq!(bloqueio_da_opcao(&classes, "UI.Opcoes", &dependente, |chave| {
            assert_eq!(chave, "modsettings.UI.Opcoes.active");
            "v:true".into()
        }), None);
    }

    #[test]
    fn dependencia_considera_o_padrao_quando_o_valor_salvo_sai_da_faixa() {
        let mut classes = CamposPorClasse::new();
        let mut nivel = opcao("Int32", "3", None);
        nivel.maximo = Some("5".into());
        classes.entry("UI.Opcoes".into()).or_default().insert("level".into(), nivel);
        let dependente = opcao("Bool", "false", Some("level = 3"));
        assert_eq!(bloqueio_da_opcao(&classes, "UI.Opcoes", &dependente, |_| "v:9".into()), None);
        assert!(bloqueio_da_opcao(&classes, "UI.Opcoes", &dependente, |_| "v:4".into()).is_some());
    }

    #[test]
    fn dependencia_qualificada_resolve_enum_e_respeita_o_mod() {
        let mut classes = CamposPorClasse::new();
        let mut modo = opcao("UI.Detail", "Detail.Full", None);
        modo.valores_enum = vec!["Basic".into(), "Full".into()];
        classes.entry("UI.Opcoes".into()).or_default().insert("detail".into(), modo);
        let dependente = opcao("Bool", "false", Some("UI.Opcoes.detail = Full"));
        assert_eq!(bloqueio_da_opcao(&classes, "Outra", &dependente, |_| String::new()), None);
        assert!(bloqueio_da_opcao(&classes, "Outra", &dependente, |_| "v:Basic".into()).is_some());
        assert!(bloqueio_da_opcao(&classes, "Outra", &dependente, |_| "v:UI.Detail.Basic".into()).is_some());
        assert_eq!(bloqueio_da_opcao(&classes, "Outra", &dependente, |_| "v:UI.Detail.Removed".into()), None);
        assert_eq!(classes["UI.Opcoes"]["detail"].valor_efetivo("v:Removed"), "Detail.Full");
        let mut outro_mod = dependente;
        outro_mod.modulo = "Outro mod".into();
        assert!(resolver_dependencia(&classes, "Outra", &outro_mod).is_none());
    }

    #[test]
    fn leitura_recusa_contagem_e_texto_truncados() {
        assert!(propriedades(&mut &[0xff; 12][..]).is_err());
        assert!(propriedades(&mut &[1, 0, 0, 0, 9, 0, b'A', 0][..]).is_err());
    }

    #[test]
    fn valor_respeita_tipo_e_limites_da_declaracao() {
        let campo = |tipo: &str, minimo: Option<&str>, maximo: Option<&str>| CampoConfiguravel {
            modulo: "Mod".to_string(),
            categoria: String::new(),
            ordem_da_categoria: u32::MAX,
            ordem: u32::MAX,
            ordem_declarada: 0,
            rotulo: String::new(),
            descricao: String::new(),
            inicial: String::new(),
            valores_enum: Vec::new(),
            rotulos_enum: BTreeMap::new(),
            dependencia: None,
            tipo: tipo.to_string(),
            minimo: minimo.map(str::to_string),
            maximo: maximo.map(str::to_string),
            passo: None,
        };
        let inteiro = campo("Int32", Some("-2"), Some("8"));
        assert_eq!(inteiro.valor_numerico("-2"), Some((0xffff_fffe, 4)));
        assert_eq!(inteiro.valor_numerico("9"), None);
        assert_eq!(inteiro.valor_numerico("1.5"), None);
        assert_eq!(inteiro.limites(), Some(("-2", "8")));
        assert_eq!(campo("Float", None, None).limites(), Some(("0.0", "1.0")));
        assert_eq!(campo("Bool", None, None).limites(), None);
        assert_eq!(campo("Float", None, None).valor_numerico("NaN"), None);
        assert_eq!(campo("Uint32", None, None).valor_numerico("3"), Some((3, 4)));
        assert_eq!(campo("Uint32", None, None).valor_numerico("-1"), None);
        assert_eq!(campo("Bool", None, None).valor_numerico("true"), Some((1, 1)));
        assert_eq!(membro_do_enum("Mod.DetailLevel", "DetailLevel.Full"), Some("Full"));
        assert_eq!(membro_do_enum("Mod.DetailLevel", "Other.Full"), None);
    }

    #[test]
    fn menu_considera_incrementos_sem_invalidar_os_valores_ja_gravados() {
        let mut inteiro = opcao("Int32", "50", None);
        inteiro.minimo = Some("50".into());
        inteiro.maximo = Some("510".into());
        inteiro.passo = Some("25".into());
        assert!(inteiro.valor_numerico("76").is_some());
        assert!(!inteiro.respeita_passo_do_menu("50", "76"));
        for v in ["50", "75", "500", "510"] {
            assert!(inteiro.respeita_passo_do_menu("50", v), "{v}");
        }
        let mut decimal = opcao("Float", "0.1", None);
        decimal.minimo = Some("0.1".into());
        decimal.passo = Some("0.05".into());
        assert!(decimal.respeita_passo_do_menu("0.1", "0.15"));
        assert!(decimal.respeita_passo_do_menu("0.1", "0.95"));
        assert!(!decimal.respeita_passo_do_menu("0.1", "0.951"));
        decimal.passo = Some("NaN".into());
        assert_eq!(decimal.passo_do_menu(), None);
    }

    #[test]
    fn menu_aceita_incrementos_a_partir_do_valor_atual_e_do_maximo() {
        let mut inteiro = opcao("Int32", "56", None);
        inteiro.minimo = Some("50".into());
        inteiro.maximo = Some("510".into());
        inteiro.passo = Some("25".into());
        assert!(inteiro.respeita_passo_do_menu("56", "81"));
        assert!(inteiro.respeita_passo_do_menu("56", "485"));
        assert!(!inteiro.respeita_passo_do_menu("56", "82"));

        let mut decimal = opcao("Float", "0.13", None);
        decimal.maximo = Some("0.99".into());
        decimal.passo = Some("0.05".into());
        assert!(decimal.respeita_passo_do_menu("0.13", "0.18"));
        assert!(decimal.respeita_passo_do_menu("0.13", "0.94"));
        assert!(!decimal.respeita_passo_do_menu("0.13", "0.181"));
    }

    #[test]
    fn menu_expoe_todos_os_membros_de_enums_longos() {
        let mut config = opcao("EInputKey", "IK_A", None);
        config.valores_enum = ('A'..='Z').map(|tecla| format!("IK_{tecla}")).collect();
        config.rotulos_enum.insert("IK_M".into(), "Tecla M, rótulo do mod".into());

        for (indice, membro) in config.valores_enum.iter().enumerate() {
            let coluna = PRIMEIRA_COLUNA_ESCOLHA_ENUM + 2 * indice as u64;
            assert_eq!(config.escolha_enum_do_menu(coluna), Some(membro.as_str()));
        }
        assert_eq!(config.escolha_enum_do_menu(PRIMEIRA_COLUNA_ESCOLHA_ENUM + 25), Some("Tecla M, rótulo do mod"));
        assert_eq!(config.escolha_enum_do_menu(PRIMEIRA_COLUNA_ESCOLHA_ENUM + 27), None);
        assert_eq!(config.escolha_enum_do_menu(PRIMEIRA_COLUNA_ESCOLHA_ENUM + 52), None);
        assert_eq!(config.escolha_enum_do_menu(u64::MAX), None);
    }

    #[test]
    #[ignore = "requer um cache compilado com o exemplo de enum do Mod Settings"]
    fn enum_documentado_tem_rotulos_no_menu() {
        let arquivo = std::env::var_os("BWMS_PROVA_MENU_ENUM").expect("informe o cache compilado de teste");
        let blob = super::super::blob::ler(std::path::Path::new(&arquivo)).unwrap();
        let campos = ler(&blob).unwrap();
        let campo = campos.iter().find(|c| c.classe.ends_with("ExemploDeOpcoes") && c.campo == "setting").unwrap();
        assert!(campo.atributos.contains(&("ModSettings.displayValues.OptionA", "UI-ModSetting-OptionA")));
        assert!(campo.atributos.contains(&("ModSettings.displayValues.OptionB", "Fixed Option B")));
        let classes = indexar_campos(&blob).unwrap().classes;
        let config = &classes[campo.classe]["setting"];
        assert_eq!(config.valores_enum, ["OptionA", "OptionB", "OptionC"]);
        assert_eq!(config.rotulo_enum(&config.inicial), Some("UI-ModSetting-OptionA"));
        assert_eq!(config.valor_efetivo("v:OptionB"), "OptionB");
        assert_eq!(config.valor_efetivo("v:OptionRemoved"), config.inicial);
        let escolhas = (PRIMEIRA_COLUNA_ESCOLHA_ENUM..PRIMEIRA_COLUNA_ESCOLHA_ENUM + 7)
            .map(|coluna| config.escolha_enum_do_menu(coluna))
            .collect::<Vec<_>>();
        assert_eq!(escolhas, [
            Some("OptionA"), Some("UI-ModSetting-OptionA"),
            Some("OptionB"), Some("Fixed Option B"),
            Some("OptionC"), None,
            None,
        ]);
        let com_virgula = &classes[campo.classe]["settingWithComma"];
        assert_eq!(com_virgula.escolha_enum_do_menu(PRIMEIRA_COLUNA_ESCOLHA_ENUM + 2), Some("OptionB"));
        assert_eq!(com_virgula.escolha_enum_do_menu(PRIMEIRA_COLUNA_ESCOLHA_ENUM + 3), Some("Fixed Option B, with comma"));
        assert_eq!(com_virgula.rotulo_enum(&com_virgula.inicial), Some("Fixed Option B, with comma"));
    }

    #[test]
    #[ignore = "requer um cache compilado com o Virtual Atelier"]
    fn virtual_atelier_tem_descricao_e_limites_no_catalogo() {
        let arquivo = std::env::var_os("BWMS_PROVA_MENU_CONFIG").expect("informe o cache compilado de teste");
        let blob = super::super::blob::ler(std::path::Path::new(&arquivo)).unwrap();
        let classes = indexar_campos(&blob).unwrap().classes;
        let cfg = classes.values().find_map(|campos| campos.get("paginationPageSize")).unwrap();
        assert_eq!(cfg.modulo, "Virtual Atelier");
        assert_eq!(cfg.descricao, "VA-Store-Page-Size-Desc");
        assert_eq!(cfg.limites(), Some(("50", "500")));
        assert_eq!(cfg.passo_do_menu(), Some("25"));
        assert!(cfg.respeita_passo_do_menu("50", "75") && !cfg.respeita_passo_do_menu("50", "76"));
        assert!(cfg.valor_numerico("50").is_some() && cfg.valor_numerico("500").is_some());
        assert!(cfg.valor_numerico("49").is_none() && cfg.valor_numerico("501").is_none());
    }

    #[test]
    fn salvar_padrao_escalar_altera_so_a_variante_do_campo() {
        unsafe extern "C" fn atribuir(_tipo: *mut c_void, destino: *mut c_void, origem: *const c_void) {
            unsafe { destino.cast::<u32>().write(origem.cast::<u32>().read()) };
        }
        let mut vt = [0usize; 12];
        vt[0x58 / 8] = atribuir as *const () as usize;
        let mut tipo = [vt.as_ptr() as usize];
        let tipo = tipo.as_mut_ptr().cast::<c_void>();
        let mut variante = [tipo as usize | 1, 5, 0];
        let chaves = [crate::cname::cname("outra"), crate::cname::cname("tamanho")];
        let valores = [0usize, variante.as_mut_ptr() as usize];
        let mut classe = [0usize; 0x178 / 8];
        classe[0x158 / 8..].copy_from_slice(&[chaves.as_ptr() as usize, 2 | 2 << 32, valores.as_ptr() as usize, 2 | 2 << 32]);
        let classe = classe.as_mut_ptr().cast::<c_void>();
        assert!(!unsafe { atualizar_padrao(classe, "ausente", (tipo, 12, 4)) });
        assert!(!unsafe { atualizar_padrao(classe, "tamanho", (std::ptr::null_mut(), 12, 4)) });
        assert_eq!(variante[1], 5);
        assert!(unsafe { atualizar_padrao(classe, "tamanho", (tipo, 12, 4)) });
        assert_eq!(variante, [tipo as usize | 1, 12, 0]);
    }

    #[test]
    fn erro_ao_salvar_restaura_o_valor_do_objeto() {
        unsafe extern "C" fn atribuir(_tipo: *mut c_void, destino: *mut c_void, origem: *const c_void) {
            destino.cast::<u32>().write(origem.cast::<u32>().read());
        }

        let mut slots = [0usize; 12];
        slots[0x58 / 8] = atribuir as *const () as usize;
        let mut tipo = slots.as_mut_ptr();
        let mut valor = 3u32;
        let escrita = EscritaDeOpcao {
            destino: (&mut valor as *mut u32).cast(),
            tipo: (&mut tipo as *mut *mut usize).cast(),
            valor: 7,
            largura: 4,
        };
        assert!(!unsafe { escrita.aplicar_e_salvar("7", |_| false) });
        assert_eq!(valor, 3);
        assert!(unsafe { escrita.aplicar_e_salvar("7", |texto| texto == "v:7") });
        assert_eq!(valor, 7);
    }
}
