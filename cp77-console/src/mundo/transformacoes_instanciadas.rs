use super::{setor_no, setor_no_tamanho};
use crate::cname::cname;
#[cfg(any(test, feature = "devtools"))]
use crate::diagnostico::DADO_COZIDO_APARENCIA;
#[cfg(feature = "devtools")]
use crate::diagnostico::INSTANCIA_SCALE_OFF;
use crate::diagnostico::{
    DADO_COZIDO_MESH, DADO_COZIDO_TAM, INSTANCIA_TAM, NO_INSTANCIADO_BUFFER, NO_INSTANCIADO_DADOS,
    NO_INSTANCIADO_FAIXAS, NO_INSTANCIADO_TRANSFORMS,
};
#[cfg(feature = "devtools")]
use crate::macos::{mach_task_self_, mach_vm_write, KERN_SUCCESS};
use crate::memoria::read_chunk;
#[cfg(feature = "devtools")]
use crate::register::write_bool_ret;
use crate::register::{current_native_func, register_argful_by_types, write_i32_ret};
use crate::rtti::{self, Registry};
use bwms_primitives::dynarray::DynArray;
use std::ffi::c_void;

const TAMANHO: usize = 0x98;
const VERSAO: usize = 0x90;
const TAM_FAIXA: usize = 4;

pub(super) struct MalhaCozida {
    versao: u8,
    buffer: BufferDeTransformacoes,
    dados: DynArray,
    faixas: DynArray,
}

pub(super) unsafe fn classe_cozida(classe: *mut c_void, tamanho: usize) -> bool {
    tamanho == TAMANHO
        && rtti::type_name_hash(classe) == cname("worldInstancedMeshNode")
        && matches!(rtti::resolve_prop_in_class(classe, "cookedWorldTransformsBuffer"),
            Some((off, _, false)) if off as usize == NO_INSTANCIADO_BUFFER)
        && matches!(rtti::resolve_prop_in_class(classe, "version"),
            Some((off, _, false)) if off as usize == VERSAO)
}

impl MalhaCozida {
    pub(super) unsafe fn ler_no(no: *const u8) -> Option<Self> {
        let tamanho = setor_no_tamanho(no)?;
        if !classe_cozida(rtti::class_of(no as *mut c_void), tamanho) {
            return None;
        }
        let mut copia = [0; TAMANHO];
        read_chunk(no as usize, &mut copia).then_some(())?;
        Self::decodificar(&copia)
    }

    fn decodificar(no: &[u8; TAMANHO]) -> Option<Self> {
        let array = |off, passo: usize| {
            let a = DynArray::decodificar(no, off)?;
            if !a.estrutura_valida() || !a.capacidade_plausivel() {
                return None;
            }
            (a.entries as usize).checked_add((a.size as usize).checked_mul(passo)?)?;
            Some(a)
        };
        let versao = no[VERSAO];
        let transformacoes = array(NO_INSTANCIADO_TRANSFORMS, INSTANCIA_TAM)?;
        let dados = array(NO_INSTANCIADO_DADOS, DADO_COZIDO_TAM)?;
        let faixas = array(NO_INSTANCIADO_FAIXAS, TAM_FAIXA)?;
        // Com transformações em memória, o motor deixa de usar o DataBuffer.
        if versao != 2 || transformacoes.size != 0 || dados.size != faixas.size {
            return None;
        }
        let buffer = BufferDeTransformacoes::decodificar(
            no[NO_INSTANCIADO_BUFFER..NO_INSTANCIADO_BUFFER + 12]
                .try_into()
                .ok()?,
        )?;
        if (dados.size == 0) != (buffer.quantidade == 0) {
            return None;
        }
        Some(Self {
            versao,
            buffer,
            dados,
            faixas,
        })
    }

    pub(super) fn quantidade(&self) -> usize {
        self.dados.size as usize
    }

    unsafe fn faixa(&self, indice: usize) -> Option<(usize, usize)> {
        if indice >= self.quantidade() {
            return None;
        }
        let mut bytes = [0; TAM_FAIXA];
        read_chunk(
            self.faixas.entries as usize + indice * TAM_FAIXA,
            &mut bytes,
        )
        .then_some(())?;
        let inicio = u16::from_le_bytes([bytes[0], bytes[1]]) as usize;
        let quantidade = u16::from_le_bytes([bytes[2], bytes[3]]) as usize;
        if quantidade == 0 || inicio.checked_add(quantidade)? > self.buffer.quantidade {
            return None;
        }
        Some((inicio, quantidade))
    }

    unsafe fn dado(&self, indice: usize) -> Option<[u8; DADO_COZIDO_TAM]> {
        if indice >= self.quantidade() {
            return None;
        }
        let mut d = [0; DADO_COZIDO_TAM];
        read_chunk(
            self.dados.entries as usize + indice * DADO_COZIDO_TAM,
            &mut d,
        )
        .then_some(d)
    }

    pub(super) unsafe fn caixa(&self, indice: usize, dentro: usize) -> Option<u32> {
        if dentro >= DADO_COZIDO_MESH || dentro % 4 != 0 {
            return None;
        }
        self.faixa(indice)?;
        let d = self.dado(indice)?;
        Some(u32::from_le_bytes(d[dentro..dentro + 4].try_into().ok()?))
    }

    #[cfg(any(test, feature = "devtools"))]
    pub(super) unsafe fn registro(&self, indice: usize) -> Option<([u64; 10], bool, u64)> {
        let (inicio, quantidade) = self.faixa(indice)?;
        let d = self.dado(indice)?;
        let hash = |off: usize| Some(u64::from_le_bytes(d.get(off..off + 8)?.try_into().ok()?));
        let lod = u32::from_le_bytes(d[0x34..0x38].try_into().ok()?);
        let campos = [
            d[0x38] as u64,
            d[0x39] as u64,
            d[0x3b] as u64,
            lod as u64,
            d[0x3c] as u64,
            self.versao as u64,
            hash(DADO_COZIDO_MESH)?,
            hash(DADO_COZIDO_APARENCIA)?,
            inicio as u64,
            quantidade as u64,
        ];
        Some((campos, d[0x37] == 1, hash(DADO_COZIDO_MESH + 1)?))
    }
}

struct BufferDeTransformacoes {
    base: usize,
    quantidade: usize,
}

impl BufferDeTransformacoes {
    fn decodificar(cabecalho: [u8; 12]) -> Option<Self> {
        let base = u64::from_le_bytes(cabecalho[..8].try_into().ok()?) as usize;
        let bytes = u32::from_le_bytes(cabecalho[8..].try_into().ok()?) as usize;
        if bytes % INSTANCIA_TAM != 0 || (bytes != 0 && base == 0) {
            return None;
        }
        base.checked_add(bytes)?;
        Some(Self {
            base,
            quantidade: bytes / INSTANCIA_TAM,
        })
    }

    unsafe fn ler(&self, indice: i32) -> Option<[u8; INSTANCIA_TAM]> {
        let indice = usize::try_from(indice).ok()?;
        if indice >= self.quantidade {
            return None;
        }
        let mut dados = [0; INSTANCIA_TAM];
        read_chunk(self.base + indice * INSTANCIA_TAM, &mut dados).then_some(dados)
    }
}

unsafe fn buffer_do_no(path: &str, indice: i32) -> Option<BufferDeTransformacoes> {
    Some(MalhaCozida::ler_no(setor_no(path, indice)?)?.buffer)
}

unsafe extern "C" fn contar(_ctx: *mut c_void, frame: *mut c_void, out: *mut c_void, _rt: i64) {
    let (args, textos) = rtti::read_params_consuming_with_strings(current_native_func(), frame);
    let quantidade = (|| {
        let path = textos.first()?.as_deref()?;
        let indice = args.get(1)?.0 as i32;
        Some(buffer_do_no(path, indice)?.quantidade as i32)
    })();
    write_i32_ret(out, quantidade.unwrap_or(0));
}

#[cfg(feature = "devtools")]
unsafe extern "C" fn ler(_ctx: *mut c_void, frame: *mut c_void, out: *mut c_void, _rt: i64) {
    let mut path = None;
    let mut visitar = |indice, _tipo, argumento: *mut c_void| {
        if indice == 0 {
            path = rtti::read_cstring(argumento.cast::<u8>());
        }
    };
    let (args, refs) = rtti::read_params_consuming_with_scriptrefs_visit(
        current_native_func(),
        frame,
        &mut visitar,
    );
    let copiou = (|| {
        let path = path.as_deref()?;
        let transformacao = *refs.get(3)?;
        let escala = *refs.get(4)?;
        if transformacao == 0 || escala == 0 {
            return None;
        }
        let dados = buffer_do_no(path, args.get(1)?.0 as i32)?.ler(args.get(2)?.0 as i32)?;
        // Entrega cópias para os locais do script. A memória do setor pode
        // sair do streaming depois que esta chamada terminar.
        let escrever = |destino, bytes: &[u8]| {
            mach_vm_write(
                mach_task_self_,
                destino,
                bytes.as_ptr() as usize,
                bytes.len() as u32,
            ) == KERN_SUCCESS
        };
        Some(
            escrever(transformacao, &dados[..INSTANCIA_SCALE_OFF])
                && escrever(
                    escala,
                    &dados[INSTANCIA_SCALE_OFF..INSTANCIA_SCALE_OFF + 12],
                ),
        )
    })();
    write_bool_ret(out, copiou.unwrap_or(false));
}

pub(super) unsafe fn registrar(reg: &Registry, proto: *mut c_void) {
    let nome = "BwmsSectorCookedTransformCount";
    let _contou = register_argful_by_types(reg, proto, &["String", "Int32"], nome, nome, contar);
    crate::log_dev!("[reg] transformações de malha: contagem={_contou}");
    #[cfg(feature = "devtools")]
    {
        let nome = "BwmsReadSectorCookedTransform";
        let leu = register_argful_by_types(
            reg,
            proto,
            &[
                "String",
                "Int32",
                "Int32",
                "script_ref:WorldTransform",
                "script_ref:Vector3",
            ],
            nome,
            nome,
            ler,
        );
        crate::log_dev!("[reg] transformações de malha: leitura={leu}");
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn registrar_lista(no: &mut [u8; TAMANHO], off: usize, base: usize, capacidade: u32, n: u32) {
        no[off..off + 8].copy_from_slice(&base.to_le_bytes());
        no[off + 8..off + 12].copy_from_slice(&capacidade.to_le_bytes());
        no[off + 12..off + 16].copy_from_slice(&n.to_le_bytes());
    }

    fn no_de_teste(dados: &[[u8; DADO_COZIDO_TAM]], faixas: &[[u16; 2]]) -> [u8; TAMANHO] {
        let mut no = [0; TAMANHO];
        no[VERSAO] = 2;
        let n = dados.len() as u32;
        let f = faixas.len() as u32;
        registrar_lista(&mut no, NO_INSTANCIADO_DADOS, dados.as_ptr() as usize, n, n);
        registrar_lista(
            &mut no,
            NO_INSTANCIADO_FAIXAS,
            faixas.as_ptr() as usize,
            f,
            f,
        );
        no[NO_INSTANCIADO_BUFFER..NO_INSTANCIADO_BUFFER + 12]
            .copy_from_slice(&cabecalho(0x1000, 5 * INSTANCIA_TAM as u32));
        no
    }

    #[test]
    fn malhas_e_faixas_usa_passos_distintos_e_preserva_campos() {
        let mut dados = [[0; DADO_COZIDO_TAM]; 2];
        let faixas = [[0, 3], [3, 2]];
        let d = &mut dados[1];
        d[0..4].copy_from_slice(&(-1690.75f32).to_le_bytes());
        d[28..32].copy_from_slice(&1f32.to_le_bytes());
        d[32..40].copy_from_slice(&17u64.to_le_bytes());
        d[40..48].copy_from_slice(&33u64.to_le_bytes());
        d[52..56].copy_from_slice(&0xffff0000u32.to_le_bytes());
        d[56..62].copy_from_slice(&[1, 2, 13, 4, 224, 1]);
        let no = no_de_teste(&dados, &faixas);
        let malha = MalhaCozida::decodificar(&no).expect("cabeçalho v2");
        unsafe {
            assert_eq!(malha.quantidade(), 2);
            assert_eq!(
                malha.registro(1).map(|r| r.0),
                Some([1, 2, 4, 0xffff0000, 224, 2, 17, 33, 3, 2])
            );
            assert_eq!(malha.caixa(1, 0), Some((-1690.75f32).to_bits()));
            assert_eq!(malha.caixa(1, 28), Some(1f32.to_bits()));
            assert_eq!(malha.caixa(1, 29), None);
            assert_eq!(malha.caixa(1, 32), None);
            assert_eq!(malha.caixa(2, 0), None);
            assert_eq!(malha.registro(usize::MAX), None);
        }
    }

    #[test]
    fn recusa_versao_inesperada_vetores_incoerentes_e_transformacoes_ativas() {
        let dados = [[0; DADO_COZIDO_TAM]; 1];
        let faixas = [[0, 5]];
        let original = no_de_teste(&dados, &faixas);
        let mut no = original;
        no[VERSAO] = 1;
        assert!(MalhaCozida::decodificar(&no).is_none());
        for (off, base, cap, n) in [
            (NO_INSTANCIADO_DADOS, 0x1000, 0, 1),
            (NO_INSTANCIADO_DADOS, 0x1000, 0xffff_ffff, 1),
            (NO_INSTANCIADO_DADOS, usize::MAX - 4, 1, 1),
            (NO_INSTANCIADO_FAIXAS, 0, 1, 1),
            (NO_INSTANCIADO_FAIXAS, 0x1000, 2, 2),
            (NO_INSTANCIADO_TRANSFORMS, 0x1000, 1, 1),
        ] {
            let mut no = original;
            registrar_lista(&mut no, off, base, cap, n);
            assert!(MalhaCozida::decodificar(&no).is_none());
        }
    }

    #[test]
    fn faixa_fora_do_buffer_ou_ilegivel_nao_fornece_caixa_nem_registro() {
        let dados = [[0; DADO_COZIDO_TAM]; 1];
        for f in [[4, 2], [0, 0], [u16::MAX, 4]] {
            let faixas = [f];
            let mut no = no_de_teste(&dados, &faixas);
            for ilegivel in [false, true] {
                if ilegivel {
                    registrar_lista(&mut no, NO_INSTANCIADO_FAIXAS, 1, 1, 1);
                }
                let malha = MalhaCozida::decodificar(&no).expect("cabeçalho");
                unsafe {
                    assert_eq!(malha.caixa(0, 0), None);
                    assert_eq!(malha.registro(0), None);
                }
            }
        }
    }

    fn cabecalho(base: usize, bytes: u32) -> [u8; 12] {
        let mut buffer = [0; 12];
        buffer[..8].copy_from_slice(&(base as u64).to_le_bytes());
        buffer[8..].copy_from_slice(&bytes.to_le_bytes());
        buffer
    }

    #[test]
    fn le_48_bytes_do_elemento_pedido_e_recusa_indices_fora_da_faixa() {
        let dados = [[0x12; INSTANCIA_TAM], [0x34; INSTANCIA_TAM]];
        let buffer = BufferDeTransformacoes::decodificar(cabecalho(
            dados.as_ptr() as usize,
            std::mem::size_of_val(&dados) as u32,
        ))
        .expect("buffer válido");
        assert_eq!(buffer.quantidade, 2);
        unsafe {
            assert_eq!(buffer.ler(0), Some(dados[0]));
            assert_eq!(buffer.ler(1), Some(dados[1]));
            assert_eq!(buffer.ler(-1), None);
            assert_eq!(buffer.ler(2), None);
        }
    }

    #[test]
    fn aceita_vazio_e_recusa_cabecalho_corrompido_e_memoria_ilegivel() {
        let decodificar = |base, bytes| BufferDeTransformacoes::decodificar(cabecalho(base, bytes));
        assert_eq!(decodificar(0, 0).map(|b| b.quantidade), Some(0));
        assert!(decodificar(0, 48).is_none());
        assert!(decodificar(0x1000, 47).is_none());
        assert!(decodificar(usize::MAX - 16, 48).is_none());
        let buffer = decodificar(1, 48).expect("cabeçalho com endereço fora da memória");
        assert_eq!(unsafe { buffer.ler(0) }, None);
    }
}
