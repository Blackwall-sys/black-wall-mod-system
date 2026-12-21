//! Glifos Han e pontuação chinesa rasterizados com as fontes do macOS.

use super::malha_de_desenho::{ALTURA_GLIFO, ATLAS_A, ATLAS_L, CELULA_A, LARGURA_GLIFO};
use std::ffi::{c_char, c_void, CStr};
use std::ptr::{self, NonNull};

pub(super) const LARGURA: usize = 2 * LARGURA_GLIFO;
const POR_LINHA: usize = ATLAS_L / LARGURA;
const FAIXAS: [(u16, u16); 4] = [
    (0x3000, 0x303f),
    (0x4e00, 0x9fff),
    (0xff01, 0xff60),
    (0xffe0, 0xffe6),
];
const TOTAL: usize = 64 + 0x5200 + 96 + 7;
pub(super) const LINHAS: usize = TOTAL.div_ceil(POR_LINHA);

pub(super) fn indice(c: char) -> Option<usize> {
    let c = u16::try_from(c as u32).ok()?;
    if c < FAIXAS[0].0 {
        return None;
    }
    let mut inicio = 0;
    for (de, ate) in FAIXAS {
        if (de..=ate).contains(&c) {
            return Some(inicio + usize::from(c - de));
        }
        inicio += usize::from(ate - de) + 1;
    }
    None
}

pub(super) fn posicao(i: usize) -> (usize, usize) {
    ((i % POR_LINHA) * LARGURA, (1 + i / POR_LINHA) * CELULA_A)
}

#[repr(C)]
struct Ponto {
    x: f64,
    y: f64,
}

#[link(name = "CoreText", kind = "framework")]
extern "C" {
    fn CTFontCreateWithName(
        nome: *const c_void,
        tamanho: f64,
        matriz: *const c_void,
    ) -> *mut c_void;
    fn CTFontGetGlyphsForCharacters(
        fonte: *const c_void,
        caracteres: *const u16,
        glifos: *mut u16,
        total: isize,
    ) -> bool;
    fn CTFontDrawGlyphs(
        fonte: *const c_void,
        glifos: *const u16,
        pontos: *const Ponto,
        total: usize,
        contexto: *mut c_void,
    );
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGColorSpaceCreateDeviceGray() -> *mut c_void;
    fn CGBitmapContextCreate(
        dados: *mut c_void,
        l: usize,
        a: usize,
        bits: usize,
        passo: usize,
        espaco: *mut c_void,
        info: u32,
    ) -> *mut c_void;
    fn CGContextSetGrayFillColor(contexto: *mut c_void, branco: f64, alfa: f64);
    fn CGContextSetShouldSmoothFonts(contexto: *mut c_void, suavizar: bool);
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFStringCreateWithCString(
        alocador: *const c_void,
        texto: *const c_char,
        codificacao: u32,
    ) -> *mut c_void;
    fn CFRelease(objeto: *mut c_void);
}

struct Referencia(NonNull<c_void>);

impl Referencia {
    fn nova(ptr: *mut c_void) -> Option<Self> {
        NonNull::new(ptr).map(Self)
    }

    fn ptr(&self) -> *mut c_void {
        self.0.as_ptr()
    }
}

impl Drop for Referencia {
    fn drop(&mut self) {
        unsafe { CFRelease(self.ptr()) };
    }
}

unsafe fn fonte(nome: &CStr) -> Option<Referencia> {
    const UTF8: u32 = 0x0800_0100;
    let nome = Referencia::nova(CFStringCreateWithCString(ptr::null(), nome.as_ptr(), UTF8))?;
    Referencia::nova(CTFontCreateWithName(nome.ptr(), 12.0, ptr::null()))
}

/// Preenche o atlas em lotes de glifos. Devolve as células que precisam do `?` da fonte do console.
pub(super) fn rasterizar(mascara: &mut [u8]) -> Vec<usize> {
    assert_eq!(mascara.len(), ATLAS_L * ATLAS_A);
    let mut faltam: Vec<(usize, u16)> = FAIXAS
        .into_iter()
        .flat_map(|(de, ate)| de..=ate)
        .enumerate()
        .skip(1)
        .collect();
    unsafe {
        if let Some(espaco) = Referencia::nova(CGColorSpaceCreateDeviceGray()) {
            if let Some(ctx) = Referencia::nova(CGBitmapContextCreate(
                mascara.as_mut_ptr().cast(),
                ATLAS_L,
                ATLAS_A,
                8,
                ATLAS_L,
                espaco.ptr(),
                0,
            )) {
                CGContextSetGrayFillColor(ctx.ptr(), 1.0, 1.0);
                CGContextSetShouldSmoothFonts(ctx.ptr(), false);
                for nome in [
                    c"PingFangSC-Regular",
                    c"HiraginoSansGB-W3",
                    c"STHeitiSC-Light",
                ] {
                    let Some(fonte) = fonte(nome) else { continue };
                    let caracteres: Vec<u16> = faltam.iter().map(|&(_, c)| c).collect();
                    let mut mapa = vec![0u16; caracteres.len()];
                    CTFontGetGlyphsForCharacters(
                        fonte.ptr(),
                        caracteres.as_ptr(),
                        mapa.as_mut_ptr(),
                        caracteres.len() as isize,
                    );
                    let mut glifos = Vec::new();
                    let mut pontos = Vec::new();
                    let mut restam = Vec::new();
                    for ((i, c), glifo) in faltam.into_iter().zip(mapa) {
                        if glifo == 0 {
                            restam.push((i, c));
                        } else {
                            let (x, y) = posicao(i);
                            pontos.push(Ponto {
                                x: x as f64 + 1.0,
                                y: (ATLAS_A - y - ALTURA_GLIFO + 2) as f64,
                            });
                            glifos.push(glifo);
                        }
                    }
                    if !glifos.is_empty() {
                        CTFontDrawGlyphs(
                            fonte.ptr(),
                            glifos.as_ptr(),
                            pontos.as_ptr(),
                            glifos.len(),
                            ctx.ptr(),
                        );
                    }
                    faltam = restam;
                    if faltam.is_empty() {
                        break;
                    }
                }
            }
        }
    }
    faltam.into_iter().map(|(i, _)| i).collect()
}
