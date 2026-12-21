//! Tags herdadas na consulta de roupas e no registro de máscaras dos componentes.

use std::{cell::UnsafeCell, thread::LocalKey};

use bwms_primitives::dynarray::{DynArray, TAMANHO};

use crate::jogo::aparencia::APPDEF_VISUALTAGS_OFF;

const MAX_TAGS_POR_LISTA: usize = 256;

struct TagsDaConsulta {
    cabecalho: [u64; 2],
    tags: [u64; 2 * MAX_TAGS_POR_LISTA],
}

impl TagsDaConsulta {
    const VAZIO: Self = Self { cabecalho: [0; 2], tags: [0; 2 * MAX_TAGS_POR_LISTA] };
}

// Os caminhos podem rodar na mesma thread. A lista de um não sobrescreve a do outro.
thread_local! {
    static TAGS_DA_CONSULTA: UnsafeCell<TagsDaConsulta> = const { UnsafeCell::new(TagsDaConsulta::VAZIO) };
    static TAGS_DAS_MASCARAS: UnsafeCell<TagsDaConsulta> = const { UnsafeCell::new(TagsDaConsulta::VAZIO) };
}

enum UsoDasTags {
    Consulta,
    Mascaras,
}

unsafe fn copiar_tags(lista: DynArray, destino: &mut [u64]) -> Option<usize> {
    let n = lista.size as usize;
    if !lista.estrutura_valida() || n > MAX_TAGS_POR_LISTA || n > destino.len() {
        return None;
    }
    if n != 0 {
        let bytes = std::slice::from_raw_parts_mut(destino.as_mut_ptr().cast(), n * size_of::<u64>());
        if !crate::memoria::read_chunk(lista.entries as usize, bytes) {
            return None;
        }
    }
    Some(n)
}

fn juntar_tags(tags: &mut [u64], diretas: usize, herdadas: usize) -> usize {
    let mut n = diretas;
    for i in diretas..diretas + herdadas {
        let tag = tags[i];
        if tag != 0 && !tags[..n].contains(&tag) {
            tags[n] = tag;
            n += 1;
        }
    }
    n
}

/// Os laços nativos consomem a lista antes de a thread voltar a este ponto no mesmo caminho.
unsafe fn tags_combinadas(
    definicao: *const u8,
    slot: &'static LocalKey<UnsafeCell<TagsDaConsulta>>,
    uso: UsoDasTags,
) -> *const u8 {
    let diretas_ptr = definicao.wrapping_add(APPDEF_VISUALTAGS_OFF);
    let mut cabecalhos = [0; 2 * TAMANHO];
    if !crate::memoria::read_chunk(diretas_ptr as usize, &mut cabecalhos) {
        return diretas_ptr;
    }
    let Some(diretas) = DynArray::decodificar(&cabecalhos, 0) else { return diretas_ptr };
    let Some(herdadas) = DynArray::decodificar(&cabecalhos, TAMANHO) else { return diretas_ptr };
    if herdadas.size == 0 {
        return diretas_ptr;
    }

    slot.try_with(|slot| {
        let buffer = &mut *slot.get();
        let (primeiras, seguintes) = match uso {
            UsoDasTags::Consulta => (diretas, herdadas),
            // O ArchiveXL registra as herdadas primeiro. Uma tag direta repetida depois
            // de outra máscara precisa ser reaplicada na ordem em que veio no .app.
            UsoDasTags::Mascaras => (herdadas, diretas),
        };
        let Some(n) = copiar_tags(primeiras, &mut buffer.tags) else { return diretas_ptr };
        let Some(m) = copiar_tags(seguintes, &mut buffer.tags[n..]) else { return diretas_ptr };
        let total = match uso {
            UsoDasTags::Consulta => {
                let total = juntar_tags(&mut buffer.tags, n, m);
                if total == n {
                    return diretas_ptr;
                }
                total
            }
            UsoDasTags::Mascaras => n + m,
        };
        buffer.cabecalho = [buffer.tags.as_ptr() as u64, (total as u64) | ((total as u64) << 32)];
        buffer.cabecalho.as_ptr().cast()
    }).unwrap_or(diretas_ptr)
}

unsafe extern "C" fn tags_para_consulta(definicao: *const u8) -> *const u8 {
    tags_combinadas(definicao, &TAGS_DA_CONSULTA, UsoDasTags::Consulta)
}

unsafe extern "C" fn tags_para_mascaras(definicao: *const u8) -> *const u8 {
    tags_combinadas(definicao, &TAGS_DAS_MASCARAS, UsoDasTags::Mascaras)
}

pub(crate) unsafe fn instalar() {
    // Pontos confirmados de GetVisualTags e RegisterComponentOverrides. Cada um
    // chama o getter da definição e uma função vazia antes de ler a TagList.
    let pontos = match crate::game_build() {
        crate::GameBuild::Steam => [
            (0x01cc_93bc, [0x97ec_2de8, 0x948c_f2ba, 0xb940_0c08, 0x3400_0468]),
            (0x01cc_9d08, [0x97ec_2b95, 0x948c_f067, 0xb940_0c08, 0x3400_04c8]),
        ],
        crate::GameBuild::Steam251 => [
            (0x04d7_ad44, [0x97f1_ad97, 0x9730_0f81, 0xb940_0c08, 0x3400_0468]),
            (0x04d7_b690, [0x97f1_ab44, 0x9730_0d2e, 0xb940_0c08, 0x3400_04c8]),
        ],
        crate::GameBuild::Gog => [
            (0x03b4_195c, [0x97bf_4397, 0x9775_6b60, 0xb940_0c08, 0x3400_0468]),
            (0x03b4_22a8, [0x97bf_4144, 0x9775_690d, 0xb940_0c08, 0x3400_04c8]),
        ],
        _ => return,
    };
    let destinos = [
        ("consulta", tags_para_consulta as *const std::ffi::c_void),
        ("máscaras", tags_para_mascaras as *const std::ffi::c_void),
    ];
    let base = crate::game_base();
    for ((offset, esperado), (nome, destino)) in pontos.into_iter().zip(destinos) {
        let alvo = (base + offset) as *mut std::ffi::c_void;
        if !crate::ganchos::substituir_duas_chamadas(alvo, esperado, destino) {
            crate::log(&format!("[roupas] tags herdadas indisponíveis em {nome}: ponto nativo não ajustado"));
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::jogo::aparencia::APPDEF_INHERITED_VISUALTAGS_OFF;

    #[test]
    fn mascaras_reaplicam_tags_diretas_depois_das_herdadas() {
        let diretas = [24u64, 12];
        let herdadas = [24u64, 35];
        let mut definicao = [0u64; (APPDEF_INHERITED_VISUALTAGS_OFF + TAMANHO) / 8];
        let i = APPDEF_VISUALTAGS_OFF / 8;
        definicao[i..i + 4].copy_from_slice(&[
            diretas.as_ptr() as u64, 2 | (2 << 32),
            herdadas.as_ptr() as u64, 2 | (2 << 32),
        ]);
        let ptr = definicao.as_ptr().cast();
        let mascaras = unsafe { tags_para_mascaras(ptr) };
        let consulta = unsafe { tags_para_consulta(ptr) };
        assert_ne!(mascaras, consulta);
        let cabecalho = unsafe { &*mascaras.cast::<[u64; 2]>() };
        assert_eq!(cabecalho[1], 4 | (4 << 32));
        assert_eq!(unsafe { std::slice::from_raw_parts(cabecalho[0] as *const u64, 4) }, &[24, 35, 24, 12]);

        definicao[i + 1] = 0;
        let cabecalho = unsafe { &*tags_para_mascaras(definicao.as_ptr().cast()).cast::<[u64; 2]>() };
        assert_eq!(cabecalho[1], 2 | (2 << 32));
        assert_eq!(unsafe { std::slice::from_raw_parts(cabecalho[0] as *const u64, 2) }, &herdadas);
    }

    #[test]
    fn consulta_mescla_tags_sem_tocar_nas_listas_do_motor() {
        let diretas = [12u64, 24];
        let herdadas = [24u64, 35, 35, 0, 46];
        let mut definicao = [0u64; (APPDEF_INHERITED_VISUALTAGS_OFF + TAMANHO) / 8];
        let i = APPDEF_VISUALTAGS_OFF / 8;
        definicao[i..i + 4].copy_from_slice(&[
            diretas.as_ptr() as u64, 2 | (2 << 32),
            herdadas.as_ptr() as u64, 5 | (5 << 32),
        ]);
        let antes = definicao;
        let original = unsafe { definicao.as_ptr().add(i) }.cast();
        let combinado = unsafe { tags_para_consulta(definicao.as_ptr().cast()) };
        assert_ne!(original, combinado);
        let cabecalho = unsafe { &*combinado.cast::<[u64; 2]>() };
        assert_eq!(cabecalho[1], 4 | (4 << 32));
        assert_eq!(unsafe { std::slice::from_raw_parts(cabecalho[0] as *const u64, 4) }, &[12, 24, 35, 46]);
        assert_eq!(definicao, antes);

        definicao[i + 3] = 0;
        assert_eq!(unsafe { tags_para_consulta(definicao.as_ptr().cast()) }, original);
        definicao[i + 3] = 2 | (3 << 32);
        assert_eq!(unsafe { tags_para_consulta(definicao.as_ptr().cast()) }, original);
    }
}
