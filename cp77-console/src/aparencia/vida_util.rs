use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::Mutex;

use crate::jogo::objetos::{fraco_vivo, gravar_handle_fraco, soltar_fraco, soltar_handle, travar_fraco};
use crate::rtti::{self, ArgsLidos};

// Cada ponteiro indexa o estado de uma entidade. A referência fraca mantém a identidade
// do bloco mesmo depois que o motor puder reaproveitar o endereço da própria entidade.
static DONOS: Mutex<Option<HashMap<u64, DonoFraco>>> = Mutex::new(None);

struct DonoFraco([u64; 2]);

impl DonoFraco {
    fn vivo(&self) -> bool {
        // Esta referência mantém o bloco legível durante a consulta.
        unsafe { fraco_vivo(self.0[1]) }
    }
}

impl Drop for DonoFraco {
    fn drop(&mut self) {
        unsafe { soltar_fraco(&mut self.0) };
    }
}

pub(crate) struct DonoDaAparencia([u64; 2]);

impl DonoDaAparencia {
    // O argumento da VM ainda retém o weak. A operação mantém uma referência forte
    // até acabar, inclusive se a VM descartar o argumento ou se outro callback rodar.
    pub(crate) unsafe fn promover(handle: [u64; 2]) -> Option<Self> {
        if !rtti::sane(handle[0] as *mut c_void) || !travar_fraco(handle[1]) {
            return None;
        }
        let dono = Self(handle);
        dono.registrar().then_some(dono)
    }

    fn registrar(&self) -> bool {
        let anterior = {
            let Ok(mut donos) = DONOS.lock() else { return false };
            let donos = donos.get_or_insert_with(HashMap::new);
            let [entidade, bloco] = self.0;
            if let Some(anterior) = donos.get(&entidade) {
                if anterior.0[1] == bloco {
                    return true;
                }
                if anterior.vivo() {
                    return false;
                }
            }
            let mut fraco = DonoFraco([0; 2]);
            // A promoção permanece viva enquanto o registro copia a referência fraca.
            unsafe { gravar_handle_fraco(fraco.0.as_mut_ptr(), self.0) };
            super::limpar_estado_da_entidade(entidade);
            donos.insert(entidade, fraco)
        };
        drop(anterior);
        true
    }

    pub(super) fn ponteiro(dono: Option<&Self>) -> *mut c_void {
        dono.map_or(null_mut(), |dono| dono.0[0] as *mut c_void)
    }
}

impl Drop for DonoDaAparencia {
    fn drop(&mut self) {
        unsafe { soltar_handle(&mut self.0) };
    }
}

pub(super) fn mesmo_dono_registrado(handle: [u64; 2]) -> bool {
    DONOS.lock().ok().is_some_and(|donos| {
        donos.as_ref().and_then(|mapa| mapa.get(&handle[0])).is_some_and(|dono| dono.0 == handle)
    })
}

/// Consome os argumentos das natives de aparência que recebem o dono no primeiro parâmetro.
pub(super) unsafe fn ler_argumentos(
    frame: *mut c_void,
    indice_texto: Option<usize>,
) -> (ArgsLidos, Option<DonoDaAparencia>, String) {
    ler_argumentos_com(frame, indice_texto, &mut |_, _, _| {})
}

pub(super) unsafe fn ler_argumentos_com_componente(
    frame: *mut c_void,
) -> (ArgsLidos, Option<DonoDaAparencia>, Option<rtti::ReferenciaDoArgumento>) {
    let mut componente = None;
    let mut reter = |indice, tipo, instancia: *mut c_void| {
        if indice == 1 && rtti::type_kind(tipo) == Some(rtti::ertti::HANDLE) && rtti::type_size(tipo) == 16 {
            componente = rtti::ReferenciaDoArgumento::reter(instancia.cast::<[u64; 2]>().read_unaligned());
        }
    };
    let (args, dono, _) = ler_argumentos_com(frame, None, &mut reter);
    (args, dono, componente)
}

unsafe fn ler_argumentos_com(
    frame: *mut c_void,
    indice_texto: Option<usize>,
    visitar: &mut dyn FnMut(usize, *mut c_void, *mut c_void),
) -> (ArgsLidos, Option<DonoDaAparencia>, String) {
    let mut dono = None;
    let mut texto = String::new();
    let args = rtti::read_params_consuming_visit(crate::register::current_native_func(), frame, &mut |indice, tipo, instancia| {
        if indice == 0 && rtti::type_kind(tipo) == Some(rtti::ertti::WEAK_HANDLE) && rtti::type_size(tipo) == 16 {
            dono = DonoDaAparencia::promover(instancia.cast::<[u64; 2]>().read_unaligned());
        } else if Some(indice) == indice_texto && rtti::type_name_getname(tipo) == crate::cname::cname("String") {
            texto = rtti::read_cstring(instancia.cast()).unwrap_or_default();
        } else {
            visitar(indice, tipo, instancia);
        }
    });
    (args, dono, texto)
}

pub(crate) fn limpar_donos_expirados() {
    let expirados: Vec<_> = {
        let Ok(mut donos) = DONOS.try_lock() else { return };
        let Some(mapa) = donos.as_mut() else { return };
        let expirados = mapa.extract_if(|_, dono| !dono.vivo()).map(|(entidade, dono)| {
            super::limpar_estado_da_entidade(entidade);
            dono
        }).collect();
        if mapa.is_empty() {
            *donos = None;
        }
        expirados
    };
    drop(expirados);
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    #[test]
    fn promocao_segura_o_dono_e_recusa_a_referencia_expirada() {
        let objeto = Box::new(0_u64);
        let bloco = [AtomicU32::new(1), AtomicU32::new(1)];
        let entidade = (&*objeto as *const u64) as u64;
        let handle = [entidade, bloco.as_ptr() as u64];

        let dono = unsafe { DonoDaAparencia::promover(handle) }.unwrap();
        assert_eq!(bloco[0].load(Ordering::SeqCst), 2);
        assert_eq!(DonoDaAparencia::ponteiro(Some(&dono)) as u64, entidade);
        drop(dono);
        assert_eq!(bloco[0].load(Ordering::SeqCst), 1);

        bloco[0].store(0, Ordering::SeqCst);
        let expirado = unsafe { DonoDaAparencia::promover(handle) };
        let dono_registrado = DONOS.lock().unwrap().as_mut().unwrap().remove(&entidade);
        assert!(dono_registrado.is_some());
        assert!(DonoDaAparencia::ponteiro(expirado.as_ref()).is_null());
        assert_eq!(bloco[0].load(Ordering::SeqCst), 0);
    }
}
