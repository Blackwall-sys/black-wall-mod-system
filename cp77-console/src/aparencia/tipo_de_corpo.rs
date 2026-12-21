use std::ffi::c_void;
use std::sync::{Arc, RwLock};

use bwms_primitives::{fnv1a64_seeded, tabelas};

use crate::cname::{cname, intern, registrar_no_pool};
use crate::register::class_is_kind_of;
use crate::rtti::{self, Arg};

struct TipoDeCorpo {
    tag: u64,
    nome: String,
}

static TIPOS: RwLock<Option<Arc<[TipoDeCorpo]>>> = RwLock::new(None);

fn tipos_da_tabela(texto: &str) -> Vec<TipoDeCorpo> {
    let mut vistos = std::collections::HashSet::new();
    tabelas::ler(texto, tabelas::TipoDeCorpo::ler)
        .flatten()
        .filter_map(|tipo| {
            let tag = fnv1a64_seeded(tipo.nome.as_bytes(), cname("Body:"));
            vistos.insert(tag).then(|| TipoDeCorpo { tag, nome: tipo.nome.to_owned() })
        })
        .collect()
}

pub(crate) fn carregar(texto: &str) {
    let tipos = tipos_da_tabela(texto);
    if let Ok(mut atual) = TIPOS.write() {
        *atual = (!tipos.is_empty()).then(|| tipos.into());
    }
}

fn procurar_tipo(tipos: &[TipoDeCorpo], mut tem_tag: impl FnMut(u64) -> bool) -> Option<&str> {
    tipos.iter().find(|tipo| tem_tag(tipo.tag)).map(|tipo| tipo.nome.as_str())
}

unsafe fn tipo_do_dono(dono: *mut c_void, tipos: &[TipoDeCorpo]) -> Option<&str> {
    if !rtti::sane(dono) {
        return None;
    }
    let reg = crate::registry()?;
    let classe = rtti::class_of(dono);
    // Os predicados vanilla consultam as duas listas da entidade sem disparar a
    // consulta de tags de roupas do TransactionSystem, que também usa sufixos.
    let entidade = rtti::resolve_in_class(classe, "HasTag");
    let visual = rtti::resolve_in_class(classe, "MatchVisualTag");
    let tem = |funcao: Option<&rtti::ResolvedFn>, tag| {
        funcao.and_then(|f| rtti::call_func(f, dono, &[Arg::CName(tag)])).is_some_and(|r| r[0] != 0)
    };
    if let Some(tipo) = procurar_tipo(tipos, |tag| tem(entidade.as_ref(), tag) || tem(visual.as_ref(), tag)) {
        return Some(tipo);
    }

    let classe_morph = reg.class_by_name("entMorphTargetSkinnedMeshComponent");
    // `entEntity::components`, a mesma lista usada na mescla e troca de componentes.
    for [instancia, _] in super::handles_do_dynarray(dono.cast::<u8>().wrapping_add(0xa0)).into_iter().rev() {
        let componente = instancia as *mut c_void;
        if !rtti::sane(componente) {
            continue;
        }
        let nome = crate::memoria::read_u64((instancia as usize).wrapping_add(0x40));
        let classe = rtti::class_of(componente);
        let tags = if class_is_kind_of(classe, classe_morph) {
            rtti::resolve_prop_in_class(classe, "tags")
                .filter(|&(_, tipo, _)| rtti::type_name_getname(tipo) == cname("redTagList"))
                .map(|(off, _, holder)| rtti::field_ptr(componente, off, holder))
                .map(|campo| super::valores_u64_do_dynarray(campo.cast()))
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        if let Some(tipo) = procurar_tipo(tipos, |tag| nome == Some(tag) || tags.contains(&tag)) {
            return Some(tipo);
        }
    }
    None
}

pub(super) unsafe extern "C" fn tramp_tipo_de_corpo(_c: *mut c_void, frame: *mut c_void, out: *mut c_void, _rt: i64) {
    let tipos = TIPOS.read().ok().and_then(|tipos| tipos.as_ref().cloned());
    let resolvido = if let Some(tipos) = tipos {
        let (_, dono, _) = super::vida_util::ler_argumentos(frame, None);
        let dono = super::vida_util::DonoDaAparencia::ponteiro(dono.as_ref());
        tipo_do_dono(dono, &tipos).map(registrar_no_pool).filter(|&nome| nome != 0)
    } else {
        rtti::read_params_consuming(crate::register::current_native_func(), frame);
        None
    };
    crate::register::write_uint_ret(out, resolvido.unwrap_or_else(|| intern("BaseBody")), 8);
}

#[test]
fn tipos_de_corpo_usam_prefixo_e_ordem_da_configuracao() {
    let tipos = tipos_da_tabela("female | mod/rosto.inkcharcustomization\nbodyType | Primeiro\nbodyType | Segundo\nbodyType | Primeiro\n");
    assert_eq!(tipos.len(), 2);
    assert_eq!(procurar_tipo(&tipos, |tag| tag == cname("Body:Segundo")), Some("Segundo"));
    assert_eq!(procurar_tipo(&tipos, |tag| [cname("Body:Segundo"), cname("Body:Primeiro")].contains(&tag)), Some("Primeiro"));
    assert_eq!(procurar_tipo(&tipos, |tag| tag == cname("Segundo")), None);
    assert!(tipos_da_tabela("").is_empty());
}
