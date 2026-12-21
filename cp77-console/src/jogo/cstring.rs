//! `CString` do motor (`red::CString`, 0x20 bytes), a camada comum de quem cria, copia, lê ou destrói texto do jogo: os textos da
//! localização e o retorno `String` das natives. Até 2026-09-19 o retorno de native só escrevia o buffer inline (até 19 bytes) e ~38
//! natives fatiavam texto maior; o construtor do motor aloca pelo alocador do próprio jogo, então o texto pode ter qualquer tamanho.
//!
//! RE: `CString(destino, dados, tamanho, &alocador)` sobre destino cru (`0x10002d170`: grava o alocador em `+0x18`, zera, reserva, copia e
//! termina em zero), com o alocador padrão do motor (`0x1077cdd10`, o valor que `0x1000289a4` põe no objeto de alocador); `CString(const CString&)` sobre destino cru (`0x10002b0ac`: zera os campos e
//! copia inline ou aloca); destrutor (`0x10002914c`: libera se não for inline); `c_str` (`0x100029328`).

use core::ffi::c_void;

const NOVA_VM: u64 = 0x1_0002_d170;
const ALOCADOR_PADRAO_VM: u64 = 0x1_077c_dd10;
const COPIA_VM: u64 = 0x1_0002_b0ac;
const TEXTO_VM: u64 = 0x1_0002_9328;

/// Monta em `dst` (0x20 bytes crus) um `CString` com `texto`. Até o boot 266 usava `0x100f40ec4`, que monta e passa o texto inteiro por
/// `ToUpper` (`0x10002ba80` -> `0x100001b90`): o valor de 60 caracteres do teste de argumentos voltou com o tamanho certo e em maiúsculas.
pub(crate) unsafe fn nova(dst: *mut u8, texto: &str) -> bool {
    let enderecos = [NOVA_VM, ALOCADOR_PADRAO_VM, crate::jogo::texto::TEXTO_DESTRUIR_VM].map(crate::rebase);
    nova_nos_enderecos(dst, texto, enderecos)
}

unsafe fn nova_nos_enderecos(dst: *mut u8, texto: &str, [construtor, alocador, destrutor]: [*mut c_void; 3]) -> bool {
    let Ok(tamanho) = u32::try_from(texto.len()) else { return false };
    if construtor.is_null() || alocador.is_null() || destrutor.is_null() {
        return false;
    }
    let alocador = alocador as u64;
    let f: unsafe extern "C" fn(*mut u8, *const u8, u32, *const u64) -> *mut u8 = std::mem::transmute(construtor);
    f(dst, texto.as_ptr(), tamanho, &alocador);
    true
}

/// Copia `src` pra `dst` (cru).
pub(crate) unsafe fn copia(dst: *mut u8, src: *const u8) -> bool {
    let endereco = crate::rebase(COPIA_VM);
    if endereco.is_null() || crate::rebase(crate::jogo::texto::TEXTO_DESTRUIR_VM).is_null() {
        return false;
    }
    let f: unsafe extern "C" fn(*mut u8, *const u8) -> *mut u8 = std::mem::transmute(endereco);
    f(dst, src);
    true
}

pub(crate) unsafe fn destroi(cs: *mut u8) -> bool {
    let endereco = crate::rebase(crate::jogo::texto::TEXTO_DESTRUIR_VM);
    if endereco.is_null() {
        return false;
    }
    let f: unsafe extern "C" fn(*mut u8) -> *mut u8 = std::mem::transmute(endereco);
    f(cs);
    true
}

/// Texto de um `CString` do motor.
pub(crate) unsafe fn texto(cs: *const u8) -> String {
    let endereco = crate::rebase(TEXTO_VM);
    if endereco.is_null() {
        return String::new();
    }
    let f: unsafe extern "C" fn(*const u8) -> *const i8 = std::mem::transmute(endereco);
    let p = f(cs);
    if p.is_null() || !crate::memoria::is_readable(p as *const c_void, 1) {
        return String::new();
    }
    std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned()
}

pub(crate) unsafe fn destroi_cstring_da_pilha(s: &mut [u8; 0x20]) {
    destroi(s.as_mut_ptr());
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn cstring_nao_nasce_sem_construtor_alocador_ou_destrutor() {
        unsafe extern "C" fn criar(dst: *mut u8, texto: *const u8, tamanho: u32, alocador: *const u64) -> *mut u8 {
            dst.write(texto.read());
            dst.add(1).write(tamanho as u8);
            dst.add(2).write((alocador.read() != 0) as u8);
            dst
        }
        let enderecos = [
            criar as *mut c_void,
            std::ptr::dangling_mut(),
            std::ptr::dangling_mut(),
        ];
        let mut dst = [0xAA; 0x20];
        for indice in 0..enderecos.len() {
            let mut incompletos = enderecos;
            incompletos[indice] = std::ptr::null_mut();
            assert!(!unsafe { nova_nos_enderecos(dst.as_mut_ptr(), "teste", incompletos) });
            assert_eq!(dst, [0xAA; 0x20]);
        }
        assert!(unsafe { nova_nos_enderecos(dst.as_mut_ptr(), "teste", enderecos) });
        assert_eq!(&dst[..3], &[b't', 5, 1]);
    }
}

