//! Stats novos de mod: um record `Stat` com `enumName` que o enum `gamedataStatType` não tem vira um stat de verdade — o bônus
//! próprio de um cyberware ou perk de mod.

use core::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::OnceLock;

const INICIALIZAR_REGISTROS_VM: u64 = 0x1_023b_2f68;
const INICIALIZAR_REGISTROS_PROLOGO: u64 = 0xa906_6ffc_d103_03ff;
const REINICIALIZAR_PARAMS_VM: u64 = 0x1_023b_2960;
const REINICIALIZAR_PARAMS_PROLOGO: u64 = 0xa901_7bfd_a9be_4ff4;
const CHECAR_FLAG_VM: u64 = 0x1_023b_3438;
const CHECAR_FLAG_PROLOGO: u64 = 0xa901_4ff4_a9bd_57f6;
const FLAGS_VM: u64 = 0x1_023b_34b4;
const FLAGS_PROLOGO: u64 = 0x5400_0288_711a_bc3f;
const FAIXA_VM: u64 = 0x1_023b_3cb0;
const FAIXA_PROLOGO: u64 = 0x6f00_e400_6f00_e401;

const INICIAR_251: (usize, u64) = (0x02d3_7b00, 0xa904_5ff8_d102_03ff);
const REINICIAR_251: (usize, u64) = (0x02d3_5e14, 0xa901_7bfd_a9be_4ff4);
const REFAZER_PARAMS_251: (usize, u64) = (0x02d3_6028, 0x6d01_23e9_d102_03ff);
const ATUALIZAR_CACHE_251: (usize, u64) = (0x02d3_63b4, 0xa902_4ff4_d101_03ff);

struct Rotinas251 {
    refazer_params: unsafe extern "C" fn(*mut u8),
    atualizar_cache: unsafe extern "C" fn(*mut u8),
}

static ROTINAS_251: OnceLock<Rotinas251> = OnceLock::new();
static ORIG_INICIAR_251: AtomicU64 = AtomicU64::new(0);
static ORIG_REINICIAR_251: AtomicU64 = AtomicU64::new(0);


/// `statRecords`: `DynArray<TweakDBID>` (tamanho em `+0xE4`).
const REGISTROS: usize = 0xD8;
/// `params`: 12 B por stat `{min f32, max f32, flags u32}` (tamanho em `+0xF4`).
const PARAMS: usize = 0xE8;
/// Trava de `params` (byte).
const TRAVA: usize = 0xFC;
/// Valor do enum no `Stat_Record`, lido pelo `GetStatType(TweakDBID)`.
const VALOR_NO_RECORD: usize = 0xD8;
/// Stats do jogo: 0..0x6B0; 0x6B0 = `Count`, 0x6B1 = `Invalid`.
const VANILLA: u32 = 0x6B0;
const PRIMEIRO_NOVO: u32 = 0x6B2;

/// O `StatsDataSystem` que passou pela carga dos records de stat (`INICIALIZAR_REGISTROS_VM`; 0 antes disso). O teste ao vivo lê daqui.
static SISTEMA: AtomicU64 = AtomicU64::new(0);
/// A faixa do stat original (`FAIXA_VM`, a do teto fixo), chamável depois do gancho. O teste ao vivo lê daqui.
static ORIG_FAIXA: AtomicU64 = AtomicU64::new(0);

/// O retorno da faixa do stat (`s0`, `s1`).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
struct Faixa {
    min: f32,
    max: f32,
}

static ORIG_CARGA: AtomicU64 = AtomicU64::new(0);
static ORIG_FLAG: AtomicU64 = AtomicU64::new(0);
static ORIG_FLAGS: AtomicU64 = AtomicU64::new(0);
static INSTALADO: AtomicBool = AtomicBool::new(false);
/// Uma passada de registro por vez: a carga dos records de stat e o fim de um lote de tweaks podem coincidir.
static REGISTRANDO: std::sync::Mutex<()> = std::sync::Mutex::new(());
/// `statRecords` maior que isto não é o array medido.
const REGISTROS_MAX: u32 = 0x10_0000;

/// Depois de um lote de tweaks: os stats de mod novos entram no sistema de stats.
pub(crate) fn registrar_tardio() {
    let sys = SISTEMA.load(Ordering::Acquire) as *mut u8;
    if sys.is_null() {
        return;
    }
    if crate::game_build() == crate::GameBuild::Steam251 {
        unsafe { recarregar_251(sys) };
        return;
    }
    unsafe {
        let n = registrar(sys);
        if n == 0 {
            return;
        }
        let Some(recalcular) = prologo_confere(REINICIALIZAR_PARAMS_VM, REINICIALIZAR_PARAMS_PROLOGO) else {
            return crate::log_dev!("[stats] recálculo dos params sem o prólogo medido: os stats novos ficam sem faixa até a próxima carga");
        };
        // O caminho do próprio motor: trava `params`, zera, recalcula pelo tamanho de `statRecords` e solta.
        let f: extern "C" fn(*mut u8) = std::mem::transmute(recalcular);
        f(sys);
        let total = (sys.add(PARAMS + 0x0C) as *const u32).read_unaligned();
        crate::log_dev!("[stats] {n} stat(s) de mod registrados depois dos tweaks; params recalculados pelo motor ({total})");
    }
}

/// Os ganchos do sistema de stats, no carregamento (antes do motor iniciar os sistemas).
pub(crate) unsafe fn instalar() {
    if INSTALADO.swap(true, Ordering::AcqRel) {
        return;
    }
    if crate::game_build() == crate::GameBuild::Steam251 {
        instalar_251();
        return;
    }
    let medidos = [
        (CHECAR_FLAG_VM, CHECAR_FLAG_PROLOGO),
        (FLAGS_VM, FLAGS_PROLOGO),
        (FAIXA_VM, FAIXA_PROLOGO),
        (INICIALIZAR_REGISTROS_VM, INICIALIZAR_REGISTROS_PROLOGO),
    ];
    let alvos = medidos.map(|(vm, prologo)| prologo_confere(vm, prologo));
    if alvos.iter().any(Option::is_none) {
        let conferem = alvos.map(|a| a.is_some());
        return crate::log_dev!("[stats] prólogos (flag, flags, faixa, carga) conferem {conferem:?}: sem ganchos, sem stats de mod");
    }
    let novos: [*mut c_void; 4] = [checar_flag as *mut c_void, flags as *mut c_void, faixa as *mut c_void, carga as *mut c_void];
    let originais = [&ORIG_FLAG, &ORIG_FLAGS, &ORIG_FAIXA, &ORIG_CARGA];
    let mut postos = [false; 4];
    // As consultas antes da carga: stat registrado nunca passa pelo teto fixo do original.
    for i in 0..4 {
        if i == 3 && !postos[..3].iter().all(|p| *p) {
            break;
        }
        if let Some(alvo) = alvos[i] {
            postos[i] = crate::ganchos::instalar_com_threads_paradas(alvo, novos[i], Some(originais[i])).is_some();
        }
    }
    crate::log_dev!("[stats] ganchos (flag, flags, faixa, carga): {postos:?}");
}

unsafe fn instalar_251() {
    let aponta = |(offset, prologo)| {
        let alvo = crate::game_base() + offset;
        (crate::memoria::read_u64(alvo) == Some(prologo)).then_some(alvo as *mut c_void)
    };
    let (Some(inicio), Some(reset), Some(params), Some(cache)) = (
        aponta(INICIAR_251), aponta(REINICIAR_251), aponta(REFAZER_PARAMS_251), aponta(ATUALIZAR_CACHE_251),
    ) else {
        crate::log("[stats] instruções da Steam 2.51 divergentes. Ganchos de stats indisponíveis.");
        return;
    };
    if crate::ganchos::instalar_com_threads_paradas(inicio, apos_inicio_251 as *mut c_void, Some(&ORIG_INICIAR_251)).is_none() {
        crate::log("[stats] não foi possível observar a inicialização de stats na Steam 2.51.");
        return;
    }
    if crate::ganchos::instalar_com_threads_paradas(reset, apos_reset_251 as *mut c_void, Some(&ORIG_REINICIAR_251)).is_none() {
        let _ = crate::ganchos::remover_com_threads_paradas(inicio);
        crate::log("[stats] não foi possível observar a reinicialização de stats na Steam 2.51.");
        return;
    }
    let _ = ROTINAS_251.set(Rotinas251 {
        refazer_params: std::mem::transmute(params),
        atualizar_cache: std::mem::transmute(cache),
    });
}

unsafe extern "C" fn apos_inicio_251(contexto: *const u8, evento: *mut c_void) -> u64 {
    // A closure pode ser liberada pelo corpo original. O sistema é capturado antes da chamada.
    let sys = crate::memoria::read_u64(contexto as usize).unwrap_or(0) as *mut u8;
    let original: unsafe extern "C" fn(*const u8, *mut c_void) -> u64 =
        std::mem::transmute(crate::ganchos::original_publicado(&ORIG_INICIAR_251));
    let resultado = original(contexto, evento);
    publicar_251(sys);
    resultado
}

unsafe extern "C" fn apos_reset_251(sys: *mut u8) -> u64 {
    let original: unsafe extern "C" fn(*mut u8) -> u64 =
        std::mem::transmute(crate::ganchos::original_publicado(&ORIG_REINICIAR_251));
    let resultado = original(sys);
    publicar_251(sys);
    resultado
}

unsafe fn publicar_251(sys: *mut u8) {
    if sys.is_null() {
        return;
    }
    SISTEMA.store(sys as u64, Ordering::Release);
    recarregar_251(sys);
}

unsafe fn recarregar_251(sys: *mut u8) {
    use crate::jogo::travas::{soltar_escrita, travar_escrita};
    let Some(rotinas) = ROTINAS_251.get() else { return };
    let criados = super::registro::criados();
    if criados.is_empty() {
        return;
    }
    let _vez = REGISTRANDO.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let trava = sys.add(TRAVA);
    if !travar_escrita(trava) {
        return;
    }
    let (_, ativos) = registrar_no_sistema(sys, criados, true, |v, chave| colocar_sem_trava(sys, v, chave));
    if ativos != 0 {
        // O subprograma de parâmetros acrescenta entradas. O reset público também zera
        // statRecords, então só este tamanho deve voltar a zero antes de recalcular.
        refazer_parametros_251(sys, rotinas.refazer_params);
    }
    soltar_escrita(trava);
    if ativos != 0 {
        (rotinas.atualizar_cache)(sys);
    }
}

unsafe fn refazer_parametros_251(sys: *mut u8, refazer: unsafe extern "C" fn(*mut u8)) {
    sys.add(PARAMS + 0x0c).cast::<u32>().write_unaligned(0);
    refazer(sys);
}

/// Confere o prólogo da rotina de stats na Steam/GOG 2.5.0.
unsafe fn prologo_confere(vm: u64, prologo: u64) -> Option<*mut c_void> {
    let alvo = crate::rebase(vm);
    (!alvo.is_null() && crate::memoria::is_readable(alvo, 8) && (alvo as *const u64).read_unaligned() == prologo).then_some(alvo)
}

/// `params[stat]` lido sob a trava de leitura de `params`, como o motor lê; `None` além do tamanho de `params`.
unsafe fn param(sys: *mut u8, stat: u32) -> Option<(Faixa, u32)> {
    let trava = sys.add(TRAVA);
    if !crate::jogo::travas::travar_leitura(trava) {
        return None;
    }
    let lista = (sys.add(PARAMS) as *const u64).read_unaligned() as *const u8;
    let n = (sys.add(PARAMS + 0x0C) as *const u32).read_unaligned();
    let lido = (stat < n && !lista.is_null()).then(|| {
        let e = lista.add(stat as usize * 12);
        let faixa = Faixa { min: (e as *const f32).read_unaligned(), max: (e.add(4) as *const f32).read_unaligned() };
        (faixa, (e.add(8) as *const u32).read_unaligned())
    });
    crate::jogo::travas::soltar_leitura(trava);
    lido
}

// As três consultas do motor têm o teto fixo `stat <= 0x6af`; o stat de mod (`>= 0x6B2`) é lido de `params` pelo tamanho real.
unsafe extern "C" fn checar_flag(sys: *mut u8, stat: u32, mascara: u32) -> bool {
    if stat < PRIMEIRO_NOVO {
        let f: extern "C" fn(*mut u8, u32, u32) -> bool = std::mem::transmute(crate::ganchos::original_publicado(&ORIG_FLAG));
        return f(sys, stat, mascara);
    }
    param(sys, stat).is_some_and(|(_, flags)| flags & mascara != 0)
}

unsafe extern "C" fn flags(sys: *mut u8, stat: u32) -> u32 {
    if stat < PRIMEIRO_NOVO {
        let f: extern "C" fn(*mut u8, u32) -> u32 = std::mem::transmute(crate::ganchos::original_publicado(&ORIG_FLAGS));
        return f(sys, stat);
    }
    param(sys, stat).map_or(0, |(_, flags)| flags)
}

unsafe extern "C" fn faixa(sys: *mut u8, stat: u32) -> Faixa {
    if stat < PRIMEIRO_NOVO {
        let f: extern "C" fn(*mut u8, u32) -> Faixa = std::mem::transmute(crate::ganchos::original_publicado(&ORIG_FAIXA));
        return f(sys, stat);
    }
    param(sys, stat).map_or(Faixa { min: 0.0, max: 0.0 }, |(faixa, _)| faixa)
}

unsafe extern "C" fn carga(a0: u64, a1: u64, a2: u64, a3: u64, a4: u64, a5: u64, a6: u64, a7: u64) -> u64 {
    let f: extern "C" fn(u64, u64, u64, u64, u64, u64, u64, u64) -> u64 = std::mem::transmute(crate::ganchos::original_publicado(&ORIG_CARGA));
    let r = f(a0, a1, a2, a3, a4, a5, a6, a7);
    SISTEMA.store(a0, Ordering::Release);
    // O motor calcula os params logo depois desta carga, pelo tamanho de `statRecords`: o que entra aqui já sai com faixa.
    registrar(a0 as *mut u8);
    r
}

/// Cópia de `statRecords` (`DynArray<TweakDBID>` em `arr`), só com o tamanho na faixa medida.
unsafe fn ids_registrados(arr: *const u8, minimo: u32) -> Option<Vec<u64>> {
    let ids = (arr as *const u64).read_unaligned() as *const u64;
    let n = (arr.add(0x0C) as *const u32).read_unaligned();
    if ids.is_null() || !(minimo..REGISTROS_MAX).contains(&n) || !crate::memoria::is_readable(ids as *const c_void, n as usize * 8) {
        return None;
    }
    Some((0..n as usize).map(|i| ids.add(i).read_unaligned()).collect())
}

/// Põe `chave` em `statRecords[v]`, com zeros no que faltar até lá (os `Count`/`Invalid` incluídos). `false` se `v` já é de outro id.
unsafe fn colocar(sys: *mut u8, v: u32, chave: u64) -> bool {
    let trava = sys.add(TRAVA);
    if !crate::jogo::travas::travar_escrita(trava) {
        return false;
    }
    let posto = colocar_sem_trava(sys, v, chave);
    crate::jogo::travas::soltar_escrita(trava);
    posto
}

unsafe fn colocar_sem_trava(sys: *mut u8, v: u32, chave: u64) -> bool {
    let arr = sys.add(REGISTROS);
    let mut n = (arr.add(0x0C) as *const u32).read_unaligned();
    while n <= v {
        if crate::register::dynarray_push_ptr(arr as *mut c_void, 0).is_none() {
            break;
        }
        n = (arr.add(0x0C) as *const u32).read_unaligned();
    }
    n > v && {
        let vaga = ((arr as *const u64).read_unaligned() as *mut u64).add(v as usize);
        let atual = bwms_primitives::tweak_db_id_chave(vaga.read_unaligned());
        (atual == 0 || atual == chave) && {
            vaga.write_unaligned(chave);
            true
        }
    }
}

/// Os records `Stat` criados por mod nesta sessão viram stats do `gamedataStatType`. Devolve quantos entraram agora.
unsafe fn registrar(sys: *mut u8) -> usize {
    let _vez = REGISTRANDO.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let criados = super::registro::criados();
    registrar_no_sistema(sys, criados, false, |v, chave| colocar(sys, v, chave)).0
}

unsafe fn limites_251(en: *const u8) -> Option<(u32, u32)> {
    let valor = |nome| {
        crate::rtti::enum_valor(en, crate::cname::cname(nome)).and_then(|v| u32::try_from(v).ok())
    };
    limites_dos_stats(valor("Count")?, valor("Invalid")?)
}

fn limites_dos_stats(count: u32, invalid: u32) -> Option<(u32, u32)> {
    let primeiro = invalid.checked_add(1)?;
    (count > 0 && count < invalid && primeiro < REGISTROS_MAX).then_some((count, primeiro))
}

unsafe fn registrar_no_sistema(
    sys: *mut u8,
    criados: Vec<u64>,
    steam_251: bool,
    mut colocar_id: impl FnMut(u32, u64) -> bool,
) -> (usize, usize) {
    if criados.is_empty() || sys.is_null() {
        return (0, 0);
    }
    let (Some(t), Some(reg)) = (super::singleton(), crate::rtti::Registry::obtain()) else { return (0, 0) };
    let en = reg.enum_by_name("gamedataStatType");
    if en.is_null() {
        return (0, 0);
    }
    let (minimo, primeiro) = if steam_251 {
        let Some(limites) = limites_251(en.cast()) else {
            crate::log_dev!("[stats] limites de gamedataStatType indisponíveis na Steam 2.51");
            return (0, 0);
        };
        limites
    } else {
        (VANILLA, PRIMEIRO_NOVO)
    };
    let Some(ids) = ids_registrados(sys.add(REGISTROS), minimo) else {
        return (0, 0);
    };
    let chave = bwms_primitives::tweak_db_id_chave;
    let Some(tipo_stat) = super::tipo_do_record(super::get_record_instance(t, chave(ids[0]))) else {
        return (0, 0);
    };
    let mut ativos = 0;
    for (v, id) in ids.iter().enumerate().skip(primeiro as usize).filter(|(_, id)| **id != 0) {
        let rec = super::get_record_instance(t, chave(*id));
        if !rec.is_null() {
            (rec.add(VALOR_NO_RECORD) as *mut u32).write_unaligned(v as u32);
            ativos += 1;
        }
    }
    let presentes: std::collections::HashSet<u64> = ids.iter().map(|id| chave(*id)).filter(|c| *c != 0).collect();
    let mut candidatos = Vec::new();
    for id in criados.into_iter().map(chave).filter(|c| !presentes.contains(c)) {
        let rec = super::get_record_instance(t, id);
        if rec.is_null() || super::tipo_do_record(rec) != Some(tipo_stat) {
            continue;
        }
        let Some(nome) = super::get_flat_texto(t, bwms_primitives::tweak_db_id_derive(id, ".enumName")).filter(|n| !n.is_empty()) else { continue };
        let valor = crate::rtti::enum_valor(en.cast(), crate::cname::cname(&nome));
        candidatos.push((id, nome, rec, valor));
    }
    // O motor recompõe o vetor em um reset. Repor os IDs conhecidos antes de atribuir IDs novos.
    if steam_251 {
        candidatos.sort_by_key(|(id, _, _, valor)| (valor.is_none(), *valor, *id));
    }
    let mut entraram = 0;
    for (id, nome, rec, no_enum) in candidatos {
        // Um nome pode ter sido registrado por outro record neste mesmo lote.
        let no_enum = no_enum.or_else(|| crate::rtti::enum_valor(en.cast(), crate::cname::cname(&nome)));
        let v = match no_enum {
            Some(v) if (primeiro as u64..REGISTROS_MAX as u64).contains(&v) => v as u32,
            Some(v) => {
                crate::log_dev!("[stats] '{nome}' (record {id:#x}) já é o stat {v:#x} do jogo: ignorado");
                continue;
            }
            None => (sys.add(REGISTROS + 0x0C) as *const u32).read_unaligned().max(primeiro),
        };
        if v >= REGISTROS_MAX || !colocar_id(v, id) {
            crate::log_dev!("[stats] '{nome}' (record {id:#x}): vaga {v:#x} indisponível");
            continue;
        }
        if no_enum.is_none() && !crate::tipos_do_motor::enum_add_constant(en, &nome, v as i64) {
            crate::log_dev!("[stats] '{nome}' = {v:#x}: a constante não entrou no gamedataStatType");
        }
        (rec.add(VALOR_NO_RECORD) as *mut u32).write_unaligned(v);
        crate::log_dev!("[stats] stat novo '{nome}' = {v:#x} (record {id:#x})");
        entraram += 1;
    }
    (entraram, ativos + entraram)
}

// ===== Teste (`~/.bwms-hook-stats-teste`) ================================================================================================
// Como um mod: um YAML com `$type: gamedataStat_Record`, `enumName` novo e faixa 0..1000, aplicado pelo mesmo caminho dos tweaks de mod. O lado
// do motor confere a constante no enum, o id em `statRecords` na posição do valor, o valor no record, a faixa pelo getter com gancho (e, de
// controle, (0, 0) pelo original com o teto) e um stat do jogo igual pelos dois. O lado do script (`bwms-stats-teste.reds`) põe +1234 no V pelo
// `StatsSystem` e tem de ler 1000 (a faixa do record), e o valor de antes depois de tirar o modificador.

#[cfg(feature = "devtools")]
const TESTE_YAML: &str = "BaseStats.BwmsTesteStat:\n  $type: gamedataStat_Record\n  enumName: BwmsTesteStat\n  min: 0\n  max: 1000\n";

#[cfg(feature = "devtools")]
pub(crate) fn teste_tick() {
    static FASE: AtomicU64 = AtomicU64::new(0);
    static VOLTAS: AtomicU64 = AtomicU64::new(0);
    static DESDE: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    static PASSOS: crate::selftest::PassosDeScript = crate::selftest::PassosDeScript::novo();
    if !crate::marcador_individual("stats-teste") {
        return;
    }
    PASSOS.tick("stats-teste", "BwmsStatsTestePasso", "stats", 45);
    let fase = FASE.load(Ordering::Relaxed);
    if fase >= 2 || !crate::tempo::a_cada(VOLTAS.fetch_add(1, Ordering::Relaxed), 60) || !crate::inicio::boot::gameplay_real() {
        return;
    }
    let desde = DESDE.get_or_init(std::time::Instant::now).elapsed().as_secs();
    if fase == 0 && desde >= 20 {
        FASE.store(1, Ordering::Relaxed);
        let caminho = "/tmp/bwms-stats-teste.yaml";
        if let Err(e) = std::fs::write(caminho, TESTE_YAML) {
            FASE.store(2, Ordering::Relaxed);
            return crate::log_veredito(&format!("[stats] VEREDITO-STATS-MOTOR não gravou o YAML do teste: {e}; stats-motor-ok=false"));
        }
        super::aplicar_arquivo(caminho);
    } else if fase == 1 && desde >= 30 {
        FASE.store(2, Ordering::Relaxed);
        unsafe { conferir() };
    }
}

#[cfg(feature = "devtools")]
unsafe fn conferir() {
    let sys = SISTEMA.load(Ordering::Acquire) as *mut u8;
    let (Some(t), Some(reg)) = (super::singleton(), crate::rtti::Registry::obtain()) else {
        return crate::log_veredito("[stats] VEREDITO-STATS-MOTOR sem TweakDB ou RTTI; stats-motor-ok=false");
    };
    if sys.is_null() {
        return crate::log_veredito("[stats] VEREDITO-STATS-MOTOR o InitializeRecords do motor não passou pelo gancho; stats-motor-ok=false");
    }
    let en = reg.enum_by_name("gamedataStatType") as *const u8;
    let valor = crate::rtti::enum_valor(en, crate::cname::cname("BwmsTesteStat")).map(|v| v as u32);
    let id = bwms_primitives::tweak_db_id("BaseStats.BwmsTesteStat");
    let arr = sys.add(REGISTROS);
    let (ids, n) = ((arr as *const u64).read_unaligned() as *const u64, (arr.add(0x0C) as *const u32).read_unaligned());
    let no_array = valor.is_some_and(|v| v < n && bwms_primitives::tweak_db_id_chave(ids.add(v as usize).read_unaligned()) == id);
    let rec = super::get_record_instance(t, id);
    let no_record = if rec.is_null() { None } else { Some((rec.add(VALOR_NO_RECORD) as *const u32).read_unaligned()) };
    let faixa = crate::rebase(FAIXA_VM);
    let flags = crate::rebase(FLAGS_VM);
    if faixa.is_null() || flags.is_null() {
        return crate::log_veredito("[stats] VEREDITO-STATS-MOTOR consulta indisponível; stats-motor-ok=false");
    }
    let pelo_motor: extern "C" fn(*mut u8, u32) -> Faixa = std::mem::transmute(faixa);
    let flags_pelo_motor: extern "C" fn(*mut u8, u32) -> u32 = std::mem::transmute(flags);
    let v = valor.unwrap_or(0);
    let faixa_nova = pelo_motor(sys, v);
    let vanilla_gancho = pelo_motor(sys, 0);
    let (primeiro, faixa_teto, controle) = if crate::game_build() == crate::GameBuild::Steam251 {
        let valida = param(sys, v).is_some_and(|(faixa, flags)| faixa == faixa_nova && flags == flags_pelo_motor(sys, v));
        (limites_251(en).map_or(u32::MAX, |(_, primeiro)| primeiro), None, valida)
    } else {
        let original = ORIG_FAIXA.load(Ordering::Acquire);
        if original == 0 {
            return crate::log_veredito("[stats] VEREDITO-STATS-MOTOR consulta original indisponível; stats-motor-ok=false");
        }
        let original: extern "C" fn(*mut u8, u32) -> Faixa = std::mem::transmute(original);
        let teto = original(sys, v);
        let valido = teto == Faixa { min: 0.0, max: 0.0 } && vanilla_gancho == original(sys, 0);
        (PRIMEIRO_NOVO, Some(teto), valido)
    };
    let ok = v >= primeiro
        && no_array
        && no_record == Some(v)
        && faixa_nova == Faixa { min: 0.0, max: 1000.0 }
        && controle;
    crate::log_veredito(&format!(
        "[stats] VEREDITO-STATS-MOTOR stat do YAML: valor no enum {valor:?}, statRecords {n} com o record na posição {no_array}, valor no record {no_record:?}, \
         faixa pelo getter {faixa_nova:?} (teto legado {faixa_teto:?}), flags {:#x}, controle {controle} (stat vanilla {vanilla_gancho:?}); stats-motor-ok={ok}",
        flags_pelo_motor(sys, v)
    ));
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn limites_251_preservam_os_ids_reservados_do_motor() {
        assert_eq!(limites_dos_stats(0x6b0, 0x6b1), Some((0x6b0, 0x6b2)));
        assert_eq!(limites_dos_stats(0x6c0, 0x6c1), Some((0x6c0, 0x6c2)));
        assert_eq!(limites_dos_stats(0, 1), None);
        assert_eq!(limites_dos_stats(1, 1), None);
        assert_eq!(limites_dos_stats(1, u32::MAX), None);
        assert_eq!(limites_dos_stats(1, REGISTROS_MAX - 1), None);
    }

    #[test]
    fn recarga_251_zera_so_params_e_mantem_registros_e_capacidade() {
        unsafe extern "C" fn params_do_motor(sys: *mut u8) {
            let registros = sys.add(REGISTROS + 0x0c).cast::<u32>().read_unaligned();
            let tamanho = sys.add(PARAMS + 0x0c).cast::<u32>().read_unaligned();
            // O motor acrescenta uma entrada por registro ao tamanho atual.
            sys.add(PARAMS + 0x0c).cast::<u32>().write_unaligned(tamanho + registros);
        }
        let mut sys = [0u8; 0x100];
        sys[REGISTROS..REGISTROS + 8].copy_from_slice(&0x1122_u64.to_le_bytes());
        sys[REGISTROS + 0x0c..REGISTROS + 0x10].copy_from_slice(&1730_u32.to_le_bytes());
        sys[PARAMS..PARAMS + 8].copy_from_slice(&0x3344_u64.to_le_bytes());
        sys[PARAMS + 8..PARAMS + 0x0c].copy_from_slice(&1800_u32.to_le_bytes());
        sys[PARAMS + 0x0c..PARAMS + 0x10].copy_from_slice(&1720_u32.to_le_bytes());
        sys[TRAVA] = crate::jogo::travas::TRAVA_ESCRITA;
        let antes = sys;
        unsafe { refazer_parametros_251(sys.as_mut_ptr(), params_do_motor) };
        assert_eq!(&sys[..PARAMS + 0x0c], &antes[..PARAMS + 0x0c]);
        assert_eq!(&sys[PARAMS + 0x0c..PARAMS + 0x10], &1730_u32.to_le_bytes());
        assert_eq!(sys[TRAVA], antes[TRAVA]);
    }

    #[test]
    #[ignore = "requer o executável da Steam 2.51"]
    fn prologos_e_ordem_das_travas_251() {
        let exe = std::fs::read(std::env::var("BWMS_TESTE_STEAM_251").unwrap()).unwrap();
        for (offset, prologo) in [INICIAR_251, REINICIAR_251, REFAZER_PARAMS_251, ATUALIZAR_CACHE_251] {
            assert_eq!(exe[offset..offset + 8], prologo.to_le_bytes());
        }
        let ler = |offset: usize| u32::from_le_bytes(exe[offset..offset + 4].try_into().unwrap());
        assert_eq!(ler(REINICIAR_251.0 + 0x1c), 0xb900_e67f); // zera statRecords
        assert_eq!(ler(REINICIAR_251.0 + 0x28), 0xb900_f67f); // zera params
        assert_eq!(ler(REINICIAR_251.0 + 0x38), 0x38e8_1288); // solta a trava antes da cauda
        assert_eq!(ler(REFAZER_PARAMS_251.0 + 0x28), 0xb940_e401); // lê statRecords.size
    }
}
