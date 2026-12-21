//! Tarefas (jobs) do motor: criar fila, despachar, esperar e finalizar.

#![allow(dead_code)]

// Contagem dos corpos e das threads de job que só o selftest lê.
#[cfg(feature = "devtools")]
use crate::diagnostico::{JOB_CORPOS, JOB_THREADS};
#[cfg(feature = "devtools")]
use crate::aparencia::*;
use std::ffi::c_void;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use crate::rtti::{self, Registry};
use crate::register::*;

// ===== `BwmsJobQueue` (`bwms-job-queue.reds`) =====
//
// O `Handle` de um objeto de script vira job no pool do motor pela fila (`JobQueue`) do 48b: descritor {corpo, alvo, família} no despachante
// `0x104ddf514`, e o corpo recebe o grupo do job. Sem tamanho, um job; com tamanho, um job por lote cobrindo [0, size) e, depois do `SyncWait` da fila,
// o `Finish`. A referência embrulha o mesmo `Red::JobQueue` e chama o método pelo `CallFunction`. As filas ficam aqui por id: `Finalize` captura o job
// da fila e fecha; `SyncWaitUntilFinished` fecha e espera o contador de jobs pendentes dela até o tempo acabar.
pub(crate) struct JobDeScript {
    pub(crate) objeto: [u64; 2],
    pub(crate) funcao: *mut c_void,
    pub(crate) args: [i32; 2],
    pub(crate) quantos: usize,
    pub(crate) com_grupo: bool,
    pub(crate) pendentes: std::sync::Arc<std::sync::atomic::AtomicU32>,
}

pub(crate) struct FilaDeScript {
    pub(crate) fila: crate::jogo::fila::FilaDeJobs,
    pub(crate) pendentes: std::sync::Arc<std::sync::atomic::AtomicU32>,
    dono: Option<DonoDaFila>,
}

struct DonoDaFila([u64; 2]);

impl Drop for DonoDaFila {
    fn drop(&mut self) {
        if self.0[1] != 0 {
            unsafe { crate::jogo::objetos::soltar_fraco(&mut self.0) };
        }
    }
}

pub(crate) static FILAS_DE_SCRIPT: Mutex<Vec<(u64, Box<FilaDeScript>)>> = Mutex::new(Vec::new());

/// Jobs capturados por `Finalize`, com endereço estável pro `Wait` do motor. Não são soltos: o destrutor de `JobHandle` não tem endereço.
pub(crate) static JOBS_CAPTURADOS: Mutex<Vec<(u64, Box<u64>)>> = Mutex::new(Vec::new());

pub(crate) static JOB_PROXIMO_ID: AtomicU64 = AtomicU64::new(1);

pub(crate) unsafe extern "C" fn job_de_script_corpo(alvo: *mut c_void, grupo: *const c_void) {
    crate::jogo::fila::gravar_param_de_thread_do_job(grupo, false);
    let mut job = Box::from_raw(alvo as *mut JobDeScript);
    let mut args: Vec<rtti::Arg> = job.args[..job.quantos].iter().map(|v| rtti::Arg::I32(*v as u32)).collect();
    if job.com_grupo {
        args.push(rtti::Arg::I64(grupo as u64));
    }
    let rf = rtti::ResolvedFn { func: job.funcao, ret_type: std::ptr::null_mut(), is_static: false };
    rtti::call_func(&rf, job.objeto[0] as *mut c_void, &args);
    #[cfg(feature = "devtools")]
    {
        JOB_CORPOS.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut t) = JOB_THREADS.lock() {
            let id = std::thread::current().id();
            if t.len() < 64 && !t.contains(&id) {
                t.push(id);
            }
        }
    }
    crate::jogo::objetos::soltar_handle(&mut job.objeto);
    job.pendentes.fetch_sub(1, Ordering::SeqCst);
    crate::jogo::fila::gravar_param_de_thread_do_job(grupo, true);
}

/// Método `nome` do objeto com `int32` parâmetros `Int32` e, opcional no fim, o `Uint64` do grupo: `(função, com grupo)`; `None` sem o método ou com
/// outra assinatura.
pub(crate) unsafe fn job_metodo(obj: *mut c_void, nome: &str, int32: usize) -> Option<(*mut c_void, bool)> {
    let rf = rtti::resolve_in_class(rtti::class_of(obj), nome)?;
    let n = rtti::param_count(&rf) as usize;
    if n != int32 && n != int32 + 1 {
        return None;
    }
    let (t_int32, t_uint64) = (crate::cname::cname("Int32"), crate::cname::cname("Uint64"));
    if (0..int32).any(|i| rtti::fn_param_type(rf.func, i) != t_int32) || (n == int32 + 1 && rtti::fn_param_type(rf.func, int32) != t_uint64) {
        return None;
    }
    Some((rf.func, n == int32 + 1))
}

pub(crate) unsafe fn fila_de_script<R>(id: u64, f: impl FnOnce(&mut FilaDeScript) -> R) -> Option<R> {
    let mut filas = FILAS_DE_SCRIPT.lock().ok()?;
    let (_, fila) = filas.iter_mut().find(|(i, _)| *i == id)?;
    Some(f(fila))
}

pub(crate) fn fila_de_script_tirar(id: u64) -> Option<Box<FilaDeScript>> {
    let mut filas = FILAS_DE_SCRIPT.lock().ok()?;
    let k = filas.iter().position(|(i, _)| *i == id)?;
    Some(filas.swap_remove(k).1)
}

/// Um job de `funcao` no objeto, com um Handle forte dele até o corpo rodar.
unsafe fn job_despachar(
    fila: &mut crate::jogo::fila::FilaDeJobs,
    pendentes: &std::sync::Arc<std::sync::atomic::AtomicU32>,
    obj: *mut c_void,
    funcao: *mut c_void,
    args: [i32; 2],
    quantos: usize,
    com_grupo: bool,
) -> bool {
    let mut objeto = [0u64; 2];
    rtti::make_handle(objeto.as_mut_ptr() as *mut c_void, obj);
    if objeto[0] == 0 || objeto[1] == 0 {
        crate::jogo::objetos::soltar_handle(&mut objeto);
        return false;
    }
    pendentes.fetch_add(1, Ordering::SeqCst);
    let job = Box::new(JobDeScript { objeto, funcao, args, quantos, com_grupo, pendentes: pendentes.clone() });
    crate::jogo::fila::fila_despachar_solto(fila, job_de_script_corpo, Box::into_raw(job) as *mut c_void);
    true
}

/// `BwmsJobQueueCreate(group) -> Uint64`: fila nova (grupo 0) ou no grupo do job atual; devolve o id.
pub(crate) unsafe extern "C" fn tramp_job_queue_create(_c: *mut c_void, frame: *mut c_void, out: *mut c_void, _rt: i64) {
    let a = rtti::read_params_consuming(current_native_func(), frame);
    let grupo = a.first().map_or(0, |(v, _)| *v);
    write_uint_ret(out, criar_fila_de_script(grupo, None), 8);
}

pub(crate) unsafe extern "C" fn tramp_job_queue_create_managed(_c: *mut c_void, frame: *mut c_void, out: *mut c_void, _rt: i64) {
    let (a, dono_do_argumento) = rtti::read_params_consuming_retendo_ref(current_native_func(), frame, 0, None);
    let grupo = a.get(1).map_or(0, |(v, _)| *v);
    let mut dono = DonoDaFila([0; 2]);
    let valido = dono_do_argumento.as_ref().is_some_and(|d| rtti::make_weak_handle(dono.0.as_mut_ptr().cast(), d.objeto()));
    let id = if valido { criar_fila_de_script(grupo, Some(dono)) } else { 0 };
    write_uint_ret(out, id, 8);
}

unsafe fn criar_fila_de_script(grupo: u64, dono: Option<DonoDaFila>) -> u64 {
    let Some(fila) = crate::jogo::fila::fila_de_jobs(grupo as *const c_void) else { return 0 };
    let mut fila = Box::new(FilaDeScript {
        fila,
        pendentes: Default::default(),
        dono,
    });
    let id = JOB_PROXIMO_ID.fetch_add(1, Ordering::Relaxed);
    if let Ok(mut filas) = FILAS_DE_SCRIPT.lock() {
        filas.push((id, fila));
        return id;
    }
    crate::jogo::fila::fila_fechar(&mut fila.fila);
    0
}

pub(crate) fn fechar_filas_sem_dono() {
    static VOLTAS: AtomicU64 = AtomicU64::new(0);
    if !crate::tempo::a_cada(VOLTAS.fetch_add(1, Ordering::Relaxed), 120) {
        return;
    }
    let expiradas: Vec<_> = {
        let Ok(mut filas) = FILAS_DE_SCRIPT.lock() else { return };
        filas.extract_if(.., |(_, fila)| {
            fila.dono.as_ref().is_some_and(|dono| unsafe { !crate::jogo::objetos::fraco_vivo(dono.0[1]) })
        }).collect()
    };
    for (_, mut fila) in expiradas {
        // Cada job despachado ainda detém seu próprio objeto quando a fila fecha.
        unsafe { crate::jogo::fila::fila_fechar(&mut fila.fila) };
    }
}

/// `BwmsJobQueueDispatch(queue, job, size, batch) -> Bool`: sem tamanho, `Handle()` ou `Handle(group)`; com tamanho, `Handle(from, to[, group])` por lote
/// (lote 0 = até 16 jobs) e `Finish(size[, group])` ou `Finish()` depois. Falso sem fila, sem objeto ou com assinatura que não bate.
pub(crate) unsafe extern "C" fn tramp_job_queue_dispatch(_c: *mut c_void, frame: *mut c_void, out: *mut c_void, _rt: i64) {
    use crate::jogo::fila::fila_despachar_etapa;

    let (a, referencia) = rtti::read_params_consuming_retendo_ref(current_native_func(), frame, 1, None);
    let g = |k: usize| a.get(k).map_or(0, |(v, _)| *v);
    let (id, tamanho, lote) = (g(0), g(2) as u32 as i32, g(3) as u32 as i32);
    let ok = referencia.as_ref().is_some_and(|referencia| {
        let obj = referencia.objeto();
        fila_de_script(id, |fila| {
            let pendentes = &fila.pendentes;
            let fila = &mut fila.fila;
            if tamanho <= 0 {
                let Some((handle, grupo)) = job_metodo(obj, "Handle", 0) else { return false };
                return fila_despachar_etapa(fila, |fila| job_despachar(fila, pendentes, obj, handle, [0, 0], 0, grupo));
            }
            let Some((handle, grupo)) = job_metodo(obj, "Handle", 2) else { return false };
            let fim = job_metodo(obj, "Finish", 1).map(|(f, g)| (f, 1, g)).or_else(|| job_metodo(obj, "Finish", 0).map(|(f, g)| (f, 0, g)));
            let passo = if lote > 0 { lote } else { (tamanho - 1) / 16 + 1 };
            if !fila_despachar_etapa(fila, |fila| {
                let mut de: i32 = 0;
                while de < tamanho {
                    let ate = de.saturating_add(passo).min(tamanho);
                    if !job_despachar(fila, pendentes, obj, handle, [de, ate], 2, grupo) {
                        return false;
                    }
                    de = ate;
                }
                true
            }) {
                return false;
            }
            if let Some((finish, quantos, grupo_fim)) = fim {
                return fila_despachar_etapa(fila, |fila| job_despachar(fila, pendentes, obj, finish, [tamanho, 0], quantos, grupo_fim));
            }
            true
        })
        .unwrap_or(false)
    });
    write_bool_ret(out, ok);
}

/// `BwmsJobQueueWait(queue, job) -> Bool`: os próximos jobs da fila esperam o job capturado por `Finalize`.
pub(crate) unsafe extern "C" fn tramp_job_queue_wait(_c: *mut c_void, frame: *mut c_void, out: *mut c_void, _rt: i64) {
    let a = rtti::read_params_consuming(current_native_func(), frame);
    let g = |k: usize| a.get(k).map_or(0, |(v, _)| *v);
    let (id, job) = (g(0), g(1));
    let ok = JOBS_CAPTURADOS.lock().is_ok_and(|jobs| {
        jobs.iter()
            .find(|(i, _)| *i == job)
            .is_some_and(|(_, h)| fila_de_script(id, |fila| crate::jogo::fila::fila_esperar(&mut fila.fila, &**h as *const u64)).is_some())
    });
    write_bool_ret(out, ok);
}

/// `BwmsJobQueueFinalize(queue) -> Uint64`: captura o job da fila, fecha a fila e devolve o id do job (0 sem fila).
pub(crate) unsafe extern "C" fn tramp_job_queue_finalize(_c: *mut c_void, frame: *mut c_void, out: *mut c_void, _rt: i64) {
    let a = rtti::read_params_consuming(current_native_func(), frame);
    let id = a.first().map_or(0, |(v, _)| *v);
    let job = match fila_de_script_tirar(id) {
        Some(mut fila) => {
            let h = crate::jogo::fila::fila_capturar_e_fechar(&mut fila.fila);
            let jid = JOB_PROXIMO_ID.fetch_add(1, Ordering::Relaxed);
            if let Ok(mut jobs) = JOBS_CAPTURADOS.lock() {
                jobs.push((jid, Box::new(h)));
            }
            jid
        }
        None => 0,
    };
    write_uint_ret(out, job, 8);
}

/// `BwmsJobQueueSyncWait(queue, timeout) -> Bool`: fecha a fila e espera os jobs dela terminarem (timeout 0 = 60 s); verdadeiro se terminaram.
pub(crate) unsafe extern "C" fn tramp_job_queue_sync_wait(_c: *mut c_void, frame: *mut c_void, out: *mut c_void, _rt: i64) {
    let a = rtti::read_params_consuming(current_native_func(), frame);
    let g = |k: usize| a.get(k).map_or(0, |(v, _)| *v);
    let (id, tempo) = (g(0), g(1) as u32);
    let ok = match fila_de_script_tirar(id) {
        Some(mut fila) => {
            let pendentes = fila.pendentes.clone();
            crate::jogo::fila::fila_fechar(&mut fila.fila);
            let limite = std::time::Duration::from_millis(if tempo == 0 { 60_000 } else { tempo as u64 });
            let inicio = std::time::Instant::now();
            while pendentes.load(Ordering::SeqCst) != 0 && inicio.elapsed() < limite {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            pendentes.load(Ordering::SeqCst) == 0
        }
        None => false,
    };
    write_bool_ret(out, ok);
}


/// `IsDone` do JobHandle de 8 B (0 = sem job).
#[cfg(feature = "devtools")]
pub(crate) unsafe fn jobhandle_concluido(job: u64) -> bool {
    if job == 0 {
        return true;
    }
    let endereco = crate::rebase(crate::jogo::fila::TAREFA_TERMINOU_VM);
    if endereco.is_null() {
        return false;
    }
    let concluido: unsafe extern "C" fn(*const u64) -> bool = std::mem::transmute(endereco);
    concluido(&job)
}

/// Espera o job por até `ms`; devolve se concluiu.
#[cfg(feature = "devtools")]
pub(crate) unsafe fn jobhandle_esperar(job: u64, ms: u64) -> bool {
    let fim = std::time::Instant::now() + std::time::Duration::from_millis(ms);
    while !jobhandle_concluido(job) {
        if std::time::Instant::now() >= fim {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    true
}

/// Destrói o JobHandle (solta a referência ao job) e zera.
#[cfg(feature = "devtools")]
pub(crate) unsafe fn jobhandle_soltar(job: &mut u64) {
    if *job != 0 {
        let endereco = crate::rebase(JOBHANDLE_DESTRUIR_VM);
        if endereco.is_null() {
            return;
        }
        let destruir: unsafe extern "C" fn(*mut u64) = std::mem::transmute(endereco);
        destruir(job);
        *job = 0;
    }
}

// ===== `JobQueue` — fachada estática, atalho SÍNCRONO =====
//
// `JobQueue.DispatchJob(job)` resolve `Handle` no objeto e chama sem argumento, na hora, dentro da própria chamada (`rtti::call_func`); `true` se achou
// e chamou. A fila real do motor é o `BwmsJobQueue` acima: pool de threads, lotes `Handle(de, até)` + `Finish`, `Wait`, `Finalize` com o JobHandle e
// `SyncWait`. `SyncWaitUntilFinished` aqui é no-op porque o trabalho já terminou quando `DispatchJob` devolve. Classe facade 100% estática
// (`register_type_min` + `register_facade_methods`): sem instância, sem forja com parent.
pub(crate) unsafe extern "C" fn tramp_jobqueue_dispatchjob(_c: *mut c_void, frame: *mut c_void, out: *mut c_void, _rt: i64) {
    let (_, referencia) = rtti::read_params_consuming_retendo_ref(current_native_func(), frame, 0, None);
    let job = referencia.as_ref().map_or(std::ptr::null_mut(), rtti::ReferenciaDoArgumento::objeto);
    let mut ok = false;
    if !job.is_null() && rtti::sane(job) {
        if let Some(rf) = rtti::resolve_in_class(rtti::class_of(job), "Handle") {
            if rtti::call_func(&rf, job, &[]).is_some() {
                ok = true;
            }
        }
    }
    crate::log_dev!(
        "[jobqueue] DispatchJob(job={job:p}) -> ok={ok} — SÍNCRONO (chama Handle() na hora, sem thread pool real; ver nota de divergência)"
    );
    write_bool_ret(out, ok);
}

/// `SyncWaitUntilFinished(opt timeout)` — NO-OP documentado: `DispatchJob` já roda `Handle()`
/// sincronamente antes de devolver, então quando um mod chega a chamar `SyncWaitUntilFinished` o
/// trabalho já terminou (ou nunca foi despachado — nesse caso não há nada a esperar mesmo).
pub(crate) unsafe extern "C" fn tramp_jobqueue_syncwait(_c: *mut c_void, _f: *mut c_void, _out: *mut c_void, _rt: i64) {
    crate::log_dev!("[jobqueue] SyncWaitUntilFinished() -> (no-op, DispatchJob já é síncrono)");
}

pub unsafe fn register_jobqueue_facade(reg: &Registry) -> String {
    let _forged = register_type_min(reg, "JobQueue");
    register_facade_methods(
        reg,
        "JobQueue",
        &[
            ("DispatchJob", tramp_jobqueue_dispatchjob),
            ("SyncWaitUntilFinished", tramp_jobqueue_syncwait),
        ],
    )
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::rtti::ReferenciaDoArgumento;
    use std::sync::atomic::AtomicU32;

    #[test]
    fn argumento_temporario_vive_ate_o_job_receber_sua_propria_referencia() {
        let objeto = Box::new(0u64);
        let bloco = [AtomicU32::new(1), AtomicU32::new(1)];
        let handle = [(&*objeto as *const u64) as u64, bloco.as_ptr() as u64];

        let referencia = unsafe { ReferenciaDoArgumento::reter(handle) }.expect("referência viva antes do destrutor do frame");
        assert_eq!(bloco[0].fetch_sub(1, Ordering::SeqCst), 2, "a VM pode soltar a única ref do chamador");
        assert_eq!(bloco[0].load(Ordering::SeqCst), 1);
        assert_eq!(referencia.objeto() as u64, handle[0]);

        assert!(unsafe { crate::jogo::objetos::travar_fraco(handle[1]) }, "o despachante retém o job");
        drop(referencia);
        assert_eq!(bloco[0].fetch_sub(1, Ordering::SeqCst), 1, "só o handle do despachante continua vivo");
        assert!(unsafe { ReferenciaDoArgumento::reter(handle) }.is_none(), "não ressuscita a referência expirada");
    }
}

