//! Estado dos pés durante a troca de calçados no motor.

use super::slots_de_anexo::{dados_dos_slots, BYTES_DO_SLOT, TRAVA_DOS_SLOTS};
use crate::jogo::{anexos, chamada, objetos};
use crate::register::{com_trava_de_leitura, find_attachslots_component, handle_strong_soma, read_u64_field};
use bwms_primitives::{fnv1a64, tweak_db_id, tweak_db_id_chave, tweak_db_id_derive};
use std::ffi::c_void;
use std::sync::atomic::{AtomicU64, Ordering};

const OCULTO: u32 = 1;
const VISIVEL: u32 = 2;
const FORCAR_PES_PLANOS: u64 = fnv1a64(b"force_FlatFeet");
const APARENCIA_VAZIA: u64 = fnv1a64(b"empty_appearance_default");
static ORIGINAL: AtomicU64 = AtomicU64::new(0);

pub(crate) unsafe fn instalar() {
    #[cfg(feature = "devtools")]
    if crate::marcador_individual("a40-teste") {
        return; // A sonda instala o mesmo gancho com contadores e tag substituível.
    }
    let alvo = crate::rebase(anexos::CALCADO_CHECAR_ESTADO_VM);
    let prologo = [0xd101_c3ff, 0xa904_57f6, 0xa905_4ff4, 0xa906_7bfd];
    if !crate::memoria::is_readable(alvo, 16)
        || alvo.cast::<[u32; 4]>().read_unaligned() != prologo
        || crate::rebase(anexos::SLOT_VAZIO_COM_ITEM_PENDENTE_VM).is_null()
    {
        return;
    }
    let _ = crate::ganchos::instalar_com_threads_paradas(alvo, checar as *mut c_void, Some(&ORIGINAL));
}

unsafe extern "C" fn checar(ctrl: *mut c_void, levantado: *mut u32, plano: *mut u32) {
    let orig = ORIGINAL.load(Ordering::Acquire);
    if orig == 0 {
        return;
    }
    let original: unsafe extern "C" fn(*mut c_void, *mut u32, *mut u32) = std::mem::transmute(orig);
    original(ctrl, levantado, plano);
    depois_de_checar(ctrl, levantado, plano, FORCAR_PES_PLANOS);
}

pub(crate) unsafe fn calcado_pendente(comp: *mut c_void) -> Option<bool> {
    let alvo = crate::rebase(anexos::SLOT_VAZIO_COM_ITEM_PENDENTE_VM);
    if !crate::memoria::is_readable(alvo, 16) || comp.is_null() {
        return None;
    }
    let consultar: unsafe extern "C" fn(*mut c_void, u64) -> bool = std::mem::transmute(alvo);
    Some(consultar(comp, tweak_db_id("AttachmentSlots.Feet")))
}

pub(crate) unsafe fn depois_de_checar(ctrl: *mut c_void, levantado: *mut u32, plano: *mut u32, tag: u64) {
    if ctrl.is_null() || levantado.is_null() || plano.is_null() {
        return;
    }
    let Some(reg) = crate::rtti::Registry::obtain() else { return };
    let Some(get_dono) = virtual_do_objeto(ctrl, 0x2a8) else { return };
    // O próprio CheckState obtém um Handle forte por essa entrada, com retorno no x8.
    let mut dono = [0u64; 2];
    chamada::sret_chamar(get_dono, [ctrl as u64, 0, 0, 0], dono.as_mut_ptr().cast());
    if let Some(comp) = find_attachslots_component(&reg, dono[0] as *mut c_void) {
        let atual = (levantado.read_unaligned(), plano.read_unaligned());
        let pendente = atual.0 != VISIVEL && calcado_pendente(comp) == Some(true);
        let forcar_plano = (atual.0 == VISIVEL || pendente) && tag_ativa(comp, tag);
        let novo = estado(atual, pendente, forcar_plano);
        if novo != atual {
            levantado.write_unaligned(novo.0);
            plano.write_unaligned(novo.1);
        }
    }
    objetos::soltar_handle(&mut dono);
}

pub(crate) fn estado(atual: (u32, u32), pendente: bool, forcar_plano: bool) -> (u32, u32) {
    if forcar_plano && (atual.0 == VISIVEL || pendente) {
        (OCULTO, VISIVEL)
    } else if atual.0 != VISIVEL && pendente {
        (VISIVEL, OCULTO)
    } else {
        atual
    }
}

unsafe fn tag_ativa(comp: *mut c_void, tag: u64) -> bool {
    let base = comp.cast::<u8>();
    // O motor protege o array e seus Handles com a trava em +0x100.
    let Some(itens) = com_trava_de_leitura(base.add(TRAVA_DOS_SLOTS), || itens_ocupados(base)) else { return false };
    let pes = tweak_db_id("AttachmentSlots.Feet");
    let db = crate::tweakdb::singleton();
    let mut ativa = false;
    for (slot, mut item) in itens {
        // Os flats e os métodos de ItemObject ficam fora da trava de AttachmentSlots.
        if !ativa && (slot == pes || db.is_some_and(|db| {
            crate::tweakdb::get_flat_tdbid_protegido(db, tweak_db_id_derive(slot, ".parentSlot"))
                .is_some_and(|pai| tweak_db_id_chave(pai) == pes)
        })) {
            ativa = item_com_tag(item[0] as *mut c_void, tag);
        }
        objetos::soltar_handle(&mut item);
    }
    ativa
}

/// Chamada sob a trava de leitura. Cada Handle copiado conserva o objeto até depois de soltar a trava.
unsafe fn itens_ocupados(base: *mut u8) -> Vec<(u64, [u64; 2])> {
    let Some((entrada, total)) = dados_dos_slots(base) else { return Vec::new() };
    let mut itens = Vec::new();
    for i in 0..total {
        let slot = entrada.add(i * BYTES_DO_SLOT).cast::<u64>();
        let item = [slot.add(1).read_unaligned(), slot.add(2).read_unaligned()];
        if item[0] != 0 && item[1] != 0 {
            handle_strong_soma(&item, 1);
            itens.push((tweak_db_id_chave(slot.read_unaligned()), item));
        }
    }
    itens
}

unsafe fn item_com_tag(item: *mut c_void, tag: u64) -> bool {
    let (Some(aparencia), Some(tem_tag)) = (virtual_do_objeto(item, 0x290), virtual_do_objeto(item, 0x288)) else { return false };
    // As duas entradas virtuais são as mesmas que o predicado vanilla usa nas três builds.
    let aparencia: unsafe extern "C" fn(*mut c_void) -> u64 = std::mem::transmute(aparencia);
    let tem_tag: unsafe extern "C" fn(*mut c_void, u64) -> bool = std::mem::transmute(tem_tag);
    let nome = aparencia(item);
    nome != 0 && nome != APARENCIA_VAZIA && tem_tag(item, tag)
}

unsafe fn virtual_do_objeto(obj: *mut c_void, offset: usize) -> Option<*mut c_void> {
    let vt = read_u64_field(obj, 0)? as *mut c_void;
    let funcao = read_u64_field(vt, offset)? as *mut c_void;
    crate::memoria::is_readable(funcao, 4).then_some(funcao)
}

#[test]
fn calcado_pendente_e_tag_determinam_estado_dos_pes() {
    let planos = (OCULTO, VISIVEL);
    let levantados = (VISIVEL, OCULTO);
    assert_eq!(estado(planos, false, false), planos);
    assert_eq!(estado(planos, true, false), levantados);
    assert_eq!(estado(planos, true, true), planos);
    assert_eq!(estado(levantados, false, false), levantados);
    assert_eq!(estado(levantados, false, true), planos);
    assert_eq!(estado((0, 0), false, true), (0, 0));
}

#[test]
fn copie_so_handles_ocupados_e_mantenha_a_referencia() {
    use std::sync::atomic::AtomicU32;

    let refcount = AtomicU32::new(1);
    let mut componente = [0u64; 0x21];
    let mut slots = [[0u64; 0x12]; 2];
    let pes = tweak_db_id("AttachmentSlots.Feet");
    slots[0][0] = pes | (2 << 48);
    slots[0][1] = 42;
    slots[0][2] = &refcount as *const AtomicU32 as u64;
    componente[0xb0 / 8] = slots.as_ptr() as u64;
    componente[0xb8 / 8] = 2 | (2u64 << 32);

    let mut itens = unsafe { itens_ocupados(componente.as_mut_ptr().cast()) };
    assert_eq!(itens.len(), 1);
    assert_eq!(itens[0].0, pes);
    assert_eq!(itens[0].1[0], 42);
    assert_eq!(refcount.load(Ordering::Acquire), 2);
    unsafe { objetos::soltar_handle(&mut itens[0].1) };
    assert_eq!(refcount.load(Ordering::Acquire), 1);
}
