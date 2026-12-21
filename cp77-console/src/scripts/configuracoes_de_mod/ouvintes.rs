use super::{classe_compativel, preparar_escrita, restaurar_opcoes, CampoConfiguravel};
use crate::jogo::objetos::{fraco_vivo, soltar_fraco, soltar_handle, travar_fraco};
use crate::rtti;
use std::ffi::c_void;
use std::sync::Mutex;

#[derive(Clone, Copy, Default)]
struct Inscricoes {
    classe: bool,
    alteracoes: bool,
}

impl Inscricoes {
    fn atualizar(&mut self, alteracoes: bool, registrar: bool) {
        if alteracoes {
            self.alteracoes = registrar;
        } else {
            self.classe = registrar;
        }
    }

    fn ativa(self) -> bool {
        self.classe || self.alteracoes
    }
}

struct Ouvinte {
    fraco: [u64; 2],
    inscricoes: Inscricoes,
}

impl Drop for Ouvinte {
    fn drop(&mut self) {
        if self.fraco[1] != 0 {
            unsafe { soltar_fraco(&mut self.fraco) };
        }
    }
}

struct OuvinteAtivo {
    forte: [u64; 2],
    inscricoes: Inscricoes,
}

impl Drop for OuvinteAtivo {
    fn drop(&mut self) {
        unsafe { soltar_handle(&mut self.forte) };
    }
}

static OUVINTES: Mutex<Vec<Ouvinte>> = Mutex::new(Vec::new());

unsafe fn inscrever(objeto: *mut c_void, alteracoes: bool, registrar: bool) -> bool {
    let Ok(mut ouvintes) = OUVINTES.lock() else { return false };
    ouvintes.retain(|o| fraco_vivo(o.fraco[1]));
    if let Some(i) = ouvintes.iter().position(|o| o.fraco[0] == objeto as u64) {
        ouvintes[i].inscricoes.atualizar(alteracoes, registrar);
        if !ouvintes[i].inscricoes.ativa() {
            ouvintes.remove(i);
        }
        return true;
    }
    if !registrar {
        return true;
    }
    let mut novo = Ouvinte { fraco: [0; 2], inscricoes: Inscricoes::default() };
    if !rtti::make_weak_handle(novo.fraco.as_mut_ptr().cast(), objeto) {
        return false;
    }
    novo.inscricoes.atualizar(alteracoes, true);
    ouvintes.push(novo);
    true
}

pub(crate) unsafe extern "C" fn tramp_escutar(_ctx: *mut c_void, frame: *mut c_void, _out: *mut c_void, _rt: i64) {
    let (args, referencia) = rtti::read_params_consuming_retendo_ref(crate::register::current_native_func(), frame, 0, None);
    let [_, (alteracoes, _), (registrar, _), ..] = &*args else { return };
    let Some(referencia) = referencia else { return };
    let alvo = referencia.objeto();
    let alteracoes = rtti::bool_do_script(*alteracoes);
    let registrar = rtti::bool_do_script(*registrar);
    if rtti::sane(alvo) && inscrever(alvo, alteracoes, registrar) && registrar && !alteracoes {
        restaurar_opcoes(alvo);
    }
}

unsafe fn chamar(objeto: *mut c_void, nome: &str, args: &[rtti::Arg]) {
    let Some(funcao) = rtti::resolve_in_class(rtti::class_of(objeto), nome) else { return };
    if funcao.is_static || rtti::param_count(&funcao) as usize != args.len()
        || (!funcao.ret_type.is_null() && rtti::type_name_getname(funcao.ret_type) != crate::cname::cname("Bool"))
    {
        return;
    }
    if (0..args.len()).all(|i| rtti::fn_param_type(funcao.func, i) == crate::cname::cname("CName")) {
        rtti::call_func(&funcao, objeto, args);
    }
}

unsafe fn ouvintes_ativos() -> Vec<OuvinteAtivo> {
    let Ok(mut ouvintes) = OUVINTES.lock() else { return Vec::new() };
    ouvintes.retain(|o| fraco_vivo(o.fraco[1]));
    ouvintes.iter().filter_map(|o| {
        travar_fraco(o.fraco[1]).then(|| OuvinteAtivo { forte: o.fraco, inscricoes: o.inscricoes })
    }).collect()
}

unsafe fn notificar_variavel(ativos: &[OuvinteAtivo], callback: &str, modulo: &str, classe: &str, campo: &str) {
    let mut inscritos = ativos.iter().filter(|o| o.inscricoes.alteracoes).peekable();
    if inscritos.peek().is_none() {
        return;
    }
    let grupo = crate::cname::registrar_no_pool(&format!("/mods/{modulo}/{classe}"));
    let nome = crate::cname::registrar_no_pool(campo);
    let args = [rtti::Arg::CName(grupo), rtti::Arg::CName(nome)];
    for o in inscritos {
        chamar(o.forte[0] as *mut c_void, callback, &args);
    }
}

pub(super) unsafe fn solicitar_alteracao(modulo: &str, classe: &str, campo: &str) {
    notificar_variavel(&ouvintes_ativos(), "OnModVariableChangeRequested", modulo, classe, campo);
}

pub(super) unsafe fn entregar_alteracao(
    reg: &rtti::Registry,
    origem: *mut c_void,
    classe: &str,
    campo: &str,
    configuracao: &CampoConfiguravel,
    entrada: &str,
    mudou: bool,
) {
    let ativos = ouvintes_ativos();
    // Atualiza os objetos antes de chamar callbacks. Eles podem se inscrever e cancelar a inscrição.
    let atualizou = aplicar_a_ouvintes(&ativos, reg, origem, (classe, campo, configuracao), entrada);
    if mudou || atualizou {
        notificar_variavel(&ativos, "OnModVariableChangeAccepted", &configuracao.modulo, classe, campo);
        notificar_fim(&ativos);
    }
}

unsafe fn aplicar_a_ouvintes(
    ativos: &[OuvinteAtivo],
    reg: &rtti::Registry,
    origem: *mut c_void,
    (classe, campo, configuracao): super::ItemDoMenu<'_>,
    entrada: &str,
) -> bool {
    let mut mudou = false;
    for o in ativos.iter().filter(|o| o.inscricoes.classe) {
        let alvo = o.forte[0] as *mut c_void;
        if alvo == origem {
            continue;
        }
        let Some(classe_do_campo) = classe_compativel(reg, rtti::class_of(alvo), classe) else { continue };
        if let Some(escrita) = preparar_escrita(reg, alvo, classe_do_campo, campo, configuracao, entrada).filter(|e| e.mudou()) {
            mudou |= escrita.aplicar();
        }
    }
    mudou
}

unsafe fn notificar_fim(ativos: &[OuvinteAtivo]) {
    for o in ativos.iter().filter(|o| o.inscricoes.alteracoes) {
        chamar(o.forte[0] as *mut c_void, "OnModSettingsChange", &[]);
    }
}

#[cfg(feature = "devtools")]
pub(super) unsafe fn edicao_atualizada() {
    notificar_fim(&ouvintes_ativos());
}

#[cfg(feature = "devtools")]
pub(super) unsafe fn entregar_lote<'a>(
    reg: &rtti::Registry,
    lote: impl Iterator<Item = (super::ItemDoMenu<'a>, &'a str)> + Clone,
) {
    if lote.clone().next().is_none() {
        return;
    }
    let ativos = ouvintes_ativos();
    for (item, entrada) in lote.clone() {
        aplicar_a_ouvintes(&ativos, reg, std::ptr::null_mut(), item, entrada);
    }
    for ((classe, campo, configuracao), _) in lote {
        notificar_variavel(&ativos, "OnModVariableChangeAccepted", &configuracao.modulo, classe, campo);
    }
    notificar_fim(&ativos);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancelar_um_tipo_preserva_o_outro() {
        let mut i = Inscricoes::default();
        i.atualizar(false, true);
        i.atualizar(true, true);
        i.atualizar(false, false);
        assert!(!i.classe && i.alteracoes && i.ativa());
        i.atualizar(true, false);
        assert!(!i.ativa());
    }
}
