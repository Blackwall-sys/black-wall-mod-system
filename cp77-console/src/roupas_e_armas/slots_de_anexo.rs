//! Consulta de ocupação dos slots filhos declarados por mods.

use bwms_primitives::tweak_db_id_chave;
use crate::ganchos::{instalar_com_threads_paradas, original_publicado};
use crate::jogo::anexos::SLOT_CARREGANDO_ITEM_VM;
use crate::register::{com_trava_de_leitura, dynarray_coerente, dynarray_em};
use std::ffi::c_void;
use std::sync::atomic::AtomicU64;

pub(super) const DADOS_DOS_SLOTS: usize = 0xb0;
pub(super) const BYTES_DO_SLOT: usize = 0x90;
pub(super) const TRAVA_DOS_SLOTS: usize = 0x100;
static ORIGINAL: AtomicU64 = AtomicU64::new(0);

pub(crate) unsafe fn instalar() {
    #[cfg(feature = "devtools")]
    if crate::marcador_individual("a40-teste") {
        return;
    }

    let alvo = crate::rebase(SLOT_CARREGANDO_ITEM_VM);
    let prologo = [0xa9bd_57f6, 0xa901_4ff4, 0xa902_7bfd, 0x9100_83fd];
    if crate::memoria::is_readable(alvo, 16) && alvo.cast::<[u32; 4]>().read_unaligned() == prologo {
        let _ = instalar_com_threads_paradas(alvo, consultar as *mut c_void, Some(&ORIGINAL));
    }
}

unsafe extern "C" fn consultar(comp: *mut c_void, slot: u64) -> bool {
    let original: unsafe extern "C" fn(*mut c_void, u64) -> bool = std::mem::transmute(original_publicado(&ORIGINAL));
    original(comp, slot) || filho_ocupado(comp, tweak_db_id_chave(slot))
}

unsafe fn filho_ocupado(comp: *mut c_void, pai: u64) -> bool {
    if pai == 0 || !crate::memoria::is_readable(comp, TRAVA_DOS_SLOTS + 1) {
        return false;
    }
    let Some(db) = crate::tweakdb::singleton() else { return false };
    let base = comp.cast::<u8>();
    // Nenhum acesso ao TweakDB enquanto seguramos a trava dos slots do personagem.
    let Some(ocupados) = com_trava_de_leitura(base.add(TRAVA_DOS_SLOTS), || ids_ocupados(base, pai)) else { return false };
    crate::tweakdb::algum_slot_tem_pai(db, &ocupados, pai)
}

/// Deve rodar sob a trava do componente. Os ponteiros vivem só até o fim da consulta.
pub(super) unsafe fn dados_dos_slots(base: *mut u8) -> Option<(*const u8, usize)> {
    let (entradas, total, capacidade) = dynarray_em(base.add(DADOS_DOS_SLOTS).cast());
    if total == 0 || total > 4096 || !dynarray_coerente(entradas, total, capacidade) {
        return None;
    }
    let total = total as usize;
    let entradas = entradas as *const u8;
    crate::memoria::is_readable(entradas.cast(), total * BYTES_DO_SLOT).then_some((entradas, total))
}

unsafe fn ids_ocupados(base: *mut u8, pai: u64) -> Vec<u64> {
    let Some((entradas, total)) = dados_dos_slots(base) else { return Vec::new() };
    let mut ocupados = Vec::new();
    for i in 0..total {
        let entrada = entradas.add(i * BYTES_DO_SLOT);
        let slot = tweak_db_id_chave(entrada.cast::<u64>().read_unaligned());
        if slot == 0 || slot == pai {
            continue;
        }
        let objeto = entrada.add(0x08).cast::<u64>().read_unaligned();
        let registro_pendente = tweak_db_id_chave(entrada.add(0x18).cast::<u64>().read_unaligned());
        let seed_pendente = entrada.add(0x20).cast::<u32>().read_unaligned();
        // A validade do ItemID pendente exige o ID do record e a seed, como o predicado do motor.
        if objeto != 0 || (registro_pendente != 0 && seed_pendente != 0) {
            ocupados.push(slot);
        }
    }
    ocupados
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn consulta_contem_so_slots_presentes_com_objeto_ou_item_pendente_valido() {
        let mut componente = [0u64; (TRAVA_DOS_SLOTS + 8) / 8];
        let mut slots = [[0u64; BYTES_DO_SLOT / 8]; 7];
        let contexto = componente.as_mut_ptr().cast();
        let pai = 1;
        slots[0][0] = pai;
        slots[0][1] = 10;
        slots[1][0] = 2 | (3 << 48);
        slots[1][1] = 10;
        slots[2][0] = 3;
        slots[2][3] = 20;
        slots[2][4] = 23;
        slots[3][0] = 4;
        slots[3][3] = 20;
        slots[4][0] = 5;
        slots[4][3] = 9 << 48;
        slots[4][4] = 23;
        slots[5][1] = 10; // entrada sem ID de slot
        slots[6][0] = 6;
        slots[6][1] = 10; // fora do tamanho atual do array
        componente[DADOS_DOS_SLOTS / 8] = slots.as_ptr() as u64;
        componente[DADOS_DOS_SLOTS / 8 + 1] = 7 | (6 << 32);
        assert_eq!(unsafe { ids_ocupados(contexto, pai) }, [2, 3]);
        componente[DADOS_DOS_SLOTS / 8 + 1] = 5 | (6 << 32);
        assert!(unsafe { ids_ocupados(contexto, pai) }.is_empty());
    }
}
