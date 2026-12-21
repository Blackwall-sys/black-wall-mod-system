//! Chamar função do motor com retorno por sret (x8): o jeito do Mac de devolver struct grande.

#![allow(dead_code)]

use std::ffi::c_void;

/// Chama `orig` com x0–x3 e a saída explícita no `x8` (retorno de struct não trivial do motor, sret no Itanium): o motor escreve só o tamanho dele.
pub(crate) unsafe fn sret_chamar(orig: *mut c_void, x: [u64; 4], saida: *mut c_void) -> bool {
    if orig.is_null() || saida.is_null() {
        return false;
    }
    core::arch::asm!(
        "blr {f}",
        f = in(reg) orig as u64,
        in("x0") x[0],
        in("x1") x[1],
        in("x2") x[2],
        in("x3") x[3],
        in("x8") saida as u64,
        clobber_abi("C"),
    );
    true
}

#[cfg(test)]
mod testes {
    use super::*;

    #[unsafe(naked)]
    unsafe extern "C" fn soma() {
        core::arch::naked_asm!("add x0, x0, x1", "str x0, [x8]", "ret");
    }

    #[test]
    fn sret_recusa_endereco_incompleto_e_conserva_a_saida() {
        let mut resultado = 41u64;
        let saida = (&mut resultado as *mut u64).cast();
        assert!(!unsafe { sret_chamar(std::ptr::null_mut(), [20, 22, 0, 0], saida) });
        assert_eq!(resultado, 41);
        assert!(!unsafe { sret_chamar(soma as *mut c_void, [20, 22, 0, 0], std::ptr::null_mut()) });
        assert!(unsafe { sret_chamar(soma as *mut c_void, [20, 22, 0, 0], saida) });
        assert_eq!(resultado, 42);
    }
}

