use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex,
};

pub(crate) const INIT: &str = "init.lua";
pub(crate) type Diagnosticos = BTreeMap<PathBuf, BTreeMap<String, String>>;

static DIAGNOSTICOS: Mutex<Diagnosticos> = Mutex::new(BTreeMap::new());
static MUDOU: AtomicBool = AtomicBool::new(false);

pub(super) fn iniciou(pasta: &Path) {
    let mut diagnosticos = DIAGNOSTICOS.lock().unwrap_or_else(|e| e.into_inner());
    if !diagnosticos.contains_key(pasta) {
        diagnosticos.insert(pasta.to_path_buf(), BTreeMap::new());
        MUDOU.store(true, Ordering::Release);
    }
}

pub(super) fn falhou(pasta: &Path, fase: &str, erro: &dyn std::fmt::Display) {
    let mut diagnosticos = DIAGNOSTICOS.lock().unwrap_or_else(|e| e.into_inner());
    if diagnosticos.get(pasta).is_some_and(|fases| fases.contains_key(fase)) {
        return;
    }
    let texto = erro.to_string();
    let linha = texto.lines().map(str::trim).find(|s| !s.is_empty()).unwrap_or_default();
    let detalhe: String = linha.chars().filter(|c| !c.is_control()).take(320).collect();
    diagnosticos.entry(pasta.to_path_buf()).or_default().insert(fase.to_string(), detalhe);
    MUDOU.store(true, Ordering::Release);
    drop(diagnosticos);
    super::erro_de_mod(&format!("{} ({fase})", pasta.display()), &texto);
}

pub(crate) fn copiar() -> Diagnosticos {
    DIAGNOSTICOS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

pub(super) fn publicar_se_mudou() {
    if MUDOU.swap(false, Ordering::AcqRel) {
        crate::mods_do_usuario::pasta_mods::republicar_estados();
    }
}
