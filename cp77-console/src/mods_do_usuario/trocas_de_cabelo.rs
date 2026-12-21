use bwms_primitives::json::{self, Valor};
use bwms_primitives::rdar;
use bwms_primitives::slots_cabelo::{self, Corpo};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Component, Path, PathBuf};

pub(super) const ARQUIVO: &str = "bwms-slots-cabelo.json";

#[derive(Clone, Copy)]
pub(super) struct Troca {
    corpo: Corpo,
    origem: usize,
    destino: usize,
    pub pares: [(u64, u64); 2],
    tpp_incompativel: bool,
}

pub(super) fn ler(jogo: &Path) -> Result<BTreeMap<PathBuf, Troca>, String> {
    let caminho = jogo.join(bwms_primitives::PASTA_DO_RUNTIME).join(ARQUIVO);
    let arquivo = match File::open(caminho) {
        Ok(arquivo) => arquivo,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(e) => return Err(e.to_string()),
    };
    let mut texto = String::new();
    const LIMITE: u64 = 1024 * 1024;
    arquivo
        .take(LIMITE + 1)
        .read_to_string(&mut texto)
        .map_err(|e| e.to_string())?;
    if texto.len() as u64 > LIMITE {
        return Err("arquivo de trocas de cabelo acima de 1 MiB".into());
    }
    let Valor::Lista(entradas) = json::ler(&texto)? else {
        return Err("esperada uma lista de trocas".into());
    };
    let mut trocas = BTreeMap::new();
    for (i, entrada) in entradas.iter().enumerate() {
        let erro = |mensagem: &str| format!("entrada {}: {mensagem}", i + 1);
        let Some(Valor::Texto(archive)) = entrada.campo("archive") else {
            return Err(erro("falta archive"));
        };
        let caminho = PathBuf::from(archive);
        if !caminho
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
            || !caminho
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("archive"))
        {
            return Err(erro("archive deve ser um caminho relativo à pasta Mods/"));
        }
        let corpo = match entrada.campo("corpo") {
            Some(Valor::Texto(corpo)) if corpo == "feminino" => Corpo::Feminino,
            Some(Valor::Texto(corpo)) if corpo == "masculino" => Corpo::Masculino,
            _ => return Err(erro("corpo deve ser feminino ou masculino")),
        };
        let indice = |chave| match entrada.campo(chave) {
            Some(Valor::Numero(n)) => n.parse::<usize>().ok().and_then(|n| n.checked_sub(1)),
            _ => None,
        };
        let origem = indice("origem").ok_or_else(|| erro("origem deve ser o número do menu"))?;
        let destino = indice("destino").ok_or_else(|| erro("destino deve ser o número do menu"))?;
        if origem == destino {
            return Err(erro("origem e destino são iguais"));
        }
        let recursos = |i| {
            slots_cabelo::recursos_do_slot(corpo, i)
                .ok_or_else(|| erro("slot sem recursos .app no catálogo 2.5.0"))
        };
        let (tpp, fpp) = recursos(origem)?;
        let (tpp_novo, fpp_novo) = recursos(destino)?;
        let troca = Troca {
            corpo,
            origem,
            destino,
            pares: [(tpp, tpp_novo), (fpp, fpp_novo)],
            tpp_incompativel: corpo == Corpo::Masculino && destino == 31,
        };

        if trocas.insert(caminho, troca).is_some() {
            return Err(erro("archive repetido"));
        }
    }
    Ok(trocas)
}

pub(super) fn indice_remapeado(arquivo: &mut File, troca: &Troca) -> io::Result<(u64, Vec<u8>)> {
    let invalido = |e| io::Error::new(io::ErrorKind::InvalidData, e);
    let mut header = [0; rdar::TAMANHO_DO_CABECALHO];
    arquivo.read_exact(&mut header)?;
    let cab = rdar::cabecalho(&header).ok_or_else(|| invalido("cabeçalho RDAR inválido"))?;
    if cab.versao != 12
        || !cab.indice_cabe(arquivo.metadata()?.len())
        || cab.tamanho_do_indice > 256 * 1024 * 1024
    {
        return Err(invalido("índice RDAR v12 inválido"));
    }
    arquivo.seek(SeekFrom::Start(cab.posicao_do_indice))?;
    let mut indice = vec![0; cab.tamanho_do_indice as usize];
    arquivo.read_exact(&mut indice)?;
    rdar::remapear_indice(&mut indice, troca.pares, troca.tpp_incompativel).map_err(invalido)?;
    Ok((cab.posicao_do_indice, indice))
}

pub(super) fn remapear(arquivo: &mut File, troca: &Troca) -> io::Result<()> {
    let (posicao, indice) = indice_remapeado(arquivo, troca)?;
    arquivo.seek(SeekFrom::Start(posicao))?;
    arquivo.write_all(&indice)?;
    arquivo.sync_all()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct OpcaoDeTroca {
    jogo: PathBuf,
    archives: Vec<PathBuf>,
    corpo: Corpo,
    pub(crate) origem: usize,
    tem_tpp: bool,
}

/// Só oferece uma ação quando o conjunto de arquivos do penteado é inequívoco.
pub(super) fn opcoes(
    jogo: &Path,
    mods: &[(super::pasta_mods::Caminho, String, Vec<PathBuf>)],
) -> BTreeMap<PathBuf, OpcaoDeTroca> {
    use super::pasta_mods::Caminho;
    let raiz = super::pasta_mods::pasta(jogo);
    let mut opcoes = BTreeMap::new();
    for (origem, nome, archives) in mods {
        if *origem != Caminho::Mods {
            continue;
        }
        let mut candidatos = archives.iter().filter_map(|arquivo| {
            let rel = arquivo.strip_prefix(&raiz).ok()?;
            // A configuração é JSON. Uma instalação com nome fora de UTF-8 continua carregando.
            rel.to_str()?;
            let recursos: std::collections::HashSet<_> =
                crate::arquivos_do_jogo::hashes_do_archive(arquivo)?
                    .into_iter()
                    .collect();
            let mut slots = slots_cabelo::detectar(|hash| recursos.contains(&hash));
            Some((rel, slots.next()?, slots.next().is_some()))
        });
        let Some((arquivo, alvo, ambiguo)) = candidatos.next() else {
            continue;
        };
        let mut grupo = vec![arquivo.to_path_buf()];
        let mut tem_tpp = alvo.terceira_pessoa;
        let mut pode_trocar = !ambiguo;
        for (rel, outro, ambiguo) in candidatos {
            pode_trocar &= !ambiguo && outro.corpo == alvo.corpo && outro.indice == alvo.indice;
            grupo.push(rel.to_path_buf());
            tem_tpp |= outro.terceira_pessoa;
        }
        if !pode_trocar {
            continue;
        }
        opcoes.insert(
            raiz.join(nome),
            OpcaoDeTroca {
                jogo: jogo.to_path_buf(),
                archives: grupo,
                corpo: alvo.corpo,
                origem: alvo.indice + 1,
                tem_tpp,
            },
        );
    }
    opcoes
}

impl OpcaoDeTroca {
    pub(crate) fn agendamento(&self) -> Result<(Option<usize>, bool), String> {
        let configuracao = ler(&self.jogo)?;
        let existe = self.archives.iter().any(|a| configuracao.contains_key(a));
        let destino = self
            .archives
            .first()
            .and_then(|a| configuracao.get(a))
            .map(|t| t.destino + 1)
            .filter(|d| {
                self.archives.iter().all(|a| {
                    configuracao.get(a).is_some_and(|t| {
                        t.corpo == self.corpo && t.origem + 1 == self.origem && t.destino + 1 == *d
                    })
                })
            });
        Ok((destino, existe))
    }

    pub(crate) fn destino_valido(&self, numero: i32) -> bool {
        let Some(destino) = usize::try_from(numero).ok().and_then(|n| n.checked_sub(1)) else {
            return false;
        };
        numero as usize != self.origem
            && slots_cabelo::recursos_do_slot(self.corpo, destino).is_some()
            && !(self.corpo == Corpo::Masculino && destino == 31 && self.tem_tpp)
    }

    /// Grava a escolha para o próximo carregamento. None remove só as entradas deste mod.
    pub(crate) fn salvar(&self, numero: Option<i32>) -> Result<(), String> {
        static ESCRITA: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _escrita = ESCRITA
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut trocas = ler(&self.jogo)?;
        let escolha = numero
            .map(|n| {
                if !self.destino_valido(n) {
                    return Err("slot de destino inválido");
                }
                let origem = self.origem - 1;
                let destino = n as usize - 1;
                let (tpp, fpp) = slots_cabelo::recursos_do_slot(self.corpo, origem)
                    .ok_or("slot original inválido")?;
                let (novo_tpp, novo_fpp) = slots_cabelo::recursos_do_slot(self.corpo, destino)
                    .ok_or("slot de destino inválido")?;
                Ok(Troca {
                    corpo: self.corpo,
                    origem,
                    destino,
                    pares: [(tpp, novo_tpp), (fpp, novo_fpp)],
                    tpp_incompativel: self.corpo == Corpo::Masculino && destino == 31,
                })
            })
            .transpose()?;
        for archive in &self.archives {
            if let Some(troca) = &escolha {
                trocas.insert(archive.clone(), *troca);
            } else {
                trocas.remove(archive);
            }
        }
        let mut linhas = Vec::with_capacity(trocas.len());
        for (arq, troca) in &trocas {
            let arq = json::texto(arq.to_str().ok_or("archive não pode ser gravado no JSON")?);
            let corpo = match troca.corpo {
                Corpo::Feminino => "feminino",
                Corpo::Masculino => "masculino",
            };
            linhas.push(format!(
                "  {{\"archive\":{arq},\"corpo\":\"{corpo}\",\"origem\":{},\"destino\":{}}}",
                troca.origem + 1,
                troca.destino + 1
            ));
        }
        let caminho = self
            .jogo
            .join(bwms_primitives::PASTA_DO_RUNTIME)
            .join(ARQUIVO);
        let doc = format!("[\n{}\n]\n", linhas.join(",\n"));
        bwms_primitives::instalacao::theme::gravar_atomico(&caminho, doc.as_bytes())
            .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
pub(crate) fn opcao_de_teste(jogo: &Path) -> OpcaoDeTroca {
    OpcaoDeTroca {
        jogo: jogo.to_path_buf(),
        archives: vec!["Cabelo/estilo.archive".into()],
        corpo: Corpo::Feminino,
        origem: 10,
        tem_tpp: true,
    }
}
