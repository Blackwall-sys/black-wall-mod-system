//! Descobre quais penteados originais um archive substitui diretamente no Cyberpunk.

use super::archive::Archive;
use std::collections::HashSet;
use std::path::Path;

use bwms_primitives::slots_cabelo::{self, Corpo};

fn descrever(recursos: &HashSet<u64>) -> Vec<String> {
    slots_cabelo::detectar(|hash| recursos.contains(&hash))
        .map(|alvo| {
            let corpo = match alvo.corpo {
                Corpo::Feminino => "V feminina",
                Corpo::Masculino => "V masculino",
            };
            let perspectiva = match (alvo.primeira_pessoa, alvo.terceira_pessoa) {
                (true, true) => "primeira e terceira pessoa",
                (true, false) => "primeira pessoa",
                _ => "terceira pessoa",
            };
            let i = alvo.indice;
            format!("{corpo}, penteado {:02} (índice {i}), {perspectiva}", i + 1)
        })
        .collect()
}

pub(super) fn executar(args: &[String]) -> Result<(), String> {
    if args.is_empty() {
        return Err("uso: bwms archive slots-cabelo <mod.archive> [outro.archive...]".into());
    }
    let mut resultados = Vec::with_capacity(args.len());
    for caminho in args {
        let archive = Archive::open(Path::new(caminho)).map_err(|e| format!("{caminho}: {e}"))?;
        if !archive.crc_ok {
            return Err(format!(
                "{caminho}: o checksum do índice do .archive é inválido"
            ));
        }
        let recursos = archive.entries.iter().map(|e| e.name_hash).collect();
        resultados.push((caminho, descrever(&recursos)));
    }
    println!("Penteados originais do Cyberpunk 2.5.0 e da Steam 2.51");
    for (caminho, achados) in resultados {
        println!("{caminho}");
        if achados.is_empty() {
            println!("  Nenhuma substituição direta dos recursos .app do catálogo.");
        }
        for achado in achados {
            println!("  {achado}");
        }
    }
    Ok(())
}

pub(super) fn mover(args: &[String]) -> Result<(), String> {
    let [entrada, corpo, origem, destino, saida] = args else {
        return Err("uso: bwms archive mover-cabelo <entrada.archive> <feminino|masculino> <origem> <destino> <saida.archive>".into());
    };
    let corpo = match corpo.as_str() {
        "feminino" => Corpo::Feminino,
        "masculino" => Corpo::Masculino,
        _ => return Err("use feminino ou masculino".into()),
    };
    let indice = |texto: &str| {
        texto
            .parse::<usize>()
            .ok()
            .and_then(|i| i.checked_sub(1))
            .ok_or_else(|| {
                format!("slot inválido {texto:?}. Use o número exibido no menu, a partir de 1")
            })
    };
    let (origem, destino) = (indice(origem)?, indice(destino)?);
    if origem == destino {
        return Err("escolha slots diferentes para origem e destino".into());
    }
    let recursos = |idx| {
        slots_cabelo::recursos_do_slot(corpo, idx).ok_or_else(|| {
            format!(
                "o slot {} não tem recursos .app no catálogo do jogo",
                idx + 1
            )
        })
    };
    let (origem_tpp, origem_fpp) = recursos(origem)?;
    let (destino_tpp, destino_fpp) = recursos(destino)?;
    let archive = Archive::open(Path::new(entrada)).map_err(|e| format!("{entrada}: {e}"))?;
    let novos = super::troca_de_indice::copiar_com_novas_chaves(
        &archive,
        Path::new(saida),
        [(origem_tpp, destino_tpp), (origem_fpp, destino_fpp)],
        corpo == Corpo::Masculino && destino == 31,
    )?;
    println!("Cópia criada em {saida}");
    for resultado in descrever(&novos.into_iter().collect()) {
        println!("  {resultado}");
    }
    Ok(())
}
