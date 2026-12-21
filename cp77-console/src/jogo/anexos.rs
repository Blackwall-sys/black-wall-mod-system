//! Anexos (slots) de roupa e câmera no personagem.

pub(crate) const ANEXO_AO_ANEXAR_VM: u64 = 0x1_01e9_ff18;

pub(crate) const ANEXO_SLOT_AFETADO_VM: u64 = 0x1_01ea_15f4;

pub(crate) const CALCADO_CHECAR_ESTADO_VM: u64 = 0x1_04bb_13fc;

pub(crate) const SLOT_VAZIO_COM_ITEM_PENDENTE_VM: u64 = 0x1_01e0_dadc;

pub(crate) const SLOT_CARREGANDO_ITEM_VM: u64 = 0x1_01e0_dd88;

#[cfg(feature = "devtools")]
pub(crate) const ANEXO_CHECAR_ESTADO_VM: u64 = 0x1_04bb_0ac0;
