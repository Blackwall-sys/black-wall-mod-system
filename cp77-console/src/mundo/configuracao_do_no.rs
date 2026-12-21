use super::{sector_setups, setup_e_no_no_setor, NODESETUP_NO_OFF, SECTOR_NODEBUFFER, SETUP_NO_INDICE_MASCARA, SETUP_SIZE};
#[cfg(any(test, feature = "devtools"))]
use super::{entrada_do_no, SECTOR_NODES};
use crate::cname::cname;
#[cfg(any(test, feature = "devtools"))]
use crate::jogo::objetos::{soltar_handle, travar_fraco};
use crate::macos::{mach_task_self_, mach_vm_write, KERN_SUCCESS};
use crate::memoria::read_chunk;
use crate::register::{
    classe_deriva_de_nome, current_native_func, register_argful_by_types, write_bool_ret,
    write_i32_ret, write_raw16_ret, write_uint_ret, NativeHandler,
};
use crate::rtti::{self, Registry};
use crate::texto_e_numeros::tramp_identidade_8_bytes;
use std::ffi::c_void;
use std::sync::Mutex;

const VERSAO_DO_BUFFER: usize = SECTOR_NODEBUFFER + 0x28;
const FORMATO_ATUAL: u32 = 68;
const PALAVRA_COMPACTADA: usize = 0x70;

// Flags, prioridade e máscara de horário dividem a palavra que também guarda
// o índice do nó. Os setters do BWMS serializam as alterações nessa palavra.
static ESCRITA_COMPACTADA: Mutex<()> = Mutex::new(());

#[derive(Clone, Copy)]
enum Campo {
    Compactado { deslocamento: u32, mascara: u64 },
    Uint32(usize),
    Uint8(usize),
    Uint64(usize),
}

fn campo(codigo: i32) -> Option<Campo> {
    use Campo::*;
    // Códigos da ponte em bwms-world-node-setup.reds.
    match codigo {
        0 => Some(Compactado {
            deslocamento: 19,
            mascara: (1 << 21) - 1,
        }),
        1 => Some(Compactado {
            deslocamento: 40,
            mascara: 0xff,
        }),
        2 => Some(Compactado {
            deslocamento: 48,
            mascara: 0xffff,
        }),
        3 => Some(Uint32(0x80)),
        4 => Some(Uint8(0x84)),
        5 => Some(Compactado {
            deslocamento: 0,
            mascara: 0x7ffff,
        }),
        6 => Some(Uint64(0x58)),
        7 => Some(Uint64(0x60)),
        _ => None,
    }
}

unsafe fn ler<const N: usize>(endereco: usize) -> Option<[u8; N]> {
    let mut dados = [0; N];
    read_chunk(endereco, &mut dados).then_some(dados)
}

unsafe fn escrever(endereco: usize, dados: &[u8]) -> bool {
    mach_vm_write(
        mach_task_self_,
        endereco as u64,
        dados.as_ptr() as usize,
        dados.len() as u32,
    ) == KERN_SUCCESS
}

unsafe fn setups(setor: *mut c_void) -> Option<(usize, u32)> {
    if setor.is_null() {
        return None;
    }
    let versao = ler((setor as usize).checked_add(VERSAO_DO_BUFFER)?).map(u32::from_le_bytes)?;
    if versao != FORMATO_ATUAL {
        return None;
    }
    sector_setups(setor)
}

fn endereco_do_setup((base, total): (usize, u32), indice: i32) -> Option<usize> {
    let indice = u32::try_from(indice).ok()?;
    if indice >= total {
        return None;
    }
    base.checked_add(indice as usize * SETUP_SIZE)
}

unsafe fn setor_do_arg(args: &[(u64, u64)]) -> *mut c_void {
    let setor = args.first().map_or(0, |arg| arg.0) as *mut c_void;
    if classe_deriva_de_nome(rtti::class_of(setor), cname("worldStreamingSector")) {
        setor
    } else {
        std::ptr::null_mut()
    }
}

unsafe fn setup_do_arg(args: &[(u64, u64)]) -> Option<usize> {
    endereco_do_setup(setups(setor_do_arg(args))?, args.get(1)?.0 as i32)
}

/// O setor retido pelo wrapper é dono dos handles em `nodes`. O setup
/// contém só o ponteiro cru, que deve coincidir com a entrada do seu índice.
#[cfg(any(test, feature = "devtools"))]
unsafe fn reter_no_do_setup(setor: usize, setup: usize) -> Option<[u64; 2]> {
    let _guarda = ESCRITA_COMPACTADA.lock().ok()?;
    let no = u64::from_le_bytes(ler(setup + NODESETUP_NO_OFF)?);
    let indice = obter_campo(setup, campo(5)?)? as usize;
    let array = ler::<16>(setor + SECTOR_NODES)?;
    let nodes = bwms_primitives::dynarray::DynArray::decodificar(&array, 0)?;
    let entrada = entrada_do_no(nodes.entries as usize, nodes.size, nodes.capacity, indice)?;
    let [objeto, bloco] = [u64::from_le_bytes(ler(entrada)?), u64::from_le_bytes(ler(entrada + 8)?)];
    (objeto != 0 && objeto == no && travar_fraco(bloco)).then_some([objeto, bloco])
}

#[cfg(feature = "devtools")]
unsafe extern "C" fn medir_layout_do_no(_c: *mut c_void, frame: *mut c_void, out: *mut c_void, _rt: i64) {
    let args = rtti::read_params_consuming(current_native_func(), frame);
    let setor = setor_do_arg(&args);
    let resultado = (|| {
        let setup = endereco_do_setup(setups(setor)?, args.get(1)?.0 as i32)?;
        let mut handle = reter_no_do_setup(setor as usize, setup)?;
        let objeto = handle[0] as usize;
        let classe = rtti::class_of(objeto as *mut c_void);
        let campo_da_vm = ler(objeto + 0x30).map(u64::from_le_bytes);
        soltar_handle(&mut handle);
        if !classe_deriva_de_nome(classe, cname("worldNode")) {
            return Some(-2);
        }
        let campo_da_vm = campo_da_vm?;
        crate::log_dev!("[worldNode] classe pelo RTTI={classe:p}; campo +0x30={campo_da_vm:#018x}");
        Some(i32::from(campo_da_vm == classe as u64))
    })().unwrap_or(-1);
    write_i32_ret(out, resultado);
}

unsafe fn obter_campo(setup: usize, campo: Campo) -> Option<u64> {
    match campo {
        Campo::Compactado {
            deslocamento,
            mascara,
        } => {
            let palavra = u64::from_le_bytes(ler(setup + PALAVRA_COMPACTADA)?);
            Some((palavra >> deslocamento) & mascara)
        }
        Campo::Uint32(offset) => Some(u32::from_le_bytes(ler(setup + offset)?) as u64),
        Campo::Uint8(offset) => Some(ler::<1>(setup + offset)?[0] as u64),
        Campo::Uint64(offset) => Some(u64::from_le_bytes(ler(setup + offset)?)),
    }
}

unsafe fn atualizar_campo(setup: usize, campo: Campo, valor: u64, operacao: i32) -> bool {
    match campo {
        Campo::Compactado {
            deslocamento,
            mascara,
        } => {
            let Ok(_guarda) = ESCRITA_COMPACTADA.lock() else {
                return false;
            };
            let destino = setup + PALAVRA_COMPACTADA;
            let Some(palavra) = ler(destino).map(u64::from_le_bytes) else {
                return false;
            };
            let antigo = (palavra >> deslocamento) & mascara;
            let novo = match operacao {
                0 => valor,
                1 if deslocamento == 19 => antigo | valor,
                2 if deslocamento == 19 => antigo & !valor,
                _ => return false,
            };
            let muda = mascara << deslocamento;
            let atualizado = (palavra & !muda) | ((novo & mascara) << deslocamento);
            atualizado == palavra || escrever(destino, &atualizado.to_le_bytes())
        }
        Campo::Uint32(offset) if operacao == 0 => {
            escrever(setup + offset, &(valor as u32).to_le_bytes())
        }
        Campo::Uint8(offset) if operacao == 0 && valor <= 1 => {
            escrever(setup + offset, &[valor as u8])
        }
        Campo::Uint64(offset) if operacao == 0 => escrever(setup + offset, &valor.to_le_bytes()),
        _ => false,
    }
}

/// Mesmo índice e ponteiro do nó para os dois caminhos de escrita do BWMS.
pub(super) unsafe fn substituir_no(setup: *mut u8, no: u64, indice: usize) -> bool {
    if no == 0 || indice as u64 > SETUP_NO_INDICE_MASCARA {
        return false;
    }
    let Ok(_guarda) = ESCRITA_COMPACTADA.lock() else { return false };
    let campo = setup.add(PALAVRA_COMPACTADA).cast::<u64>();
    campo.write_unaligned((campo.read_unaligned() & !SETUP_NO_INDICE_MASCARA) | indice as u64);
    setup.add(NODESETUP_NO_OFF).cast::<u64>().write_unaligned(no);
    true
}

unsafe extern "C" fn gravar_indice(_c: *mut c_void, frame: *mut c_void, out: *mut c_void, _rt: i64) {
    let args = rtti::read_params_consuming(current_native_func(), frame);
    let gravou = (|| {
        let setor = setor_do_arg(&args);
        let indice = usize::try_from(args.get(1)?.0 as i32).ok()?;
        let novo_indice = usize::from(args.get(2)?.0 as u16);
        let registros = setups(setor)?;
        let (setup, no, _) = setup_e_no_no_setor(setor, registros, indice, novo_indice)?;
        Some(substituir_no(setup, no, novo_indice))
    })();
    write_bool_ret(out, gravou.unwrap_or(false));
}

/// Campos geométricos do formato 68. O vetor de 3 componentes não inclui o campo vizinho.
fn geometria(codigo: i32) -> Option<(usize, usize)> {
    match codigo {
        0 => Some((0x00, 16)),
        1 => Some((0x10, 16)),
        2 => Some((0x20, 12)),
        3 => Some((0x38, 12)),
        4 => Some((0x7c, 4)),
        5 => Some((0x2c, 12)),
        6 => Some((0x78, 4)),
        7 => Some((0x00, 32)),
        _ => None,
    }
}

unsafe fn ler_geometria<const N: usize>(setup: usize, codigo: i32) -> Option<[u8; N]> {
    let (offset, largura) = geometria(codigo)?;
    let mut dados = [0; N];
    read_chunk(setup + offset, dados.get_mut(..largura)?).then_some(dados)
}

unsafe fn escrever_geometria(setup: usize, codigo: i32, dados: &[u8]) -> Option<bool> {
    let (offset, largura) = geometria(codigo)?;
    Some(escrever(setup + offset, dados.get(..largura)?))
}

unsafe extern "C" fn ler_vetor(_c: *mut c_void, frame: *mut c_void, out: *mut c_void, _rt: i64) {
    let args = rtti::read_params_consuming(current_native_func(), frame);
    let valor = (|| ler_geometria(setup_do_arg(&args)?, args.get(2)?.0 as i32))();
    write_raw16_ret(out, &valor.unwrap_or_default());
}

unsafe extern "C" fn ler_transform(_c: *mut c_void, frame: *mut c_void, out: *mut c_void, _rt: i64) {
    let args = rtti::read_params_consuming(current_native_func(), frame);
    let valor = setup_do_arg(&args).and_then(|setup| ler_geometria::<32>(setup, 7)).unwrap_or_default();
    if !out.is_null() {
        std::ptr::copy_nonoverlapping(valor.as_ptr(), out.cast::<u8>(), valor.len());
    }
}

unsafe extern "C" fn gravar_geometria(_c: *mut c_void, frame: *mut c_void, out: *mut c_void, _rt: i64) {
    let (args, vetores) = rtti::read_params_consuming_with_raw16(current_native_func(), frame);
    let gravou = (|| {
        let setup = setup_do_arg(&args)?;
        let codigo = args.get(2)?.0 as i32;
        let primeiro = vetores.get(3)?.as_ref()?;
        if codigo == 7 {
            let mut transform = [0; 32];
            transform[..16].copy_from_slice(primeiro);
            transform[16..].copy_from_slice(vetores.get(4)?.as_ref()?);
            escrever_geometria(setup, codigo, &transform)
        } else {
            escrever_geometria(setup, codigo, primeiro)
        }
    })();
    write_bool_ret(out, gravou.unwrap_or(false));
}

unsafe extern "C" fn contar(_c: *mut c_void, frame: *mut c_void, out: *mut c_void, _rt: i64) {
    let args = rtti::read_params_consuming(current_native_func(), frame);
    let total = setups(setor_do_arg(&args)).map_or(0, |(_, total)| total);
    write_i32_ret(out, total as i32);
}

unsafe extern "C" fn ler_campo(_c: *mut c_void, frame: *mut c_void, out: *mut c_void, _rt: i64) {
    let args = rtti::read_params_consuming(current_native_func(), frame);
    let valor = (|| obter_campo(setup_do_arg(&args)?, campo(args.get(2)?.0 as i32)?))();
    write_uint_ret(out, valor.unwrap_or(0), 8);
}

unsafe extern "C" fn gravar_campo(_c: *mut c_void, frame: *mut c_void, out: *mut c_void, _rt: i64) {
    let args = rtti::read_params_consuming(current_native_func(), frame);
    let gravou = (|| {
        let setup = setup_do_arg(&args)?;
        let codigo = args.get(2)?.0 as i32;
        if codigo == 5 {
            return None;
        }
        Some(atualizar_campo(
            setup,
            campo(codigo)?,
            args.get(3)?.0,
            args.get(4)?.0 as i32,
        ))
    })();
    write_bool_ret(out, gravou.unwrap_or(false));
}

unsafe extern "C" fn ler_preboost(_c: *mut c_void, frame: *mut c_void, out: *mut c_void, _rt: i64) {
    let args = rtti::read_params_consuming(current_native_func(), frame);
    let valor = setup_do_arg(&args)
        .and_then(|setup| ler::<12>(setup + 0x44))
        .unwrap_or_default();
    if !out.is_null() {
        std::ptr::copy_nonoverlapping(valor.as_ptr(), out.cast::<u8>(), valor.len());
    }
}

unsafe extern "C" fn gravar_preboost(
    _c: *mut c_void,
    frame: *mut c_void,
    out: *mut c_void,
    _rt: i64,
) {
    let args = rtti::read_params_consuming(current_native_func(), frame);
    let gravou = (|| {
        let setup = setup_do_arg(&args)?;
        let mut valor = [0; 12];
        for (destino, origem) in valor.chunks_exact_mut(4).zip(args.get(2..5)?) {
            destino.copy_from_slice(&(origem.0 as u32).to_le_bytes());
        }
        Some(escrever(setup + 0x44, &valor))
    })();
    write_bool_ret(out, gravou.unwrap_or(false));
}

pub(super) unsafe fn registrar(reg: &Registry, proto: *mut c_void) {
    let setor = "handle:IScriptable";
    let nativas: [(&str, &[&str], NativeHandler); 11] = [
        ("BwmsNodeSetupCount", &[setor], contar),
        ("BwmsNodeSetupRead", &[setor, "Int32", "Int32"], ler_campo),
        (
            "BwmsNodeSetupWrite",
            &[setor, "Int32", "Int32", "Uint64", "Int32"],
            gravar_campo,
        ),
        ("BwmsNodeSetupPreboost", &[setor, "Int32"], ler_preboost),
        (
            "BwmsNodeSetupSetPreboost",
            &[setor, "Int32", "Float", "Float", "Float"],
            gravar_preboost,
        ),
        ("BwmsNodeSetupSetIndex", &[setor, "Int32", "Uint16"], gravar_indice),
        ("BwmsNodeSetupVector", &[setor, "Int32", "Int32"], ler_vetor),
        ("BwmsNodeSetupTransform", &[setor, "Int32"], ler_transform),
        ("BwmsNodeSetupSetGeometry", &[setor, "Int32", "Int32", "Vector4", "Vector4"], gravar_geometria),
        ("BwmsNodeSetupGlobalIdFromHash", &["Uint64"], tramp_identidade_8_bytes),
        ("BwmsNodeSetupGlobalIdToHash", &["GlobalNodeID"], tramp_identidade_8_bytes),
    ];
    for (nome, tipos, handler) in nativas {
        let registrado = register_argful_by_types(reg, proto, tipos, nome, nome, handler);
        crate::log_dev!("[reg] {nome} registrado={registrado}");
    }
    #[cfg(feature = "devtools")]
    {
        let nome = "BwmsNodeSetupProvarLayoutDoNo";
        let registrado = register_argful_by_types(reg, proto, &[setor, "Int32"], nome, nome, medir_layout_do_no);
        crate::log_dev!("[reg] {nome} registrado={registrado}");
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn no_do_setup_retem_so_o_handle_que_corresponde_ao_ponteiro_e_indice() {
        use std::sync::atomic::{AtomicU32, Ordering};

        let contagem = [AtomicU32::new(1), AtomicU32::new(1)];
        let objeto = 0x1234;
        let nos = [[0u64; 2], [objeto, contagem.as_ptr() as u64]];
        let mut setor = [0u64; SECTOR_NODES / 8 + 2];
        setor[SECTOR_NODES / 8] = nos.as_ptr() as u64;
        setor[SECTOR_NODES / 8 + 1] = 2 | (2 << 32);
        let mut setup = [0u64; SETUP_SIZE / 8];
        let obter = |setup: &[u64]| unsafe {
            reter_no_do_setup(setor.as_ptr() as usize, setup.as_ptr() as usize)
        };
        setup[PALAVRA_COMPACTADA / 8] = 1 | (0x21 << 19);
        setup[NODESETUP_NO_OFF / 8] = objeto;
        let mut handle = obter(&setup).expect("nó retido pelo setor");
        assert_eq!(handle, nos[1]);
        assert_eq!(contagem[0].load(Ordering::SeqCst), 2);
        unsafe { soltar_handle(&mut handle) };
        assert_eq!(contagem[0].load(Ordering::SeqCst), 1);

        setup[NODESETUP_NO_OFF / 8] = objeto + 1;
        assert_eq!(obter(&setup), None);
        assert_eq!(contagem[0].load(Ordering::SeqCst), 1);
        setup[NODESETUP_NO_OFF / 8] = objeto;
        setup[PALAVRA_COMPACTADA / 8] = 2;
        assert_eq!(obter(&setup), None);
        setup[PALAVRA_COMPACTADA / 8] = 1;
        contagem[0].store(0, Ordering::SeqCst);
        assert_eq!(obter(&setup), None);
    }

    #[test]
    fn recusa_formato_desconhecido_e_indices_fora_do_setor() {
        let mut setor = [0u64; 16];
        let dados = [0u64; SETUP_SIZE / 8 * 2];
        setor[SECTOR_NODEBUFFER / 8] = dados.as_ptr() as u64;
        setor[SECTOR_NODEBUFFER / 8 + 1] = (SETUP_SIZE * 2) as u64;
        let base = setor.as_mut_ptr();
        let sec = base.cast();
        let versao = |v| unsafe { base.add(VERSAO_DO_BUFFER / 8).write(v) };
        versao(62);
        assert!(unsafe { setups(sec) }.is_none());
        versao(69);
        assert!(unsafe { setups(sec) }.is_none());
        versao(68);
        let valido = unsafe { setups(sec) }.expect("buffer válido");
        assert_eq!(endereco_do_setup(valido, -1), None);
        assert_eq!(endereco_do_setup(valido, 2), None);
        assert_eq!(
            endereco_do_setup(valido, 1),
            Some(dados.as_ptr() as usize + SETUP_SIZE)
        );
    }

    #[test]
    fn campos_compactados_preservam_os_vizinhos() {
        let mut dados = [0u64; SETUP_SIZE / 8];
        let alvo = dados.as_mut_ptr() as usize;
        let ler = |id| unsafe { obter_campo(alvo, campo(id).expect("campo conhecido")) };
        let alterar = |id, valor, op| unsafe {
            atualizar_campo(alvo, campo(id).expect("campo conhecido"), valor, op)
        };
        dados[PALAVRA_COMPACTADA / 8] = 65801;
        dados[0x80 / 8] = 0xbbaa_9900_0000_0000;
        assert!(alterar(0, 0x10, 1));
        assert!(alterar(1, 0xe3, 0));
        assert!(alterar(2, 0x80ff, 0));
        assert!(alterar(0, 0x04, 1));
        assert!(alterar(0, 0x10, 2));
        assert_eq!(
            [ler(0), ler(1), ler(2), ler(5)],
            [Some(4), Some(0xe3), Some(0x80ff), Some(65801)]
        );
        assert!(alterar(3, u32::MAX as u64, 0));
        assert!(alterar(4, 1, 0));
        assert!(!alterar(4, 2, 0));
        assert_eq!(dados[0x80 / 8], 0xbbaa_9901_ffff_ffff);
        assert!(alterar(0, u64::MAX, 0));
        assert_eq!(ler(0), Some(0x1fffff));
        assert_eq!(
            [ler(1), ler(2), ler(5)],
            [Some(0xe3), Some(0x80ff), Some(65801)]
        );
    }

    #[test]
    fn escrita_recusa_endereco_invalido() {
        assert!(!unsafe { atualizar_campo(0x1000, Campo::Uint32(0x80), 3, 0) });
    }

    #[test]
    fn geometria_do_setup_respeita_o_tamanho_de_cada_campo() {
        let mut dados = [0x35u8; SETUP_SIZE];
        let alvo = dados.as_mut_ptr() as usize;
        let transform = std::array::from_fn::<_, 32, _>(|i| i as u8);
        unsafe {
            assert_eq!(escrever_geometria(alvo, 7, &transform[..16]), None);
            assert_eq!(dados, [0x35; SETUP_SIZE]);
            assert_eq!(escrever_geometria(alvo, 7, &transform), Some(true));
            assert_eq!(ler_geometria::<32>(alvo, 7), Some(transform));
            assert_eq!(ler_geometria::<16>(alvo, 7), None);
            assert_eq!(ler_geometria::<16>(alvo, 0).as_ref().map(|d| &d[..]), Some(&transform[..16]));
            assert_eq!(ler_geometria::<16>(alvo, 1).as_ref().map(|d| &d[..]), Some(&transform[16..]));
            assert_eq!(escrever_geometria(alvo, 2, &[0xa2; 16]), Some(true));
            let mut escala = [0; 16];
            escala[..12].fill(0xa2);
            assert_eq!(ler_geometria::<16>(alvo, 2), Some(escala));
            assert_eq!(escrever_geometria(alvo, 4, &[0xc4; 16]), Some(true));
            assert_eq!(escrever_geometria(alvo, -1, &[0; 16]), None);
        }
        assert_eq!(&dados[0x2c..0x38], &[0x35; 12]);
        assert_eq!(&dados[0x78..0x84], &[0x35, 0x35, 0x35, 0x35, 0xc4, 0xc4, 0xc4, 0xc4, 0x35, 0x35, 0x35, 0x35]);
    }

    #[test]
    fn ids_do_no_e_indice_preservam_campos_vizinhos() {
        let mut dados = [u64::MAX; SETUP_SIZE / 8];
        let setup = dados.as_mut_ptr().cast();
        unsafe {
            let k = campo(6).expect("ID global");
            let proxy = campo(7).expect("ID do proxy");
            assert!(atualizar_campo(setup as usize, k, 0x1020_3040_5060_7080, 0));
            assert!(atualizar_campo(setup as usize, proxy, 0xdedb_dada_c0fe_fea1, 0));
            assert_eq!(obter_campo(setup as usize, k), Some(0x1020_3040_5060_7080));
            assert_eq!(obter_campo(setup as usize, proxy), Some(0xdedb_dada_c0fe_fea1));
            assert!(!substituir_no(setup, 0, 88));
            assert!(!substituir_no(setup, 0xbeef, SETUP_NO_INDICE_MASCARA as usize + 1));
            assert_eq!(dados[NODESETUP_NO_OFF / 8], u64::MAX);
            assert!(substituir_no(setup, 0xbeef, 88));
        }
        assert_eq!(dados[NODESETUP_NO_OFF / 8], 0xbeef);
        assert_eq!(dados[PALAVRA_COMPACTADA / 8], (u64::MAX & !SETUP_NO_INDICE_MASCARA) | 88);
        assert_eq!(dados[0x68 / 8], u64::MAX);
    }
}
