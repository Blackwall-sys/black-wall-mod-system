//! Fila de trabalho do motor (jobs): criar, esperar, sincronizar, fechar.

use std::ffi::c_void;
pub(crate) const FILA_CRIAR_VM: u64 = 0x1_04dd_f080;

pub(crate) const FILA_SINCRONIZAR_VM: u64 = 0x1_04dd_f354;

pub(crate) const FILA_ESPERAR_VM: u64 = 0x1_04dd_f3bc;

pub(crate) const FILA_FECHAR_VM: u64 = 0x1_04dd_f488;

/// "Job terminou?" do dispatcher (salta pra `0x104de2e1c`), sobre um `&JobHandle` — o `LoadMaterialSetupAsync` usa sobre `+0x90`.
pub(crate) const TAREFA_TERMINOU_VM: u64 = 0x1_04dd_f8e8;

/// `SetLocalThreadParam` (u8; 255 no fim do corpo).
pub(crate) const THREAD_GRAVAR_VM: u64 = 0x1_04df_0d14;

pub(crate) const FILA_CRIAR_NO_GRUPO_VM: u64 = 0x1_04dd_f1c4;

pub(crate) const FILA_DESPACHAR_VM: u64 = 0x1_04dd_f514;

pub(crate) const FILA_CAPTURAR_VM: u64 = 0x1_04dd_f3c4;

/// Família estática de um job do motor (a do `MeshComponent::LoadResource`), só pro profiler.
pub(crate) const FAMILIA_DO_JOB_VM: u64 = 0x1_0841_67b0;

pub(crate) struct FilaDeJobs {
    dados: [u64; 16],
    esperar: unsafe extern "C" fn(*mut u64, *const u64),
    despachar: unsafe extern "C" fn(*const u64, u32, *mut u64, *mut u64),
    sincronizar: unsafe extern "C" fn(*mut u64),
    capturar: usize,
    fechar: unsafe extern "C" fn(*mut u64),
    familia: u64,
}

#[cfg(feature = "devtools")]
impl FilaDeJobs {
    pub(crate) fn dados_mut(&mut self) -> *mut u64 {
        self.dados.as_mut_ptr()
    }
}

fn enderecos_da_fila(em_grupo: bool, resolver: impl Fn(u64) -> *mut c_void) -> Option<[*mut c_void; 8]> {
    let criar = if em_grupo { FILA_CRIAR_NO_GRUPO_VM } else { FILA_CRIAR_VM };
    let enderecos = [
        criar, FILA_ESPERAR_VM, FILA_DESPACHAR_VM, FILA_SINCRONIZAR_VM,
        FILA_CAPTURAR_VM, FILA_FECHAR_VM, FAMILIA_DO_JOB_VM, THREAD_GRAVAR_VM,
    ].map(resolver);
    enderecos.iter().all(|endereco| !endereco.is_null()).then_some(enderecos)
}

/// A fila só é criada se o motor puder executar todas as operações sobre ela.
pub(crate) unsafe fn fila_de_jobs(grupo: *const c_void) -> Option<FilaDeJobs> {
    let [ctor, esperar, despachar, sincronizar, capturar, fechar, familia, _] =
        enderecos_da_fila(!grupo.is_null(), crate::rebase)?;
    if !grupo.is_null() && (grupo as usize % 8 != 0 || !crate::memoria::is_readable(grupo, 0x28)) {
        return None;
    }
    let mut fila = [0u64; 16];
    if grupo.is_null() {
        let ctor: unsafe extern "C" fn(*mut u64, u32, u64) -> *mut u64 = std::mem::transmute(ctor);
        ctor(fila.as_mut_ptr(), 0, 0);
    } else {
        let ctor: unsafe extern "C" fn(*mut u64, *const c_void) -> *mut u64 = std::mem::transmute(ctor);
        ctor(fila.as_mut_ptr(), grupo);
    }
    Some(FilaDeJobs {
        dados: fila,
        esperar: std::mem::transmute(esperar),
        despachar: std::mem::transmute(despachar),
        sincronizar: std::mem::transmute(sincronizar),
        capturar: capturar as usize,
        fechar: std::mem::transmute(fechar),
        familia: familia as u64,
    })
}

pub(crate) unsafe fn fila_esperar(fila: &mut FilaDeJobs, job: *const u64) {
    (fila.esperar)(fila.dados.as_mut_ptr(), job);
}

/// `DispatchJob`: descritor {corpo, alvo, família, 0} pelo `0x104ddf514` com o byte de parâmetros da fila (+0x28) e os handles +0x10/+0x18.
pub(crate) unsafe fn fila_despachar_solto(fila: &mut FilaDeJobs, corpo: unsafe extern "C" fn(*mut c_void, *const c_void), alvo: *mut c_void) {
    let descritor: [u64; 4] = [corpo as usize as u64, alvo as u64, fila.familia, 0];
    let dados = fila.dados.as_mut_ptr();
    let parametros = dados.cast::<u8>().add(0x28).read() as u32;
    (fila.despachar)(descritor.as_ptr(), parametros, dados.add(2), dados.add(3));
}

/// `SyncWait` da fila: encadeia a próxima etapa à anterior no despachante.
pub(crate) unsafe fn fila_sincronizar(fila: &mut FilaDeJobs) {
    (fila.sincronizar)(fila.dados.as_mut_ptr());
}

/// Fecha a etapa mesmo se o envio falhar depois de aceitar parte dos jobs.
pub(crate) unsafe fn fila_despachar_etapa(fila: &mut FilaDeJobs, enviar: impl FnOnce(&mut FilaDeJobs) -> bool) -> bool {
    let aceitou = enviar(fila);
    fila_sincronizar(fila);
    aceitou
}

/// `Capture` (JobHandle em sret) e destrutor da fila.
pub(crate) unsafe fn fila_capturar_e_fechar(fila: &mut FilaDeJobs) -> u64 {
    let mut job = 0u64;
    super::chamada::sret_chamar(
        fila.capturar as *mut c_void,
        [fila.dados.as_mut_ptr() as u64, 0, 0, 0],
        (&mut job as *mut u64).cast(),
    );
    fila_fechar(fila);
    job
}

pub(crate) unsafe fn fila_fechar(fila: &mut FilaDeJobs) {
    (fila.fechar)(fila.dados.as_mut_ptr());
}

/// Parâmetro de thread do job como o corpo do motor: `[[[grupo+0x20]]+0x21]` no começo (se houver), 255 no fim.
pub(crate) unsafe fn gravar_param_de_thread_do_job(grupo: *const c_void, fim: bool) {
    let endereco = crate::rebase(THREAD_GRAVAR_VM);
    if endereco.is_null() {
        return;
    }
    let definir: unsafe extern "C" fn(u32) = std::mem::transmute(endereco);
    if fim {
        definir(255);
        return;
    }
    if grupo.is_null() {
        return;
    }
    let p = (grupo as *const u64).add(4).read();
    if p != 0 {
        let q = (p as *const u64).read();
        if q != 0 {
            definir((q as *const u8).add(0x21).read() as u32);
        }
    }
}

/// Fila de jobs do motor na pilha: ctor `(q, 2, 0)` (como `0x101b0bf78`) -> `corpo(q)` -> `SyncWait` -> destrutor. Serve pra
/// esperar o job de um token (`resloadfila`/`resloadref`) e pra passar a fila a quem a recebe (`MeshComponent::LoadResource`).
/// 0x80 bytes: o construtor escreve até +0x31 que se veja; folga pro que não se viu.
pub(crate) unsafe fn com_fila_de_jobs(corpo: &mut dyn FnMut(*mut c_void)) -> bool {
    let enderecos = [FILA_CRIAR_VM, FILA_SINCRONIZAR_VM, FILA_FECHAR_VM].map(crate::rebase);
    com_fila_de_jobs_nos_enderecos(enderecos, corpo)
}

unsafe fn com_fila_de_jobs_nos_enderecos(
    [criar, sincronizar, fechar]: [*mut c_void; 3],
    corpo: &mut dyn FnMut(*mut c_void),
) -> bool {
    if criar.is_null() || sincronizar.is_null() || fechar.is_null() {
        return false;
    }
    let mut fila = [0u64; 16];
    let ctor: unsafe extern "C" fn(*mut u64, u32, u64) -> *mut u64 = std::mem::transmute(criar);
    let sync: unsafe extern "C" fn(*mut u64) = std::mem::transmute(sincronizar);
    let dtor: unsafe extern "C" fn(*mut u64) = std::mem::transmute(fechar);
    ctor(fila.as_mut_ptr(), 2, 0);
    corpo(fila.as_mut_ptr() as *mut c_void);
    sync(fila.as_mut_ptr());
    dtor(fila.as_mut_ptr());
    true
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn cada_etapa_encadeia_o_proximo_despacho_mesmo_se_aceitou_so_parte_dos_jobs() {
        const DEPENDENCIA: u64 = 0;
        fn registrar(dados: &mut [u64; 16], evento: u64) {
            let proximo = dados[0] as usize + 1;
            dados[proximo] = evento;
            dados[0] = proximo as u64;
        }
        unsafe extern "C" fn esperar(_: *mut u64, _: *const u64) {}
        unsafe extern "C" fn despachar(_: *const u64, _: u32, _: *mut u64, _: *mut u64) {}
        unsafe extern "C" fn fechar(_: *mut u64) {}
        unsafe extern "C" fn sincronizar(dados: *mut u64) {
            registrar(&mut *dados.cast(), DEPENDENCIA);
        }
        let mut fila = FilaDeJobs { dados: [0; 16], esperar, despachar, sincronizar, capturar: 0, fechar, familia: 0 };
        unsafe {
            assert!(fila_despachar_etapa(&mut fila, |fila| {
                registrar(&mut fila.dados, 1);
                registrar(&mut fila.dados, 2);
                true
            }));
            assert!(fila_despachar_etapa(&mut fila, |fila| {
                registrar(&mut fila.dados, 3);
                true
            }));
            assert!(!fila_despachar_etapa(&mut fila, |fila| {
                registrar(&mut fila.dados, 4);
                false
            }));
        }
        assert_eq!(fila.dados[0], 7);
        assert_eq!(fila.dados[1..=7], [1, 2, DEPENDENCIA, 3, DEPENDENCIA, 4, DEPENDENCIA]);
    }

    #[test]
    fn fila_publica_exige_o_construtor_certo_e_todas_as_rotinas() {
        let disponiveis = |ausente| move |endereco| {
            if endereco == ausente { std::ptr::null_mut() } else { std::ptr::dangling_mut() }
        };
        for vm in [
            FILA_ESPERAR_VM, FILA_DESPACHAR_VM, FILA_SINCRONIZAR_VM, FILA_CAPTURAR_VM,
            FILA_FECHAR_VM, FAMILIA_DO_JOB_VM, THREAD_GRAVAR_VM,
        ] {
            assert!(enderecos_da_fila(false, disponiveis(vm)).is_none());
            assert!(enderecos_da_fila(true, disponiveis(vm)).is_none());
        }
        assert!(enderecos_da_fila(false, disponiveis(FILA_CRIAR_VM)).is_none());
        assert!(enderecos_da_fila(true, disponiveis(FILA_CRIAR_NO_GRUPO_VM)).is_none());
        assert!(enderecos_da_fila(false, disponiveis(FILA_CRIAR_NO_GRUPO_VM)).is_some());
        assert!(enderecos_da_fila(true, disponiveis(FILA_CRIAR_VM)).is_some());
    }

    #[test]
    fn fila_so_abre_quando_pode_sincronizar_e_fechar() {
        use std::sync::atomic::{AtomicU64, Ordering};
        static FECHADO: AtomicU64 = AtomicU64::new(0);
        unsafe extern "C" fn criar(fila: *mut u64, tipo: u32, flags: u64) -> *mut u64 {
            fila.write(u64::from(tipo) + flags);
            fila
        }
        unsafe extern "C" fn sincronizar(fila: *mut u64) {
            fila.write(fila.read() * 3);
        }
        unsafe extern "C" fn fechar(fila: *mut u64) {
            FECHADO.store(fila.read(), Ordering::Relaxed);
        }
        let enderecos = [criar as *mut c_void, sincronizar as *mut c_void, fechar as *mut c_void];
        for i in 0..enderecos.len() {
            let mut incompletos = enderecos;
            incompletos[i] = std::ptr::null_mut();
            assert!(!unsafe { com_fila_de_jobs_nos_enderecos(incompletos, &mut |_| panic!("não deve usar fila incompleta")) });
        }
        assert!(unsafe {
            com_fila_de_jobs_nos_enderecos(enderecos, &mut |fila| {
                assert_eq!(fila.cast::<u64>().read(), 2);
                fila.cast::<u64>().write(4);
            })
        });
        assert_eq!(FECHADO.load(Ordering::Relaxed), 12);
    }
}

