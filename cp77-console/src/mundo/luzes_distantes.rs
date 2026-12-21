//! Luzes distantes mantidas pelo recurso carregado. O script guarda a referência
//! e o índice. Nenhum endereço do DataBuffer atravessa a chamada da VM.
use crate::cname::cname;
use crate::macos::{mach_task_self_, mach_vm_write, KERN_SUCCESS};
use crate::memoria::read_chunk;
use crate::register::{
    current_native_func, recurso_do_script, register_argful_by_types, write_bool_ret,
    write_f32_ret, write_i32_ret, NativeHandler,
};
use crate::rtti::{self, Registry};
use std::ffi::c_void;
use std::ops::Range;
use std::sync::Mutex;

const PASSO: usize = 24;
const EIXO: u32 = 0x000f_ffff;
const CENTRO: i32 = 1 << 19;

// Posição, ângulo e flags compartilham palavras. Os setters do BWMS fazem
// a leitura e a alteração sob a mesma trava.
static EDICAO: Mutex<()> = Mutex::new(());

struct Luzes {
    base: usize,
    quantidade: usize,
}

impl Luzes {
    fn validar(base: usize, tamanho: usize) -> Option<Self> {
        if base == 0
            || base % 4 != 0
            || tamanho == 0
            || tamanho % PASSO != 0
            || tamanho > u32::MAX as usize
        {
            return None;
        }
        base.checked_add(tamanho)?;
        Some(Self {
            base,
            quantidade: tamanho / PASSO,
        })
    }

    unsafe fn do_recurso(dono: &rtti::ReferenciaDoArgumento) -> Option<Self> {
        let objeto = recurso_do_script(dono.objeto() as u64) as usize;
        if objeto == 0 {
            return None;
        }
        let classe = rtti::class_of(objeto as *mut c_void);
        if classe.is_null()
            || rtti::type_name_hash(classe) != cname("CDistantLightsResource")
            || rtti::type_size(classe) != 0x68
        {
            return None;
        }
        let (0x40, tipo, false) = rtti::resolve_prop_in_class(classe, "data")? else {
            return None;
        };
        if tipo.is_null()
            || rtti::type_name_getname(tipo) != cname("DataBuffer")
            || rtti::type_size(tipo) != 0x28
        {
            return None;
        }
        let mut dados = [0; 12];
        read_chunk(objeto.checked_add(0x40)?, &mut dados).then_some(())?;
        let base = usize::from_le_bytes(dados[..8].try_into().ok()?);
        let tamanho = u32::from_le_bytes(dados[8..].try_into().ok()?);
        Self::validar(base, tamanho as usize)
    }

    fn endereco(&self, indice: i32) -> Option<usize> {
        let i = usize::try_from(indice).ok()?;
        (i < self.quantidade).then(|| self.base + i * PASSO)
    }
}

// As distâncias estão em IEEE 754 binary16. A conversão evita dependência
// de f16 instável e arredonda os empates para o par, inclusive nos subnormais.
fn expandir(valor: u16) -> f32 {
    let sinal = u32::from(valor & 0x8000) << 16;
    let expoente = (valor >> 10) & 31;
    let fracao = u32::from(valor & 1023);
    let magnitude = match expoente {
        0 => (fracao as f32 * (1.0 / 16_777_216.0)).to_bits(),
        31 => 0x7f80_0000 | fracao << 13,
        e => ((u32::from(e) + 112) << 23) | fracao << 13,
    };
    f32::from_bits(sinal | magnitude)
}

fn compactar(valor: f32) -> Option<u16> {
    if !valor.is_finite() || valor.abs() > 65504.0 {
        return None;
    }
    let bits = valor.abs().to_bits();
    let sinal = ((valor.to_bits() >> 16) & 0x8000) as u16;
    let modulo = if bits < 113 << 23 {
        (valor.abs() * 16_777_216.0).round_ties_even() as u16
    } else {
        let base = bits - (112 << 23);
        ((base + 0xfff + ((base >> 13) & 1)) >> 13) as u16
    };
    Some(sinal | modulo)
}

// Todos os inteiros da interface cabem exatamente nos 24 bits significativos
// de Float, inclusive a cor RGB. O quarto byte tem significado independente.
struct Luz([u8; PASSO]);

impl Luz {
    fn palavra(&self, inicio: usize) -> Option<u32> {
        Some(u32::from_le_bytes(
            self.0.get(inicio..inicio + 4)?.try_into().ok()?,
        ))
    }

    fn ler(&self, campo: i32) -> Option<f32> {
        let b = &self.0;
        Some(match campo {
            0 => (self.palavra(0)? & 0x00ff_ffff) as f32,
            1 => f32::from(b[3]),
            2 => f32::from_bits(self.palavra(4)?),
            3 => expandir(u16::from_le_bytes([b[8], b[9]])),
            4 => expandir(u16::from_le_bytes([b[10], b[11]])),
            5 => f32::from(u16::from_le_bytes([b[12], b[13]])),
            6 | 7 => f32::from(b[campo as usize + 8]) / 127.0 - 1.0,
            8 | 9 => {
                let p = self.palavra(if campo == 8 { 16 } else { 20 })?;
                ((p & EIXO) as i32 - CENTRO) as f32 * 0.02
            }
            10 => {
                let p = (self.palavra(16)? >> 20) as f32 / 4095.0;
                p * p * 850.0 - 50.0
            }
            11..=14 => ((b[22] >> (campo - 7)) & 1) as f32,
            15 => f32::from(b[23]) * (180.0 / 255.0),
            _ => return None,
        })
    }

    fn alterar(&mut self, campo: i32, valor: f32) -> Option<Range<usize>> {
        if !valor.is_finite() {
            return None;
        }
        let inteiro = |max: u32| {
            (valor.fract() == 0.0 && (0.0..=max as f32).contains(&valor)).then_some(valor as u32)
        };
        let faixa = match campo {
            0 => {
                self.0[..3].copy_from_slice(&inteiro(0x00ff_ffff)?.to_le_bytes()[..3]);
                0..3
            }
            1 => {
                self.0[3] = inteiro(255)? as u8;
                3..4
            }
            2 => {
                self.0[4..8].copy_from_slice(&valor.to_le_bytes());
                4..8
            }
            3 | 4 | 5 => {
                let i = (campo as usize + 1) * 2;
                let n = if campo == 5 {
                    inteiro(65535)? as u16
                } else {
                    compactar(valor)?
                };
                self.0[i..i + 2].copy_from_slice(&n.to_le_bytes());
                i..i + 2
            }
            6 | 7 => {
                let i = campo as usize + 8;
                self.0[i] = ((valor.clamp(-1.0, 1.0) + 1.0) * 127.0).round() as u8;
                i..i + 1
            }
            8 | 9 => {
                let i = if campo == 8 { 16 } else { 20 };
                // O zero de cada eixo horizontal fica no meio dos 20 bits.
                let unidades = (valor * 50.0).round().clamp(-524288.0, 524287.0) as i32;
                let p = (self.palavra(i)? & !EIXO) | (unidades + CENTRO) as u32;
                self.0[i..i + 4].copy_from_slice(&p.to_le_bytes());
                i..i + 3
            }
            10 => {
                let h = ((valor + 50.0) / 850.0).clamp(0.0, 1.0).sqrt();
                let p = (self.palavra(16)? & EIXO) | (((h * 4095.0).round() as u32) << 20);
                self.0[16..20].copy_from_slice(&p.to_le_bytes());
                18..20
            }
            11..=14 => {
                let bit = 1 << (campo - 7);
                self.0[22] = if inteiro(1)? != 0 {
                    self.0[22] | bit
                } else {
                    self.0[22] & !bit
                };
                22..23
            }
            15 => {
                self.0[23] = (valor.clamp(0.0, 180.0) * (255.0 / 180.0)).round() as u8;
                23..24
            }
            _ => return None,
        };
        Some(faixa)
    }
}

unsafe extern "C" fn contar(_ctx: *mut c_void, frame: *mut c_void, out: *mut c_void, _rt: i64) {
    let (_, dono) = rtti::read_params_consuming_retendo_ref(current_native_func(), frame, 0, None);
    let total = dono
        .as_ref()
        .and_then(|d| Luzes::do_recurso(d))
        .map_or(0, |l| l.quantidade);
    write_i32_ret(out, total as i32);
}

unsafe fn acessar(frame: *mut c_void, gravar: bool) -> Option<f32> {
    let (args, dono) =
        rtti::read_params_consuming_retendo_ref(current_native_func(), frame, 0, None);
    let indice = args.get(1)?.0 as i32;
    let campo = args.get(2)?.0 as i32;
    let _trava = EDICAO.lock().ok()?;
    let endereco = Luzes::do_recurso(dono.as_ref()?)?.endereco(indice)?;
    let mut luz = Luz([0; PASSO]);
    read_chunk(endereco, &mut luz.0).then_some(())?;
    if gravar {
        let valor = f32::from_bits(args.get(3)?.0 as u32);
        let faixa = luz.alterar(campo, valor)?;
        let trecho = &luz.0[faixa.clone()];
        if mach_vm_write(
            mach_task_self_,
            (endereco + faixa.start) as u64,
            trecho.as_ptr() as usize,
            trecho.len() as u32,
        ) != KERN_SUCCESS
        {
            return None;
        }
    }
    luz.ler(campo)
}

unsafe extern "C" fn ler(_ctx: *mut c_void, frame: *mut c_void, out: *mut c_void, _rt: i64) {
    write_f32_ret(out, acessar(frame, false).unwrap_or(0.0));
}

unsafe extern "C" fn alterar(_ctx: *mut c_void, frame: *mut c_void, out: *mut c_void, _rt: i64) {
    write_bool_ret(out, acessar(frame, true).is_some());
}

pub(super) unsafe fn registrar(reg: &Registry, proto: *mut c_void) {
    let dono = "handle:IScriptable";
    let funcoes: [(&str, &[&str], NativeHandler); 3] = [
        ("BwmsDistantLightCount", &[dono], contar),
        ("BwmsDistantLightRead", &[dono, "Int32", "Int32"], ler),
        (
            "BwmsDistantLightWrite",
            &[dono, "Int32", "Int32", "Float"],
            alterar,
        ),
    ];
    for (nome, tipos, funcao) in funcoes {
        let registrado = register_argful_by_types(reg, proto, tipos, nome, nome, funcao);
        crate::log_dev!("[reg] {nome} registrado={registrado}");
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn recusa_indices_e_buffers_inconsistentes() {
        let lista = Luzes::validar(0x1000, PASSO * 2).expect("duas luzes");
        assert_eq!(lista.endereco(0), Some(0x1000));
        assert_eq!(lista.endereco(1), Some(0x1018));
        for i in [-1, 2, i32::MAX] {
            assert!(lista.endereco(i).is_none());
        }
        for (base, tamanho) in [
            (0, 24),
            (1, 24),
            (4, 0),
            (4, 23),
            (4, 25),
            (usize::MAX - 3, 24),
            (4, 1 << 33),
        ] {
            assert!(Luzes::validar(base, tamanho).is_none());
        }
    }

    #[test]
    fn distancias_finitas_voltam_sem_perda() {
        for original in 0..=u16::MAX {
            let numero = expandir(original);
            assert_eq!(compactar(numero), numero.is_finite().then_some(original));
        }
        assert_eq!(expandir(0x3c00), 1.0);
        assert_eq!(expandir(0x0001), 1.0 / 16_777_216.0);
        assert_eq!(compactar(65504.0), Some(0x7bff));
        assert_eq!(compactar(65505.0), None);
        assert_eq!(compactar(1.0 + 1.0 / 2048.0), Some(0x3c00));
        assert_eq!(compactar(1.0 + 3.0 / 2048.0), Some(0x3c02));
        assert_eq!(compactar(expandir(1) * 0.5), Some(0));
    }

    #[test]
    fn os_dois_eixos_recuperam_os_vinte_bits_sem_deslocar_a_altura_ou_o_angulo() {
        let mut luz = Luz([0xa5; PASSO]);
        for valor in 0..=EIXO {
            let x = (valor as i32 - CENTRO) as f32 * 0.02;
            for (campo, i) in [(8, 16), (9, 20)] {
                assert!(luz.alterar(campo, x).is_some());
                assert_eq!(luz.ler(campo), Some(x));
                assert_eq!(luz.palavra(i), Some(0xa5a0_0000 | valor));
            }
        }
    }

    #[test]
    fn altura_flags_e_angulo_preservam_os_vizinhos() {
        let mut luz = Luz([0x53; PASSO]);
        for h in 0..=4095u32 {
            let p = h as f32 / 4095.0;
            assert!(luz.alterar(10, p * p * 850.0 - 50.0).is_some());
            assert_eq!(luz.palavra(16), Some((h << 20) | 0x35353));
        }
        for angulo in 0..=255u8 {
            assert!(luz
                .alterar(15, f32::from(angulo) * (180.0 / 255.0))
                .is_some());
            for campo in 11..=14 {
                let v = f32::from((angulo >> (campo - 11)) & 1);
                assert!(luz.alterar(campo, v).is_some());
                assert_eq!(luz.ler(campo), Some(v));
            }
            assert_eq!(luz.0[20..], [0x53, 0x53, (angulo << 4) | 3, angulo]);
        }
    }

    #[test]
    fn cada_campo_modifica_so_seus_bytes_e_recusa_valores_invalidos() {
        let valores = [
            16777215.0, 251.0, 2.75, 0.5, 65504.0, 63451.0, -1.0, 1.0, -100.0, 25.0, 800.0, 1.0,
            0.0, 1.0, 0.0, 180.0,
        ];
        for (i, v) in valores.into_iter().enumerate() {
            let mut luz = Luz([0x42; PASSO]);
            let faixa = luz.alterar(i as i32, v).expect("campo disponível");
            assert_eq!(luz.ler(i as i32), Some(v));
            for (j, b) in luz.0.into_iter().enumerate() {
                assert!(faixa.contains(&j) || b == 0x42);
            }
            for invalido in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
                assert!(luz.alterar(i as i32, invalido).is_none());
            }
        }
        let mut luz = Luz([0x42; PASSO]);
        for (campo, valor) in [
            (-1, 0.0),
            (16, 0.0),
            (0, 16777216.0),
            (1, 256.0),
            (3, 70000.0),
            (5, -1.0),
            (5, 0.5),
            (12, 2.0),
        ] {
            assert!(luz.alterar(campo, valor).is_none());
        }
        assert_eq!(luz.0, [0x42; PASSO]);
        assert_eq!(luz.ler(-1), None);
        assert_eq!(luz.ler(16), None);
    }
}
