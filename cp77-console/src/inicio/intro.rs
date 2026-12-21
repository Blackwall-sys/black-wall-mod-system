//! Na Steam 2.51 o fim de game_intro depende do relógio da sequência ink,
//! mesmo com a imagem e o som dos vídeos de abertura desativados no Bink.

use crate::{memoria, rtti, GameBuild};
use bwms_primitives::{fnv1a64, fnv1a64_seeded, resource_path_hash, FNV1A64_OFFSET};
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};

const CAMINHO: u64 =
    resource_path_hash(r"base\gameplay\gui\fullscreen\splash_screen_loading\splash_screen_loading_animations.inkanim");
const SEQUENCIAS: [&str; 5] = [
    "logo_train",
    "game_intro",
    "logo_train_long",
    "after_skip_pressed",
    "loc_message",
];
// A assinatura inclui a quantidade em cada definição e a classe, o atraso e a duração de cada interpolador.
const ASSINATURA_DA_INTRO: u64 = 0x916f_3a9e_15e1_cbe5;
const SEQUENCIAS_OFF: usize = 0x40;
const NOME: usize = 0x40;
const DEFINICOES: usize = 0x48;
const INTERPOLADORES: usize = 0x40;
const ATRASO: usize = 0x5c;
const DURACAO: usize = ATRASO + 4;

static PENDENTE: AtomicBool = AtomicBool::new(false);

fn habilitada(build: GameBuild, pular: bool) -> bool {
    build == GameBuild::Steam251 && pular
}

pub(crate) unsafe fn preparar(reg: &rtti::Registry) {
    if !habilitada(crate::game_build(), crate::configuracao::do_mod::config().pular_intro) {
        return;
    }
    for (nome, campo, tipo, posicao) in [
        (
            "inkanimAnimationLibraryResource",
            "sequences",
            "array:handle:inkanimSequence",
            SEQUENCIAS_OFF,
        ),
        ("inkanimSequence", "name", "CName", NOME),
        ("inkanimSequence", "definitions", "array:handle:inkanimDefinition", DEFINICOES),
        (
            "inkanimDefinition",
            "interpolators",
            "array:handle:inkanimInterpolator",
            INTERPOLADORES,
        ),
        ("inkanimInterpolator", "startDelay", "Float", ATRASO),
        ("inkanimInterpolator", "duration", "Float", DURACAO),
    ] {
        let classe = reg.class_by_name(nome);
        if classe.is_null()
            || !rtti::resolve_prop_in_class(classe, campo).is_some_and(|(off, ty, indireto)| {
                !indireto && off as usize == posicao && rtti::type_name_getname(ty) == fnv1a64(tipo.as_bytes())
            })
        {
            crate::veredito_dev!("[skipintro] RTTI incompatível em {nome}.{campo}");
            return;
        }
    }
    if crate::interface::guardar_offsets_do_inkanim(reg) {
        PENDENTE.store(true, Ordering::Release);
        crate::arquivos_do_jogo::install_dependencias_prontas_hook();
    }
}

pub(crate) fn pendente() -> bool {
    if !PENDENTE.load(Ordering::Acquire) {
        return false;
    }
    // Um mod pode remover a tela inteira. Nesse caso a busca também precisa terminar.
    if super::boot::boot_elapsed_secs() >= 30 {
        PENDENTE.store(false, Ordering::Release);
        return false;
    }
    true
}

unsafe fn classe(obj: u64, tamanho: usize) -> Option<u64> {
    if obj == 0 || !memoria::is_readable(obj as *const c_void, tamanho) {
        return None;
    }
    let tipo = rtti::class_of(obj as *mut c_void);
    (!tipo.is_null()).then(|| rtti::type_name_hash(tipo))
}

unsafe fn objetos(obj: u64, off: usize, tipo: &str) -> Option<impl ExactSizeIterator<Item = u64>> {
    if classe(obj, off + 16)? != fnv1a64(tipo.as_bytes()) {
        return None;
    }
    let (buf, n, cap) = crate::jogo::listas::dynarray_no_campo(obj as *const u8, off);
    if n == 0 || n > cap || n > 15 || !memoria::is_readable(buf.cast(), n * 16) {
        return None;
    }
    Some((0..n).map(move |i| (buf.add(i * 16) as *const u64).read_unaligned()))
}

fn registrar(mut assinatura: u64, classe: u64, tempos: [f32; 2]) -> Option<u64> {
    if !tempos.iter().all(|t| (0.0..=60.0).contains(t)) {
        return None;
    }
    assinatura = fnv1a64_seeded(&classe.to_le_bytes(), assinatura);
    for t in tempos {
        assinatura = fnv1a64_seeded(&t.to_le_bytes(), assinatura);
    }
    Some(assinatura)
}

fn plano_valido(assinatura: u64, quantidade: usize, enderecos: &mut [u64]) -> bool {
    enderecos.sort_unstable();
    assinatura == ASSINATURA_DA_INTRO && quantidade == 57 && enderecos.windows(2).all(|par| par[1] - par[0] >= 8)
}

// O motor mantém os handles fortes vivos durante OnDependenciesReady. Colete tudo antes de
// escrever. Um interpolador compartilhado também mudaria outra sequência, como loc_message.
unsafe fn plano(recurso: u64) -> Option<Vec<(*mut [f32; 2], [f32; 2])>> {
    let mut assinatura = FNV1A64_OFFSET;
    let mut tempos = Vec::with_capacity(57);
    let mut enderecos = Vec::with_capacity(81);
    let mut seqs = objetos(recurso, SEQUENCIAS_OFF, "inkanimAnimationLibraryResource")?;
    for nome in SEQUENCIAS {
        let seq = seqs.next()?;
        let defs = objetos(seq, DEFINICOES, "inkanimSequence")?;
        if memoria::read_u64(seq as usize + NOME)? != fnv1a64(nome.as_bytes()) || (nome == "game_intro" && defs.len() != 15) {
            return None;
        }
        for def in defs {
            let entradas = objetos(def, INTERPOLADORES, "inkanimDefinition")?;
            if nome == "game_intro" {
                assinatura = fnv1a64_seeded(&[entradas.len() as u8], assinatura);
            }
            for obj in entradas {
                let tipo = classe(obj, DURACAO + 4)?;
                enderecos.push(obj);
                if nome == "game_intro" {
                    let ptr = (obj as *mut u8).add(ATRASO).cast::<[f32; 2]>();
                    let atual = ptr.read_unaligned();
                    assinatura = registrar(assinatura, tipo, atual)?;
                    tempos.push((ptr, atual));
                }
            }
        }
    }
    (seqs.next().is_none() && plano_valido(assinatura, tempos.len(), &mut enderecos)).then_some(tempos)
}

pub(crate) unsafe fn ajustar(recurso: u64) {
    if crate::jogo::recursos::hash_do_caminho_do_recurso(recurso) != CAMINHO || !PENDENTE.swap(false, Ordering::AcqRel) {
        return;
    }
    let Ok(tabela) = crate::arquivos_do_jogo::PATCHES_DE_RECURSO.try_read() else {
        return;
    };
    if tabela.do_alvo(CAMINHO).next().is_some() {
        return;
    }
    drop(tabela);
    let Some(tempos) = plano(recurso) else {
        crate::veredito_dev!("[skipintro] sequência game_intro não reconhecida, mantida");
        return;
    };
    for (ptr, [atraso, duracao]) in tempos {
        // Mantenha a ordem dos eventos e as durações positivas. O vídeo conserva sua taxa de quadros.
        ptr.write_unaligned([atraso / 30.0, duracao / 30.0]);
    }
    crate::veredito_dev!(
        "[skipintro] game_intro 2.51 ajustada em memória, 57 tempos em t={}s",
        super::boot::boot_elapsed_secs()
    );
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn limita_o_ajuste_a_opcao_ativa_na_steam_251() {
        assert!(habilitada(GameBuild::Steam251, true));
        for build in [GameBuild::Steam251, GameBuild::Steam, GameBuild::Gog, GameBuild::Unknown] {
            assert!(!habilitada(build, false));
            if build != GameBuild::Steam251 {
                assert!(!habilitada(build, true));
            }
        }
        assert_eq!(CAMINHO, 0x3b68_f039_c079_1621);
    }

    #[test]
    fn recusa_tempos_desconhecidos_ou_compartilhados() {
        let mut enderecos: Vec<_> = (1..=81).rev().map(|i| i * 128).collect();
        assert!(plano_valido(ASSINATURA_DA_INTRO, 57, &mut enderecos));
        assert!(!plano_valido(ASSINATURA_DA_INTRO ^ 1, 57, &mut enderecos));
        assert!(!plano_valido(ASSINATURA_DA_INTRO, 56, &mut enderecos));
        enderecos[1] = enderecos[80];
        assert!(!plano_valido(ASSINATURA_DA_INTRO, 57, &mut enderecos));
        for t in [f32::NAN, f32::INFINITY, -0.1, 61.0] {
            assert_eq!(registrar(FNV1A64_OFFSET, 1, [0.0, t]), None);
            assert_eq!(registrar(FNV1A64_OFFSET, 1, [t, 0.0]), None);
        }
        let medir = |c, a, d| registrar(FNV1A64_OFFSET, c, [a, d]).unwrap();
        assert_ne!(medir(1, 0.0, 56.0), medir(2, 0.0, 56.0));
        assert_ne!(medir(1, 0.0, 56.0), medir(1, 0.0, 55.0));
        assert_ne!(medir(1, 0.0, 56.0), medir(1, 1.0, 56.0));
    }
}
