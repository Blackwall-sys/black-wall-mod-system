//! Recursos do jogo: o carregador, a checagem de existência e a leitura de buffer.

use crate::arquivos_do_jogo::RESREF_LOADASYNC_VM;
use crate::diagnostico::RING_FINDTOKEN;
use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering};
pub(crate) const LEITOR_BUFFER_VM: u64 = 0x1_0107_4b44;

pub(crate) const CHECAR_RECURSO_VM: u64 = 0x1_0151_aa2c;

/// `FindToken(path)` DE VERDADE: devolve `Some(sharedptr)` quando o recurso tem token vivo.
///
/// É a 1ª chamada real a um método do `ResourceLoader` neste projeto — o passo que faltava pros
/// itens `#406`/`#408` saírem de "endereço identificado" pra "API usável".
/// O `ResourceLoader` num GLOBAL — achado em 2026-09-07 lendo os 3 chamadores de
/// `LoadAsync(const ResourceRequest&)`. Os três fazem, idêntico:
///     adrp x8, #0x1099dc000 ; add x8, x8, #0x580 ; ldr x0, [x8]
/// Três call-sites independentes, em regiões diferentes do binário, apontando pro MESMO endereço.
/// Isso dispensa o ring do probe pra obter o `this` — a API fica chamável sem hook nenhum armado.
pub(crate) const CARREGADOR_VM: u64 = 0x1_099d_c690;

/// `LoadAsync(loader, &ResourceRequest)` com o token devolvido pelo `x8`.
pub(crate) const RESLOADER_LOADREQ_MOTOR_VM: u64 = 0x1_010e_710c;

#[repr(C, align(8))]
pub(crate) struct ResourceRequest(pub(crate) [u8; 0x30]);

impl ResourceRequest {
    fn do_path(path_hash: u64) -> Self {
        let mut bytes = [0; 0x30];
        bytes[..8].copy_from_slice(&path_hash.to_le_bytes());
        bytes[0x19] = 1;
        bytes[0x20..0x24].copy_from_slice(&(-1i32).to_le_bytes());
        Self(bytes)
    }

    #[cfg(feature = "devtools")]
    pub(crate) fn nova(path_hash: u64) -> Self {
        let mut req = Self::do_path(path_hash);
        req.0[0x11] = 1; // disablePreInitialization nas sondas antigas.
        req
    }

    fn com_cache(path_hash: u64) -> Self {
        let mut req = Self::do_path(path_hash);
        // O serializador das três builds passa este byte ao bit 7 do pedido de carga.
        req.0[0x17] = 1;
        req
    }
}

/// `ResourceSerializer::OnDependenciesReady`: roda quando as dependências de um recurso ficaram prontas e agenda os jobs de `PostLoad`.
/// Um gancho só, que serve o `resource.patch` e o `Resource/Load` (ver `recursos_de_mod::garantir_gancho_de_dependencias`).
pub(crate) const DEPENDENCIAS_PRONTAS_VM: u64 = 0x1_0120_90b0;

/// Primeira instrução esperada no alvo (`sub sp, sp, #0xa0`); outra coisa no lugar = build diferente, e o gancho não entra.
pub(crate) const DEPENDENCIAS_PRONTAS_PROLOGO: u32 = 0xd102_83ff;

/// Hash do caminho do recurso (`+0x30` do `CResource`, o campo que a 51e casa no mundo); 0 se ilegível.
pub(crate) unsafe fn hash_do_caminho_do_recurso(recurso: u64) -> u64 {
    if recurso != 0 && crate::memoria::is_readable((recurso + 0x30) as *const c_void, 8) { ((recurso + 0x30) as *const u64).read_unaligned() } else { 0 }
}

pub(crate) type PostLoadFn = unsafe extern "C" fn(*mut c_void, u64, u64);

/// O ponteiro do loader: primeiro o global (não precisa de probe), depois o ring como reserva.
pub(crate) unsafe fn resloader_this() -> u64 {
    let slot = crate::rebase(crate::jogo::recursos::CARREGADOR_VM);
    if !slot.is_null() && crate::memoria::is_readable(slot, 8) {
        let p = (slot as *const u64).read_unaligned();
        if p != 0 && crate::memoria::is_readable(p as *const c_void, 0x60) {
            return p;
        }
    }
    RING_FINDTOKEN.ultimo_this
}

/// `ResourceAsyncReference::LoadAsync` do motor (`0x1010f0d34`) pro hash de path: o `SharedPtr` do token por valor
/// (`[instância, bloco de contagem]`, dono dessa referência) ou `None` se a rotina ou o loader estiver indisponível.
/// Ver `esperar_token` para aguardar o job.
/// Token (2026-09-11): `+0x28` Handle do recurso, `+0x48` entrada do path, `+0x50` job, `+0x58` terminou, `+0x5c` erro.
pub(crate) unsafe fn token_do_path(path_hash: u64) -> Option<[u64; 2]> {
    let carregar = crate::rebase(RESREF_LOADASYNC_VM);
    if carregar.is_null() || resloader_this() == 0 {
        return None;
    }
    let referencia: u64 = path_hash;
    let mut token = [0u64; 2];
    core::arch::asm!(
        "blr {f}",
        f = in(reg) carregar as u64,
        in("x0") &referencia as *const u64 as u64,
        in("x1") 0u64,
        in("x8") token.as_mut_ptr() as u64,
        clobber_abi("C"),
    );
    Some(token)
}

/// Carga do ResourceDepot com atualização do cache do jogo.
pub(crate) unsafe fn token_do_path_com_cache(path_hash: u64) -> Option<[u64; 2]> {
    if path_hash == 0 {
        return None;
    }
    let loader = resloader_this();
    if loader == 0 {
        return None;
    }
    let req = ResourceRequest::com_cache(path_hash);
    let mut token = [0u64; 2];
    super::chamada::sret_chamar(
        crate::rebase(RESLOADER_LOADREQ_MOTOR_VM),
        [loader, &req as *const ResourceRequest as u64, 0, 0],
        token.as_mut_ptr().cast(),
    )
    .then_some(token)
}

/// Soltura do SharedPtr do loader quando não é repassado a um objeto do motor.
#[derive(Clone, Copy)]
pub(crate) struct SoltarToken {
    soltar_fraco: unsafe extern "C" fn(*mut [u64; 2]),
    destruir: unsafe extern "C" fn(u64),
    liberar: unsafe extern "C" fn(u64, u32),
}

impl SoltarToken {
    #[cfg(test)]
    pub(crate) fn sem_alocador_do_jogo() -> Self {
        unsafe extern "C" fn soltar_fraco(_: *mut [u64; 2]) {}
        unsafe extern "C" fn destruir(_: u64) {}
        unsafe extern "C" fn liberar(_: u64, _: u32) {}
        Self { soltar_fraco, destruir, liberar }
    }

    pub(crate) unsafe fn resolver() -> Option<Self> {
        let fraco = crate::rebase(crate::jogo::objetos::FRACO_SOLTAR_BLOCO_VM);
        let destruir = crate::rebase(0x1_010e_f0d8);
        let liberar = crate::rebase(crate::jogo::objetos::POOL_LIBERAR_VM);
        if fraco.is_null() || destruir.is_null() || liberar.is_null() {
            return None;
        }
        Some(Self {
            soltar_fraco: std::mem::transmute(fraco),
            destruir: std::mem::transmute(destruir),
            liberar: std::mem::transmute(liberar),
        })
    }

    pub(crate) unsafe fn soltar(&self, mut token: [u64; 2]) {
        let bloco = token[1] as *const AtomicU32;
        if bloco.is_null() || (*bloco).fetch_sub(1, Ordering::SeqCst) != 1 {
            return;
        }
        let instancia = token[0];
        (self.soltar_fraco)(&mut token);
        if instancia != 0 {
            (self.destruir)(instancia);
            (self.liberar)(instancia, 1);
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn requisicao_com_cache_ativa_o_byte_do_serializador_e_preserva_os_defaults() {
        let req = ResourceRequest::com_cache(0x7654_3210_ffff_ffff);
        assert_eq!(size_of::<ResourceRequest>(), 0x30);
        assert_eq!(align_of::<ResourceRequest>(), 8);
        assert_eq!(req.0[..8], 0x7654_3210_ffff_ffffu64.to_le_bytes());
        assert_eq!(&req.0[8..0x17], &[0; 15]);
        assert_eq!(&req.0[0x17..0x20], &[1, 0, 1, 0, 0, 0, 0, 0, 0]);
        assert_eq!(req.0[0x20..0x24], (-1i32).to_le_bytes());
        assert_eq!(&req.0[0x24..], &[0; 12]);
        assert!(unsafe { token_do_path_com_cache(0) }.is_none());
    }

    #[test]
    fn ultimo_dono_do_token_soltar_na_ordem_do_motor() {
        static PASSO: AtomicU32 = AtomicU32::new(0);
        unsafe extern "C" fn soltar_fraco(_: *mut [u64; 2]) {
            PASSO.store(1, Ordering::SeqCst);
        }
        unsafe extern "C" fn destruir(_: u64) {
            if PASSO.load(Ordering::SeqCst) == 1 {
                PASSO.store(2, Ordering::SeqCst);
            }
        }
        unsafe extern "C" fn liberar(instancia: u64, quantidade: u32) {
            if PASSO.load(Ordering::SeqCst) == 2 && instancia == 17 && quantidade == 1 {
                PASSO.store(3, Ordering::SeqCst);
            }
        }
        let contagem = AtomicU32::new(2);
        let token = [17, &contagem as *const AtomicU32 as u64];
        unsafe { SoltarToken { soltar_fraco, destruir, liberar }.soltar(token) };
        assert_eq!(contagem.load(Ordering::SeqCst), 1);
        assert_eq!(PASSO.load(Ordering::SeqCst), 0);
        unsafe { SoltarToken { soltar_fraco, destruir, liberar }.soltar(token) };
        assert_eq!(contagem.load(Ordering::SeqCst), 0);
        assert_eq!(PASSO.load(Ordering::SeqCst), 3);
    }
}
