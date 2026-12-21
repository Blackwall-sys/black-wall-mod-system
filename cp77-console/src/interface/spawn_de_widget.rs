//! Spawn de widget de biblioteca (`inkWidgetLibraryResource` pelo `SpawnFromLocal`/`SpawnFromExternal` do motor, síncrono e assíncrono): o controller
//! pedido no nome do item (`Item:Controller`, que telas de mod pedem), a biblioteca externa de um mod no spawn externo e o evento `InkWidget/Spawn`
//! (com o filtro do `inkWidgetTarget`).

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use bwms_primitives::dynarray::{DynArray, TAMANHO as TAMANHO_DYNARRAY};

use crate::cname::cname;
use crate::ganchos::{instalar_conferindo_prologo, original_publicado};
use crate::jogo::chamada::sret_chamar;
use crate::jogo::interface::{
    ASYNC_SPAWN_FROM_EXTERNAL_PROLOGO, ASYNC_SPAWN_FROM_EXTERNAL_VM, ASYNC_SPAWN_FROM_LOCAL_PROLOGO, ASYNC_SPAWN_FROM_LOCAL_VM,
    BUSCAR_BIBLIOTECA_EXTERNA_PROLOGO, BUSCAR_BIBLIOTECA_EXTERNA_VM,
    ENTREGA_DO_SPAWN_ASSINCRONO_PROLOGO, ENTREGA_DO_SPAWN_ASSINCRONO_VM, SPAWN_FROM_EXTERNAL_PROLOGO, SPAWN_FROM_EXTERNAL_VM, SPAWN_FROM_LOCAL_PROLOGO,
    SPAWN_FROM_LOCAL_VM,
};
use crate::jogo::objetos::{fraco_vivo, gravar_handle_forte, gravar_handle_fraco, handle_forte_de, soltar_fraco, soltar_handle};
use crate::register::class_is_kind_of;
use crate::rtti;

pub(crate) static ORIG_SPAWN_FROM_LOCAL: AtomicU64 = AtomicU64::new(0);
pub(crate) static ORIG_SPAWN_FROM_EXTERNAL: AtomicU64 = AtomicU64::new(0);
static ORIG_BUSCAR_EXTERNA: AtomicU64 = AtomicU64::new(0);
pub(crate) static ORIG_ASYNC_SPAWN_FROM_LOCAL: AtomicU64 = AtomicU64::new(0);
pub(crate) static ORIG_ASYNC_SPAWN_FROM_EXTERNAL: AtomicU64 = AtomicU64::new(0);
pub(crate) static ORIG_ENTREGA_DO_SPAWN_ASSINCRONO: AtomicU64 = AtomicU64::new(0);

/// `inkWidgetLibraryItemInstance`: `rootWidget` e `gameController`, Handles de 16 B. O `+0x48` é o que o filtro de controller do `inkWidgetTarget` lê.
const ITEM_RAIZ: usize = 0x38;
const ITEM_CONTROLLER: usize = 0x48;

/// `CResource::path` da biblioteca.
const BIBLIOTECA_CAMINHO: usize = 0x30;

/// Elemento do `externalLibraries` (`Ref<inkWidgetLibraryResource>`): caminho em `+0x00` e `SharedPtr` do token em `+0x08`/`+0x10`, o mesmo layout do
/// `blockRefs` que `arquivos_do_jogo::mesclar_blocos_no_mundo` anexa no Mac.
const EXTERNA_PASSO: usize = 0x18;
const EXTERNAS_LIMITE_OFFSET: usize = 0x100;

/// Offset do `externalLibraries` no `inkWidgetLibraryResource`, pelo RTTI do motor.
/// 0 = ainda não resolvido; [`EXTERNAS_RECUSADO`] = leitura desligada por layout incompatível.
pub(crate) static EXTERNAS_OFF: AtomicU64 = AtomicU64::new(0);
pub(crate) const EXTERNAS_RECUSADO: u64 = u64::MAX;

/// Chamadas do `SpawnFromLocal`, do `SpawnFromExternal` e controllers trocados, pro log do dev.
#[cfg(feature = "devtools")]
pub(crate) static CONTAGEM: [AtomicU64; 3] = [AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0)];

extern "C" {
    fn pthread_main_np() -> i32;
}

/// O hook troca o controller (`create_instance`), dispara o evento (`new_object`, `fire_event_args`) e injeta a dependência na thread principal e
/// em thread com script em execução (o executor do BWMS aberto nela): é onde o script do mod faz o próprio `new`, e na gameplay o script roda nos
/// workers com a GameThread esperando (230 de 230 amostras do `cp77_tick` fora da principal, e nenhum `SpawnFrom*` da gameplay na principal:
/// `cp77-symbols/notes/proofs/20261018-provas-015-anexos/U.txt` e `console-do-boot.log`). Fora dos dois (a carga assíncrona do próprio jogo, vista nos boots) o hook só chama a original.
/// Vale só pros dois síncronos; o `AsyncSpawnFrom*` e a entrega não passam por ele. O `AsyncSpawnFrom*` roda no job do processador de pedidos
/// (`0x104368b58`, despachado pelo `0x104ddf514`); a entrega roda no job que acabou de instanciar o item: o do processador com o pacote
/// carregado, ou a closure `0x10431ea84` sem ele.
#[cfg(not(test))]
fn na_game_thread() -> bool {
    let principal = unsafe { pthread_main_np() != 0 };
    principal || crate::inicio::boot::exec_depth() > 0
}

/// Nos testes o hook roda em threads do cargo: vale a marca da thread, ligada por padrão (o teste do desvio a desliga), ou o executor aberto.
#[cfg(test)]
fn na_game_thread() -> bool {
    testes::GAME_THREAD_NO_TESTE.with(|g| g.get()) || crate::inicio::boot::exec_depth() > 0
}

/// Chamadas de cada hook que só repassaram à original, pro veredito da 1ª do processo.
#[cfg(feature = "devtools")]
static FORA_DA_GAME_THREAD: [AtomicU64; 2] = [AtomicU64::new(0), AtomicU64::new(0)];

/// Veredito da 1ª chamada repassada de cada hook e, com o `telasmod` rodando, a conta do spawn `Item:Controller` vazio que ficou sem troca.
#[cfg(feature = "devtools")]
unsafe fn anotar_repasse(hook: usize, item: u64, saida: *mut [u64; 2]) {
    if crate::primeiras(&FORA_DA_GAME_THREAD[hook], 1) {
        let t = std::thread::current();
        crate::veredito_dev!(
            "[spawn] {} fora da thread principal e sem script em execução nela: o hook só chama a original; thread {:?} {:?}",
            ["SpawnFromLocal", "SpawnFromExternal"][hook],
            t.id(),
            t.name()
        );
    }
    if (*saida)[0] == 0 {
        super::teste_telas_de_mod::anotar_sem_troca(item);
    }
}

thread_local! {
    /// Dentro de um `SpawnFromExternal` hookado: o evento sai dele, com a biblioteca externa, depois da troca de controller; um `SpawnFromLocal` aninhado
    /// não despacha.
    static DENTRO_DO_EXTERNO: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// No `on_load` e de novo no `RegisterCallback` de `InkWidget/Spawn` (linha da tabela de grupos de evento).
pub(crate) unsafe fn instalar() {
    let resultados = [
        instalar_conferindo_prologo(SPAWN_FROM_LOCAL_VM, SPAWN_FROM_LOCAL_PROLOGO, spawn_local_tramp as *mut c_void, &ORIG_SPAWN_FROM_LOCAL),
        instalar_conferindo_prologo(SPAWN_FROM_EXTERNAL_VM, SPAWN_FROM_EXTERNAL_PROLOGO, spawn_externo_tramp as *mut c_void, &ORIG_SPAWN_FROM_EXTERNAL),
        instalar_conferindo_prologo(
            ASYNC_SPAWN_FROM_LOCAL_VM,
            ASYNC_SPAWN_FROM_LOCAL_PROLOGO,
            async_spawn_local as *mut c_void,
            &ORIG_ASYNC_SPAWN_FROM_LOCAL,
        ),
        instalar_conferindo_prologo(
            ASYNC_SPAWN_FROM_EXTERNAL_VM,
            ASYNC_SPAWN_FROM_EXTERNAL_PROLOGO,
            async_spawn_externo as *mut c_void,
            &ORIG_ASYNC_SPAWN_FROM_EXTERNAL,
        ),
        instalar_conferindo_prologo(
            ENTREGA_DO_SPAWN_ASSINCRONO_VM,
            ENTREGA_DO_SPAWN_ASSINCRONO_PROLOGO,
            antes_da_entrega as *mut c_void,
            &ORIG_ENTREGA_DO_SPAWN_ASSINCRONO,
        ),
        instalar_conferindo_prologo(
            BUSCAR_BIBLIOTECA_EXTERNA_VM,
            BUSCAR_BIBLIOTECA_EXTERNA_PROLOGO,
            buscar_externa_tramp as *mut c_void,
            &ORIG_BUSCAR_EXTERNA,
        ),
    ];
    if resultados.iter().any(Option::is_some) {
        crate::veredito_dev!(
            "[spawn] hooks SpawnFromLocal {:?}, SpawnFromExternal {:?}, AsyncSpawnFromLocal {:?}, AsyncSpawnFromExternal {:?}, entrega {:?}, FindExternalLibrary {:?}",
            resultados[0],
            resultados[1],
            resultados[2],
            resultados[3],
            resultados[4],
            resultados[5]
        );
    }
}

/// Os hooks do assíncrono e da entrega no ar: sem eles o item `Item:Controller` de grade ou lista virtual não nasce.
pub(crate) fn assincrono_no_ar() -> bool {
    [&ORIG_ASYNC_SPAWN_FROM_LOCAL, &ORIG_ASYNC_SPAWN_FROM_EXTERNAL, &ORIG_ENTREGA_DO_SPAWN_ASSINCRONO].iter().all(|o| o.load(Ordering::Relaxed) != 0)
}

pub(crate) fn bibliotecas_no_ar() -> bool {
    assincrono_no_ar() && [&ORIG_SPAWN_FROM_LOCAL, &ORIG_SPAWN_FROM_EXTERNAL, &ORIG_BUSCAR_EXTERNA]
        .iter().all(|o| o.load(Ordering::Acquire) != 0)
}

// ===== Spawn assíncrono =====

/// A referência fraca impede a reutilização do bloco de contagem antes que
/// a entrega consuma o registro ou o tick retire um pedido cancelado.
struct ControllerPendente {
    pedido: [u64; 2],
    nome: u64,
    controller: u64,
}

impl Drop for ControllerPendente {
    fn drop(&mut self) {
        unsafe { soltar_fraco(&mut self.pedido) };
    }
}

struct ControllersDaEntrega {
    pendentes: Mutex<Option<HashMap<u64, ControllerPendente>>>,
    tem_pendentes: AtomicBool,
}

impl ControllersDaEntrega {
    const fn nova() -> Self {
        Self { pendentes: Mutex::new(None), tem_pendentes: AtomicBool::new(false) }
    }

    fn vazia(&self) -> bool {
        !self.tem_pendentes.load(Ordering::Acquire)
    }

    unsafe fn registrar(&self, pedido: [u64; 2], nome: u64, controller: u64) -> bool {
        if crate::memoria::read_u64(pedido[1] as usize).is_none_or(|contagem| contagem as u32 == 0) {
            return false;
        }
        let mut estado = self.pendentes.lock().unwrap_or_else(PoisonError::into_inner);
        let mapa = estado.get_or_insert_with(HashMap::new);
        if mapa.contains_key(&pedido[1]) || mapa.try_reserve(1).is_err() {
            return false;
        }
        let mut pendente = ControllerPendente { pedido: [0; 2], nome, controller };
        // O callable ainda segura a referência forte durante esta cópia.
        gravar_handle_fraco(pendente.pedido.as_mut_ptr(), pedido);
        mapa.insert(pedido[1], pendente);
        self.tem_pendentes.store(true, Ordering::Release);
        true
    }

    fn retirar(&self, pedido: [u64; 2], nome: u64) -> Option<ControllerPendente> {
        let mut estado = self.pendentes.lock().unwrap_or_else(PoisonError::into_inner);
        let mapa = estado.as_mut()?;
        let pendente = mapa.get(&pedido[1])?;
        if pendente.pedido != pedido || pendente.nome != nome {
            return None;
        }
        let retirado = mapa.remove(&pedido[1]);
        self.tem_pendentes.store(!mapa.is_empty(), Ordering::Release);
        retirado
    }

    fn retirar_expirados(&self) {
        if self.vazia() {
            return;
        }
        let expirados = {
            let mut estado = self.pendentes.lock().unwrap_or_else(PoisonError::into_inner);
            let Some(mapa) = estado.as_mut() else { return };
            let expirados = mapa.extract_if(|_, pendente| unsafe { !fraco_vivo(pendente.pedido[1]) })
                .map(|(_, pendente)| pendente)
                .collect::<Vec<_>>();
            self.tem_pendentes.store(!mapa.is_empty(), Ordering::Release);
            expirados
        };
        drop(expirados);
    }
}

static CONTROLLERS_DA_ENTREGA: ControllersDaEntrega = ControllersDaEntrega::nova();

type AsyncLocal = unsafe extern "C" fn(*mut c_void, *mut c_void, u64, u64) -> u32;
type AsyncExterno = unsafe extern "C" fn(*mut c_void, *mut c_void, u64, u64, u64) -> u32;
type Entrega = unsafe extern "C" fn(*mut c_void, *mut [u64; 2]);

/// Gancho do `AsyncSpawnFromLocal(biblioteca, info, item, flag)` do motor.
unsafe extern "C" fn async_spawn_local(lib: *mut c_void, info: *mut c_void, item: u64, flag: u64) -> u32 {
    let original: AsyncLocal = std::mem::transmute(original_publicado(&ORIG_ASYNC_SPAWN_FROM_LOCAL));
    let r = original(lib, info, item, flag);
    if r & 1 != 0 {
        return r;
    }
    refazer_pedido_assincrono(info, item, |base| original(lib, info, base, flag)).unwrap_or(r)
}

/// Gancho do `AsyncSpawnFromExternal(biblioteca, info, caminho da externa, item, flag)` do motor.
unsafe extern "C" fn async_spawn_externo(lib: *mut c_void, info: *mut c_void, caminho: u64, item: u64, flag: u64) -> u32 {
    async_spawn_externo_com(lib, info, caminho, item, flag, || {
        if ORIG_ASYNC_SPAWN_FROM_LOCAL.load(Ordering::Acquire) == 0 {
            return None;
        }
        biblioteca_externa_para_spawn(lib, caminho).map(|(biblioteca, token, soltar)| {
            // O spawn local resolve o item dentro da biblioteca externa. A entrega imediata
            // roda dentro dele e, quando enfileira, AsyncSpawnFromDefPack copia o recurso do
            // pacote e o callable para o job, sem reter o ponteiro da biblioteca (Steam 2.5).
            let r = async_spawn_local(biblioteca as *mut c_void, info, item, flag);
            soltar.soltar(token);
            r
        })
    })
}

unsafe fn async_spawn_externo_com(lib: *mut c_void, info: *mut c_void, caminho: u64, item: u64, flag: u64, spawn_direto: impl FnOnce() -> Option<u32>) -> u32 {
    if let Some(r) = spawn_direto() {
        return r;
    }
    let original: AsyncExterno = std::mem::transmute(original_publicado(&ORIG_ASYNC_SPAWN_FROM_EXTERNAL));
    let r = original(lib, info, caminho, item, flag);
    if r & 1 != 0 {
        return r;
    }
    refazer_pedido_assincrono(info, item, |base| original(lib, info, caminho, base, flag)).unwrap_or(r)
}

/// A primeira recusa de cada tipo, por gancho ausente ou registro recusado.
#[cfg(feature = "devtools")]
static RECUSAS_DA_ENTREGA: [AtomicU64; 2] = [AtomicU64::new(0), AtomicU64::new(0)];

/// A entrega pode acontecer durante a chamada ou mais tarde em outra thread.
unsafe fn refazer_pedido_assincrono(info: *mut c_void, item: u64, tentar: impl FnOnce(u64) -> u32) -> Option<u32> {
    let nome = crate::cname::name_of(item)?;
    let (base, controller) = item_e_controller(&nome)?;
    if controller.is_empty() {
        return Some(tentar(base));
    }
    // Refeito sem a entrega no ar, o item nasceria com o controller do pacote, não com o pedido.
    if ORIG_ENTREGA_DO_SPAWN_ASSINCRONO.load(Ordering::Acquire) == 0 {
        #[cfg(feature = "devtools")]
        if crate::primeiras(&RECUSAS_DA_ENTREGA[0], 1) {
            crate::veredito_dev!("[spawn] assíncrono '{nome}' sem o gancho da entrega no ar: o pedido fica com o retorno da original");
        }
        return None;
    }
    let controller = cname(controller);
    // A entrega nativa precisa de uma instância válida. Recuse o fallback antes de enfileirar
    // o widget base se a classe pedida não está disponível.
    if !controller_disponivel_para_spawn(controller) {
        return None;
    }
    #[cfg(not(test))]
    let entrega = crate::rebase(ENTREGA_DO_SPAWN_ASSINCRONO_VM) as u64;
    #[cfg(test)]
    let entrega = testes::entrega_falsa as *const () as usize as u64;
    let pedido = pedido_do_info(info, entrega)?;
    if !CONTROLLERS_DA_ENTREGA.registrar(pedido, item, controller) {
        #[cfg(feature = "devtools")]
        if crate::primeiras(&RECUSAS_DA_ENTREGA[1], 1) {
            crate::veredito_dev!("[spawn] assíncrono '{nome}': registro do controller recusado, o pedido fica com o retorno da original");
        }
        return None;
    }
    let resultado = tentar(base);
    if resultado & 1 == 0 {
        CONTROLLERS_DA_ENTREGA.retirar(pedido, item);
    }
    Some(resultado)
}

// AsyncSpawnFromDefPack confere a tabela de operações em +0x20. O campo
// em +0x30 distingue o callable em linha do ponteiro no primeiro campo.
unsafe fn pedido_do_info(info: *mut c_void, entrega: u64) -> Option<[u64; 2]> {
    let mut bytes = [0u8; 0x34];
    if entrega == 0 || !crate::memoria::read_chunk(info as usize, &mut bytes) {
        return None;
    }
    let ops = u64::from_le_bytes(bytes[0x20..0x28].try_into().ok()?);
    if crate::memoria::read_u64(ops as usize)? != entrega {
        return None;
    }
    let flags = u32::from_le_bytes(bytes[0x30..].try_into().ok()?);
    let callable = if flags & 0x7fff_ffff != 0 {
        u64::from_le_bytes(bytes[..8].try_into().ok()?) as *const u8
    } else {
        info.cast()
    };
    pedido_e_bloco(callable)
}

/// Callable da entrega: o `SharedPtr` do pedido em `+0x10`/`+0x18` (o destrutor `0x10436929c` solta os dois). Pedido: o nome inteiro do item em
/// `+0x48`, que o processador grava (`0x1043643fc`) e passa ao `AsyncSpawnFrom*`.
const ENTREGA_PEDIDO: usize = 0x10;
const PEDIDO_NOME: usize = 0x48;
// +0x50 guarda o pai. A consulta de biblioteca usa o handle em +0x80
// e o caminho em +0xa0, que vale zero para o spawn local.
const PEDIDO_BIBLIOTECA: usize = 0x80;
const PEDIDO_CAMINHO_EXTERNO: usize = 0xa0;

struct SpawnPendente {
    biblioteca: u64,
    item: u64,
    instancia: [u64; 2],
}

impl Drop for SpawnPendente {
    fn drop(&mut self) {
        unsafe { soltar_handle(&mut self.instancia) }
    }
}

static SPAWNS_PENDENTES: Mutex<Vec<SpawnPendente>> = Mutex::new(Vec::new());
static TEM_SPAWNS_PENDENTES: AtomicBool = AtomicBool::new(false);

/// Entregas do pool são publicadas no próximo tick de script, com a instância ainda viva.
pub(crate) fn despachar_spawns_assincronos() {
    BIBLIOTECAS_DAS_RAIZES.retirar_expiradas();
    CONTROLLERS_DA_ENTREGA.retirar_expirados();
    if !TEM_SPAWNS_PENDENTES.load(Ordering::Acquire) {
        return;
    }
    let pendentes = {
        let mut fila = SPAWNS_PENDENTES.lock().unwrap_or_else(PoisonError::into_inner);
        TEM_SPAWNS_PENDENTES.store(false, Ordering::Release);
        std::mem::take(&mut *fila)
    };
    for p in pendentes {
        if evento_ligado() {
            unsafe { disparar_spawn(p.biblioteca, p.item, p.instancia[0] as usize) };
        }
    }
}

/// Gancho da entrega do spawn assíncrono (`ENTREGA_DO_SPAWN_ASSINCRONO_VM`).
unsafe extern "C" fn antes_da_entrega(entrega: *mut c_void, instancia: *mut [u64; 2]) {
    if !CONTROLLERS_DA_ENTREGA.vazia() {
        if let Some((inst, _nome, controller)) = troca_da_entrega(entrega.cast(), instancia, &CONTROLLERS_DA_ENTREGA) {
            #[cfg(feature = "devtools")]
            let inicio = Instant::now();
            let _trocou = trocar_controller(inst, controller);
            #[cfg(feature = "devtools")]
            anotar_troca_da_entrega(_nome, inst, _trocou, inicio.elapsed());
        }
    }
    let pendente = if evento_ligado() { evento_da_entrega(entrega.cast(), instancia) } else { None };
    let original: Entrega = std::mem::transmute(original_publicado(&ORIG_ENTREGA_DO_SPAWN_ASSINCRONO));
    original(entrega, instancia);
    if let Some(p) = pendente {
        let mut fila = SPAWNS_PENDENTES.lock().unwrap_or_else(PoisonError::into_inner);
        fila.push(p);
        TEM_SPAWNS_PENDENTES.store(true, Ordering::Release);
    }
}

unsafe fn evento_da_entrega(entrega: *const u8, instancia: *const [u64; 2]) -> Option<SpawnPendente> {
    if instancia.is_null() {
        return None;
    }
    let h = instancia.read_unaligned();
    if h[0] == 0 || h[1] == 0 {
        return None;
    }
    let (biblioteca, item) = dados_do_spawn(entrega)?;
    if na_game_thread() {
        disparar_spawn(biblioteca, item, h[0] as usize);
        return None;
    }
    crate::jogo::objetos::travar_fraco(h[1]).then(|| SpawnPendente { biblioteca, item, instancia: h })
}

unsafe fn pedido_da_entrega(entrega: *const u8) -> Option<*const u8> {
    if entrega.is_null() {
        return None;
    }
    // O callable é o argumento da original e possui uma referência ao pedido.
    let pedido = (entrega.add(ENTREGA_PEDIDO) as *const u64).read_unaligned() as *const u8;
    (!pedido.is_null()).then_some(pedido)
}

unsafe fn pedido_e_bloco(entrega: *const u8) -> Option<[u64; 2]> {
    let campo = (entrega as usize).checked_add(ENTREGA_PEDIDO)?;
    let mut bytes = [0; 16];
    crate::memoria::read_chunk(campo, &mut bytes).then_some(())?;
    let pedido = u64::from_le_bytes(bytes[..8].try_into().ok()?);
    let bloco = u64::from_le_bytes(bytes[8..].try_into().ok()?);
    (pedido != 0 && bloco != 0 && bloco.is_multiple_of(4)).then_some([pedido, bloco])
}

unsafe fn dados_do_spawn(entrega: *const u8) -> Option<(u64, u64)> {
    let pedido = pedido_da_entrega(entrega)?;
    let nome = ler_u64(pedido.wrapping_add(PEDIDO_NOME))?;
    let externo = ler_u64(pedido.wrapping_add(PEDIDO_CAMINHO_EXTERNO))?;
    let biblioteca = if externo == 0 {
        let lib = ler_u64(pedido.wrapping_add(PEDIDO_BIBLIOTECA))?;
        caminho_da_biblioteca(lib as *mut c_void)
    } else {
        externo
    };
    (biblioteca != 0 && nome != 0).then(|| (biblioteca, item_do_evento(nome)))
}

/// `(instância, nome inteiro, controller)` do pedido que usou o fallback.
unsafe fn troca_da_entrega(entrega: *const u8, instancia: *const [u64; 2], tabela: &ControllersDaEntrega) -> Option<(*mut u8, u64, u64)> {
    let pedido = pedido_e_bloco(entrega)?;
    let nome = ler_u64((pedido[0] as *const u8).wrapping_add(PEDIDO_NOME))?;
    let pendente = tabela.retirar(pedido, nome)?;
    if instancia.is_null() {
        return None;
    }
    let inst = (*instancia)[0];
    (inst != 0).then_some((inst as *mut u8, nome, pendente.controller))
}

/// `u64` em `p`, `None` ilegível.
unsafe fn ler_u64(p: *const u8) -> Option<u64> {
    crate::memoria::is_readable(p as *const c_void, 8).then(|| (p as *const u64).read_unaligned())
}

/// Trocas na entrega, pro veredito da 1ª do processo.
#[cfg(feature = "devtools")]
static ENTREGAS_TROCADAS: AtomicU64 = AtomicU64::new(0);

/// Tempo do `trocar_controller` na entrega: trocas, ns somados e o maior, pro veredito do `telasmod`.
#[cfg(any(test, feature = "devtools"))]
static CUSTO_DA_ENTREGA: [AtomicU64; 3] = [AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0)];

/// `(trocas, média em µs, maior em µs)` do `trocar_controller` na entrega desde o começo do processo.
#[cfg(any(test, feature = "devtools"))]
pub(crate) fn custo_da_entrega() -> (u64, f64, f64) {
    let [n, soma, maior] = CUSTO_DA_ENTREGA.each_ref().map(|c| c.load(Ordering::Relaxed));
    (n, if n == 0 { 0.0 } else { soma as f64 / n as f64 / 1000.0 }, maior as f64 / 1000.0)
}

/// Veredito da 1ª troca na entrega do processo, com a thread em que ela rodou e o tempo da troca, e a troca pro teste das telas de mod
/// (`telasmod`).
#[cfg(feature = "devtools")]
unsafe fn anotar_troca_da_entrega(nome: u64, instancia: *mut u8, trocou: Option<*mut c_void>, tempo: Duration) {
    let ns = tempo.as_nanos().min(u128::from(u64::MAX)) as u64;
    CUSTO_DA_ENTREGA[0].fetch_add(1, Ordering::Relaxed);
    CUSTO_DA_ENTREGA[1].fetch_add(ns, Ordering::Relaxed);
    CUSTO_DA_ENTREGA[2].fetch_max(ns, Ordering::Relaxed);
    let primeira = crate::primeiras(&ENTREGAS_TROCADAS, 1);
    if !primeira && !super::teste_telas_de_mod::rodando() {
        return;
    }
    let texto = crate::cname::name_of(nome).unwrap_or_else(|| format!("{nome:#018x}"));
    if primeira {
        let t = std::thread::current();
        crate::veredito_dev!(
            "[spawn] entrega assíncrona '{texto}': controller trocado={} em {} µs; thread {:?} {:?}, principal {}, script em execução {}",
            trocou.is_some(),
            ns / 1000,
            t.id(),
            t.name(),
            pthread_main_np() != 0,
            crate::inicio::boot::exec_depth() > 0
        );
    }
    let raiz = [(instancia.add(ITEM_RAIZ) as *const u64).read_unaligned(), (instancia.add(ITEM_RAIZ + 8) as *const u64).read_unaligned()];
    super::teste_telas_de_mod::anotar_troca(&texto, trocou.unwrap_or(std::ptr::null_mut()), raiz, true);
}

/// O despacho de `InkWidget/Spawn` está ligado: há ouvinte registrado (`WIDGET_SPAWN_ARMADO`) e a chave do `BwmsToggleWidgetSpawnEvent`
/// (`WIDGET_SPAWN_EVENT_ENABLED`) está ligada.
fn evento_ligado() -> bool {
    super::WIDGET_SPAWN_ARMADO.load(Ordering::Relaxed) && super::WIDGET_SPAWN_EVENT_ENABLED.load(Ordering::Relaxed)
}

/// Trampolim nu: o `x8` do chamador (a saída de 16 B) vira o 3º argumento.
#[unsafe(naked)]
unsafe extern "C" fn spawn_local_tramp() {
    core::arch::naked_asm!("mov x2, x8", "b {hook}", hook = sym depois_do_spawn_local)
}

/// Gancho do `SpawnFromLocal(biblioteca, item)` do motor, saída de 16 B no 3º argumento.
unsafe extern "C" fn depois_do_spawn_local(lib: *mut c_void, item: u64, saida: *mut [u64; 2]) {
    let original = original_publicado(&ORIG_SPAWN_FROM_LOCAL) as *mut c_void;
    let spawnar = |nome: u64| {
        sret_chamar(original, [lib as u64, nome, 0, 0], saida as *mut c_void);
    };
    spawnar(item);
    if !na_game_thread() {
        #[cfg(feature = "devtools")]
        anotar_repasse(0, item, saida);
        return;
    }
    let item_do_evento = refazer_com_controller(item, saida, spawnar);
    let instancia = (*saida)[0];
    let dentro_do_externo = DENTRO_DO_EXTERNO.try_with(|d| d.get()).unwrap_or(false);
    if instancia != 0 && evento_ligado() && !dentro_do_externo {
        disparar_spawn(caminho_da_biblioteca(lib), item_do_evento, instancia as usize);
    }
    #[cfg(feature = "devtools")]
    anotar_spawn(0, item, instancia);
}

/// Contagem do dev e log nas 8 primeiras chamadas e nas potências de 2.
#[cfg(feature = "devtools")]
fn anotar_spawn(hook: usize, item: u64, instancia: u64) {
    let n = CONTAGEM[hook].fetch_add(1, Ordering::Relaxed) + 1;
    if n <= 8 || n.is_power_of_two() {
        // Hash cru: o spawn achado não resolve o nome em lugar nenhum e o log não paga a ida ao pool do motor.
        crate::log_dev!("[spawn] {} #{n}: item {item:#018x} → instância {instancia:#x}", ["SpawnFromLocal", "SpawnFromExternal"][hook]);
    }
}

#[unsafe(naked)]
unsafe extern "C" fn spawn_externo_tramp() {
    core::arch::naked_asm!("mov x3, x8", "b {hook}", hook = sym depois_do_spawn_externo)
}

/// Gancho do `SpawnFromExternal(biblioteca, caminho da externa, item)` do motor, saída de 16 B no 4º argumento.
unsafe extern "C" fn depois_do_spawn_externo(lib: *mut c_void, caminho: u64, item: u64, saida: *mut [u64; 2]) {
    let original = original_publicado(&ORIG_SPAWN_FROM_EXTERNAL) as *mut c_void;
    if !na_game_thread() {
        sret_chamar(original, [lib as u64, caminho, item, 0], saida as *mut c_void);
        #[cfg(feature = "devtools")]
        anotar_repasse(1, item, saida);
        return;
    }
    let local = ORIG_SPAWN_FROM_LOCAL.load(Ordering::Relaxed);
    // Sem a segunda consulta o motor anexaria a raiz com uma biblioteca nula no proxy.
    let externa = if local != 0 && ORIG_BUSCAR_EXTERNA.load(Ordering::Acquire) != 0 {
        biblioteca_externa_para_spawn(lib, caminho)
    } else {
        None
    };
    let spawnar = |nome: u64| {
        let (funcao, args) = match &externa {
            Some((biblioteca, _, _)) => (local as *mut c_void, [*biblioteca, nome, 0, 0]),
            None => (original, [lib as u64, caminho, nome, 0]),
        };
        sret_chamar(funcao, args, saida as *mut c_void);
    };
    let marca_anterior = DENTRO_DO_EXTERNO.try_with(|d| d.replace(true)).unwrap_or(false);
    spawnar(item);
    let devolvido = refazer_com_controller(item, saida, spawnar);
    let _ = DENTRO_DO_EXTERNO.try_with(|d| d.set(marca_anterior));
    if let Some((biblioteca, token, _)) = externa {
        if (*saida)[0] != 0 {
            let mut origem = handle_forte_de(lib.cast());
            let vinculada = origem[0] == lib as u64 && vincular_biblioteca(origem, caminho, (*saida)[0], biblioteca, token);
            soltar_handle(&mut origem);
            if !vinculada {
                crate::veredito_dev!("[spawn] raiz recusada sem vínculo de biblioteca para {caminho:#x}");
                soltar_handle(&mut *saida);
            }
        }
    }
    let instancia = (*saida)[0];
    if instancia != 0 && evento_ligado() && !marca_anterior {
        disparar_spawn(caminho, item_do_evento(devolvido), instancia as usize);
    }
    #[cfg(feature = "devtools")]
    {
        anotar_spawn(1, item, instancia);
        crate::selftest::c135_ver_spawn_externo(lib, caminho, devolvido, instancia as usize);
    }
    if let Some((_, token, soltar)) = externa {
        soltar.soltar(token);
    }
}

/// O proxy da camada guarda uma referência fraca à biblioteca. A raiz determina a vida do
/// recurso sem impedir que a tela feche. A origem fraca distingue endereços reutilizados.
struct BibliotecaDaRaiz {
    origem: [u64; 2],
    caminho: u64,
    raiz: [u64; 2],
    biblioteca: [u64; 2],
}

impl Drop for BibliotecaDaRaiz {
    fn drop(&mut self) {
        unsafe {
            soltar_fraco(&mut self.origem);
            soltar_fraco(&mut self.raiz);
            soltar_handle(&mut self.biblioteca);
        }
    }
}

struct BibliotecasDasRaizes {
    vinculos: Mutex<Vec<BibliotecaDaRaiz>>,
    ativa: AtomicBool,
}

impl BibliotecasDasRaizes {
    const fn nova() -> Self {
        Self { vinculos: Mutex::new(Vec::new()), ativa: AtomicBool::new(false) }
    }

    /// O chamador possui os três handles fortes até o fim da cópia.
    unsafe fn registrar(&self, origem: [u64; 2], caminho: u64, raiz: [u64; 2], biblioteca: [u64; 2]) -> bool {
        if caminho == 0 || [origem, raiz, biblioteca].iter().any(|h| h.contains(&0) || !h[1].is_multiple_of(4) || !fraco_vivo(h[1])) {
            return false;
        }
        let mut vinculos = self.vinculos.lock().unwrap_or_else(PoisonError::into_inner);
        if vinculos.try_reserve(1).is_err() {
            return false;
        }
        let mut v = BibliotecaDaRaiz { origem: [0; 2], caminho, raiz: [0; 2], biblioteca: [0; 2] };
        gravar_handle_fraco(v.origem.as_mut_ptr(), origem);
        gravar_handle_fraco(v.raiz.as_mut_ptr(), raiz);
        gravar_handle_forte(v.biblioteca.as_mut_ptr(), biblioteca);
        vinculos.push(v);
        self.ativa.store(true, Ordering::Release);
        true
    }

    unsafe fn consultar(&self, origem: u64, caminho: u64, saida: &mut [u64; 2]) -> bool {
        if !self.ativa.load(Ordering::Acquire) || *saida != [0, 0] {
            return false;
        }
        let vinculos = self.vinculos.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(v) = vinculos.iter().rev().find(|v| {
            v.origem[0] == origem && v.caminho == caminho && fraco_vivo(v.origem[1]) && fraco_vivo(v.raiz[1])
        }) else {
            return false;
        };
        gravar_handle_forte(saida.as_mut_ptr(), v.biblioteca);
        true
    }

    fn retirar_expiradas(&self) {
        if !self.ativa.load(Ordering::Acquire) {
            return;
        }
        let expiradas = {
            let mut vinculos = self.vinculos.lock().unwrap_or_else(PoisonError::into_inner);
            let expiradas = vinculos.extract_if(.., |v| unsafe { !fraco_vivo(v.raiz[1]) }).collect::<Vec<_>>();
            self.ativa.store(!vinculos.is_empty(), Ordering::Release);
            expiradas
        };
        // O último forte pode executar o destrutor do recurso no motor.
        drop(expiradas);
    }
}

static BIBLIOTECAS_DAS_RAIZES: BibliotecasDasRaizes = BibliotecasDasRaizes::nova();

unsafe fn vincular_biblioteca(origem: [u64; 2], caminho: u64, instancia: u64, biblioteca: u64, token: [u64; 2]) -> bool {
    // O SharedPtr do token e o Handle do recurso têm blocos de contagem diferentes.
    let ler_handle = |base: u64, off: usize| -> Option<[u64; 2]> {
        let p = (base as usize).checked_add(off)?;
        let h = [crate::memoria::read_u64(p)?, crate::memoria::read_u64(p.checked_add(8)?)?];
        crate::memoria::is_readable(h[1] as *const c_void, 8).then_some(h)
    };
    let (Some(raiz), Some(recurso)) = (ler_handle(instancia, ITEM_RAIZ), ler_handle(token[0], 0x28)) else {
        return false;
    };
    if recurso[0] != biblioteca {
        return false;
    }
    BIBLIOTECAS_DAS_RAIZES.registrar(origem, caminho, raiz, recurso)
}

#[unsafe(naked)]
unsafe extern "C" fn buscar_externa_tramp() {
    core::arch::naked_asm!("mov x2, x8", "b {hook}", hook = sym buscar_externa)
}

/// A consulta nativa vence. Só a dependência ausente usa a biblioteca do spawn direto,
/// sem escrever no array externalLibraries que os jobs do motor leem em paralelo.
unsafe extern "C" fn buscar_externa(lib: *mut c_void, caminho: u64, saida: *mut [u64; 2]) {
    let original = original_publicado(&ORIG_BUSCAR_EXTERNA) as *mut c_void;
    sret_chamar(original, [lib as u64, caminho, 0, 0], saida.cast());
    if *saida == [0, 0] && BIBLIOTECAS_DAS_RAIZES.consultar(lib as u64, caminho, &mut *saida) {
        crate::veredito_dev!("[spawn] FindExternalLibrary completou a consulta para {caminho:#x}");
    }
}

/// O token mantém a biblioteca viva durante o spawn. A raiz síncrona recebe um forte próprio.
unsafe fn biblioteca_externa_para_spawn(
    lib: *mut c_void,
    caminho: u64,
) -> Option<(u64, [u64; 2], crate::jogo::recursos::SoltarToken)> {
    if caminho == 0 || !rtti::sane(lib) {
        return None;
    }
    let off = offset_das_externas()?;
    if !precisa_carregar_externa(lib, off, caminho)? {
        return None;
    }
    // Um caminho ausente no depot pode devolver um token que nunca termina.
    if crate::resource_exists_hash(caminho) == Some(false) {
        return None;
    }
    let soltar = crate::jogo::recursos::SoltarToken::resolver()?;
    let token = crate::jogo::recursos::token_do_path(caminho)?;
    if let Some(recurso) = esperar_dependencia(token[0], ESPERA_DA_DEPENDENCIA) {
        let biblioteca = rtti::class_of(recurso as *mut c_void);
        if class_is_kind_of(biblioteca, rtti::class_of(lib)) {
            return Some((recurso, token, soltar));
        }
    }
    soltar.soltar(token);
    None
}

/// O item que o evento `InkWidget/Spawn` leva para o nome `item`.
fn item_do_evento(item: u64) -> u64 {
    crate::cname::name_of(item).and_then(|nome| item_e_controller(&nome).map(|(base, _)| base)).unwrap_or(item)
}

/// Com a saída vazia, pede o spawn de novo pelo `Item` de um nome `Item:Controller` e troca o controller; devolve o item que o evento leva.
unsafe fn refazer_com_controller(item: u64, saida: *mut [u64; 2], spawnar: impl Fn(u64)) -> u64 {
    if (*saida)[0] != 0 {
        return item;
    }
    let Some(nome) = crate::cname::name_of(item) else {
        return item;
    };
    let Some((base, controller)) = item_e_controller(&nome) else {
        return item;
    };
    spawnar(base);
    let instancia = (*saida)[0] as *mut u8;
    if !instancia.is_null() && !controller.is_empty() {
        let trocou = trocar_controller(instancia, cname(controller));
        #[cfg(feature = "devtools")]
        anotar_troca_sincrona(&nome, instancia, trocou);
        if trocou.is_none() {
            // O chamador recebe a raiz como resultado do pedido, já com o controller que ele usa.
            soltar_handle(&mut *saida);
        }
    }
    base
}

/// Contagem, veredito da 1ª troca síncrona e a troca pro teste das telas de mod (`telasmod`).
#[cfg(feature = "devtools")]
unsafe fn anotar_troca_sincrona(nome: &str, instancia: *mut u8, trocou: Option<*mut c_void>) {
    if CONTAGEM[2].fetch_add(1, Ordering::Relaxed) == 0 {
        crate::veredito_dev!("[spawn] '{nome}' refeito pelo item: controller trocado={}", trocou.is_some());
    }
    let raiz = [ler_u64(instancia.wrapping_add(ITEM_RAIZ)).unwrap_or(0), ler_u64(instancia.wrapping_add(ITEM_RAIZ + 8)).unwrap_or(0)];
    super::teste_telas_de_mod::anotar_troca(nome, trocou.unwrap_or(std::ptr::null_mut()), raiz, false);
}

/// `Item:Controller` → (hash do `Item`, nome do controller).
pub(crate) fn item_e_controller(nome: &str) -> Option<(u64, &str)> {
    let (item, controller) = nome.split_once(':')?;
    (!item.is_empty()).then(|| (cname(item), controller))
}

/// Põe na instância spawnada um controller novo da classe `controller` (hash do nome).
unsafe fn trocar_controller(instancia: *mut u8, controller: u64) -> Option<*mut c_void> {
    if !crate::memoria::is_readable(instancia.cast(), ITEM_CONTROLLER + 16)
        || crate::rebase(rtti::ADDR_HANDLE_CTOR).is_null()
    {
        return None;
    }
    let (cls, destino) = classe_do_controller(controller)?;
    let campo = campo_do_controller(destino, instancia)?;
    let novo = rtti::create_instance(cls);
    if novo.is_null() {
        return None;
    }
    let mut handle = [0u64; 2];
    rtti::make_handle(handle.as_mut_ptr() as *mut c_void, novo);
    if handle[0] == 0 || handle[1] == 0 {
        return None;
    }
    let mut antigo = [campo.read_unaligned(), campo.add(1).read_unaligned()];
    campo.write_unaligned(handle[0]);
    campo.add(1).write_unaligned(handle[1]);
    if antigo[0] != 0 {
        let velho = antigo[0] as *mut c_void;
        herdar_campos(novo, cls, velho, rtti::class_of(velho));
    }
    soltar_handle(&mut antigo);
    Some(novo)
}

#[derive(Clone, Copy)]
enum DestinoDoController {
    Instancia,
    Raiz,
}

unsafe fn classe_do_controller(controller: u64) -> Option<(*mut c_void, DestinoDoController)> {
    let reg = rtti::Registry::obtain()?;
    let cls = reg.script_class(controller);
    if !rtti::sane(cls) {
        return None;
    }
    let destino = destino_do_controller(cls, reg.class_by_name("inkIWidgetController"), reg.class_by_name("inkWidgetLogicController"))?;
    Some((cls, destino))
}

unsafe fn controller_disponivel_para_spawn(controller: u64) -> bool {
    #[cfg(test)]
    if testes::CONTROLLER_PRESENTE_NO_TESTE.with(|c| c.get() == Some(controller)) {
        return true;
    }
    classe_do_controller(controller).is_some()
}

unsafe fn destino_do_controller(cls: *mut c_void, cls_game: *mut c_void, cls_logica: *mut c_void) -> Option<DestinoDoController> {
    if class_is_kind_of(cls, cls_game) {
        Some(DestinoDoController::Instancia)
    } else if class_is_kind_of(cls, cls_logica) {
        Some(DestinoDoController::Raiz)
    } else {
        None
    }
}

/// O campo de 16 B que o controller ocupa na instância.
unsafe fn campo_do_controller(destino: DestinoDoController, instancia: *mut u8) -> Option<*mut u64> {
    match destino {
        DestinoDoController::Instancia => Some(instancia.add(ITEM_CONTROLLER) as *mut u64),
        DestinoDoController::Raiz => {
            let raiz = ler_u64(instancia.add(ITEM_RAIZ))?;
            if raiz == 0 {
                return None;
            }
            let campo = (raiz as *mut u8).add(super::C175_WIDGET_CONTROLLER);
            crate::memoria::is_readable(campo as *const c_void, 16).then_some(campo as *mut u64)
        }
    }
}

/// Teto da espera pela carga da biblioteca externa.
const ESPERA_DA_DEPENDENCIA: Duration = Duration::from_millis(1000);

/// Offset de `externalLibraries` registrado para esta execução.
unsafe fn offset_das_externas() -> Option<usize> {
    offset_externo_cacheado(&EXTERNAS_OFF, || {
        let reg = rtti::Registry::obtain()?;
        let cls = reg.class_by_name("inkWidgetLibraryResource");
        if cls.is_null() {
            return None;
        }
        let prop = rtti::find_property_in_class(cls, "externalLibraries");
        if prop.is_null() {
            return None;
        }
        let p = prop as *const u8;
        let tipo = p.cast::<*mut c_void>().read_unaligned();
        let off = p.add(0x20).cast::<u32>().read_unaligned();
        let categoria = rtti::type_kind(tipo)?;
        let no_holder = rtti::prop_in_holder(prop);
        let layout = if categoria != rtti::ertti::ARRAY {
            None
        } else {
            let interno = rtti::get_inner_type(tipo)?;
            let elemento = rtti::type_kind(interno)?;
            let tamanho = rtti::type_size(interno);
            if tamanho == 0 {
                return None;
            }
            layout_das_externas(off, no_holder, Some(categoria), Some(elemento), tamanho)
        };
        crate::veredito_dev!("[spawn] externalLibraries pelo RTTI: classe {cls:p}, prop {prop:p}, offset aceito {layout:x?}");
        Some(layout)
    })
}

/// A ausência de metadados fica pendente. Somente um layout lido e
/// incompatível pode desativar a leitura do campo nesta execução.
fn offset_externo_cacheado(cache: &AtomicU64, consultar: impl FnOnce() -> Option<Option<usize>>) -> Option<usize> {
    let guardado = cache.load(Ordering::Relaxed);
    let valor = if guardado == 0 {
        let aferido = consultar()?.map_or(EXTERNAS_RECUSADO, |off| off as u64);
        match cache.compare_exchange(0, aferido, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => aferido,
            Err(publicado) => publicado,
        }
    } else {
        guardado
    };
    (valor != EXTERNAS_RECUSADO).then_some(valor as usize)
}

/// O offset aceito para o `externalLibraries` pelo que o RTTI descreve.
fn layout_das_externas(off: u32, no_holder: bool, tipo: Option<u8>, elemento: Option<u8>, tamanho_do_elemento: u32) -> Option<usize> {
    // `[0x38, 0x100)`: depois do `CResource::path` (`+0x30`) e dentro da biblioteca.
    let off = off as usize;
    let aceito = !no_holder
        && tipo == Some(rtti::ertti::ARRAY)
        && elemento == Some(rtti::ertti::RESOURCE_REFERENCE)
        && tamanho_do_elemento as usize == EXTERNA_PASSO
        && (0x38..EXTERNAS_LIMITE_OFFSET).contains(&off);
    aceito.then_some(off)
}

/// Deixa com o motor a própria biblioteca e as dependências com recurso pronto.
/// Uma entrada declarada sem token utilizável precisa passar pelo carregador.
unsafe fn precisa_carregar_externa(lib: *mut c_void, off: usize, caminho: u64) -> Option<bool> {
    let relativo = off.checked_sub(BIBLIOTECA_CAMINHO)?;
    let mut campos = [0u8; EXTERNAS_LIMITE_OFFSET - BIBLIOTECA_CAMINHO + TAMANHO_DYNARRAY];
    let campos = campos.get_mut(..relativo.checked_add(TAMANHO_DYNARRAY)?)?;
    if !crate::memoria::read_chunk((lib as usize).checked_add(BIBLIOTECA_CAMINHO)?, campos) {
        return None;
    }
    if caminho.to_le_bytes() == campos[..8] {
        return Some(false);
    }
    let lista = DynArray::decodificar(campos, relativo)?;
    if !lista.estrutura_valida() || !lista.capacidade_plausivel() {
        return None;
    }

    let mut buffer = [0u8; 16 * EXTERNA_PASSO];
    let mut restantes = lista.size as usize * EXTERNA_PASSO;
    let mut cursor = lista.entries as usize;
    let caminho = caminho.to_le_bytes();
    while restantes > 0 {
        let tamanho = restantes.min(buffer.len());
        let lote = &mut buffer[..tamanho];
        if !crate::memoria::read_chunk(cursor, lote) {
            return None;
        }
        for entrada in lote.chunks_exact(EXTERNA_PASSO) {
            if entrada[..8] != caminho {
                continue;
            }
            let tok = u64::from_le_bytes(entrada[8..16].try_into().ok()?);
            if esperar_dependencia(tok, Duration::ZERO).is_some() {
                return Some(false);
            }
        }
        cursor = cursor.checked_add(tamanho)?;
        restantes -= tamanho;
    }
    Some(true)
}

/// Consulta ou espera o LoadAsync da biblioteca com prazo. Sincronizar uma fila
/// do motor aqui poderia bloquear o spawn mesmo depois de esgotado o prazo.
unsafe fn esperar_dependencia(token: u64, prazo: Duration) -> Option<u64> {
    if token == 0 {
        return None;
    }
    let inicio = (!prazo.is_zero()).then(Instant::now);
    let mut estado = [0; 8];
    let endereco_estado = (token as usize).checked_add(0x58)?;
    loop {
        if !crate::memoria::read_chunk(endereco_estado, &mut estado) {
            return None;
        }
        let finalizado = i32::from_le_bytes([estado[0], estado[1], estado[2], estado[3]]);
        match crate::arquivos_do_jogo::resource_token_status(finalizado, estado[4]) {
            1 => return crate::memoria::read_u64((token as usize).checked_add(0x28)?).filter(|&recurso| recurso != 0),
            0 => {}
            _ => return None,
        }
        let restante = prazo.checked_sub(inicio?.elapsed()).filter(|d| !d.is_zero())?;
        std::thread::sleep(restante.min(Duration::from_millis(1)));
    }
}

/// Copia de `origem` para `destino` os campos de mesmo nome e tipo; devolve quantos.
pub(crate) unsafe fn herdar_campos(destino: *mut c_void, cls_destino: *mut c_void, origem: *mut c_void, cls_origem: *mut c_void) -> usize {
    let props_origem = rtti::props_crus(cls_origem);
    let props_destino = rtti::props_crus(cls_destino);
    let chaves = |props: &[*const u8]| -> Vec<(u64, usize)> {
        props.iter().map(|p| ((p.add(0x08) as *const u64).read_unaligned(), (*p as *const usize).read_unaligned())).collect()
    };
    let pares = campos_herdados(&chaves(&props_origem), &chaves(&props_destino));
    pares
        .into_iter()
        .filter(|&(i, j)| {
            let (Some((valor, tipo)), Some((campo, _))) =
                (rtti::campo_e_tipo(origem, props_origem[i] as *const c_void), rtti::campo_e_tipo(destino, props_destino[j] as *const c_void))
            else {
                return false;
            };
            rtti::type_assign(tipo, campo, valor)
        })
        .count()
}

/// Pares `(índice na origem, índice no destino)` de `(nome, tipo)`.
pub(crate) fn campos_herdados(origem: &[(u64, usize)], destino: &[(u64, usize)]) -> Vec<(usize, usize)> {
    // Só a 1ª prop do nome no destino conta (a classe antes dos pais), como o `GetProperty` do jogo.
    origem
        .iter()
        .enumerate()
        .filter_map(|(i, (nome, tipo))| destino.iter().position(|(n, _)| n == nome).filter(|&j| destino[j].1 == *tipo).map(|j| (i, j)))
        .collect()
}

/// `CResource::path` da biblioteca; 0 ilegível.
unsafe fn caminho_da_biblioteca(lib: *mut c_void) -> u64 {
    let campo = (lib as *const u8).wrapping_add(BIBLIOTECA_CAMINHO);
    if lib.is_null() || !crate::memoria::is_readable(campo as *const c_void, 8) {
        return 0;
    }
    (campo as *const u64).read_unaligned()
}

/// `InkWidget/Spawn` com a biblioteca, o item e a instância; devolve quantos ouvintes receberam.
unsafe fn disparar_spawn(biblioteca: u64, item: u64, instancia: usize) -> usize {
    #[cfg(feature = "devtools")]
    crate::selftest::c135_anotar(biblioteca, item, instancia);
    let Some(arg) = super::make_inkwidgetspawnevent_arg(biblioteca, item, instancia) else {
        return 0;
    };
    let rtti::Arg::Handle(obj, bloco) = arg else {
        return 0;
    };
    let recebidos = crate::tipos_do_motor::fire_event_args("InkWidget/Spawn", &[arg]);
    // Getters chamados depois do despacho, num evento que o script guardou, respondem vazio.
    if let Ok(mut estados) = super::INKWIDGETSPAWN_STATES.lock() {
        estados.retain(|e| e.0 != obj as usize);
    }
    let mut handle = [obj as u64, bloco as u64];
    soltar_handle(&mut handle);
    recebidos
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::tipos_do_motor::TESTES_DE_CALLBACKS_EM_SERIE;
    use std::sync::atomic::AtomicU32;
    use std::sync::Mutex;

    thread_local! {
        /// Se o hook vê a thread do teste como a game thread (`na_game_thread`).
        pub(super) static GAME_THREAD_NO_TESTE: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
        pub(super) static CONTROLLER_PRESENTE_NO_TESTE: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
    }

    /// Itens que a original falsa recebeu, na ordem.
    static PEDIDOS: Mutex<Vec<u64>> = Mutex::new(Vec::new());
    const INSTANCIA_FALSA: u64 = 0x7e57_5000_0000;

    /// Original falsa dos dois spawns: acha só o item `Root`, como a biblioteca que não tem `Root:Controller`.
    unsafe extern "C" fn spawn_falso(item: u64, saida: *mut [u64; 2]) {
        PEDIDOS.lock().unwrap_or_else(|e| e.into_inner()).push(item);
        *saida = if item == cname("Root") { [INSTANCIA_FALSA, 0] } else { [0, 0] };
    }

    unsafe extern "C" fn local_falso(_lib: *mut c_void, item: u64, saida: *mut [u64; 2]) {
        spawn_falso(item, saida);
    }

    unsafe extern "C" fn externo_falso(_lib: *mut c_void, _caminho: u64, item: u64, saida: *mut [u64; 2]) {
        spawn_falso(item, saida);
    }

    #[unsafe(naked)]
    unsafe extern "C" fn local_falso_tramp() {
        core::arch::naked_asm!("mov x2, x8", "b {f}", f = sym local_falso)
    }

    #[unsafe(naked)]
    unsafe extern "C" fn externo_falso_tramp() {
        core::arch::naked_asm!("mov x3, x8", "b {f}", f = sym externo_falso)
    }

    #[unsafe(naked)]
    unsafe extern "C" fn busca_vazia() {
        core::arch::naked_asm!("stp xzr, xzr, [x8]", "ret");
    }

    /// Chama o hook pela entrada, como o motor: argumentos em `x0`–`x2` e a saída no `x8`. Devolve a saída e os itens que a original recebeu.
    unsafe fn pelo_hook(tramp: unsafe extern "C" fn(), args: [u64; 4]) -> ([u64; 2], Vec<u64>) {
        PEDIDOS.lock().unwrap_or_else(|e| e.into_inner()).clear();
        let mut saida = [0xdead_u64, 0xdead];
        sret_chamar(tramp as *mut c_void, args, saida.as_mut_ptr() as *mut c_void);
        (saida, PEDIDOS.lock().unwrap_or_else(|e| e.into_inner()).clone())
    }

    fn publicar(orig: &AtomicU64, f: unsafe extern "C" fn()) -> u64 {
        orig.swap(f as usize as u64, Ordering::Relaxed)
    }

    #[test]
    fn item_e_controller_parte_no_primeiro_dois_pontos() {
        assert_eq!(item_e_controller("Root:ModDeTeste.TelaController"), Some((cname("Root"), "ModDeTeste.TelaController")));
        assert_eq!(item_e_controller("Lojas:ModDeTeste.UI.ListaDeLojasController"), Some((cname("Lojas"), "ModDeTeste.UI.ListaDeLojasController")));
        assert_eq!(item_e_controller("a:b:c"), Some((cname("a"), "b:c")), "o controller fica com o resto, como o strchr");
        assert_eq!(item_e_controller("Root:"), Some((cname("Root"), "")), "controller vazio: spawna o item sem trocar");
        assert_eq!(item_e_controller("Root"), None);
        assert_eq!(item_e_controller(":Controller"), None, "item vazio não nomeia item da biblioteca");
        assert_eq!(item_e_controller(""), None);
    }

    // Nomes do espelho (`intern`): o pool do motor não existe no teste.
    #[test]
    fn item_do_evento_tira_o_controller() {
        assert_eq!(item_do_evento(crate::cname::intern("TesteItem:TesteController")), cname("TesteItem"));
        let so_item = crate::cname::intern("TesteItem");
        assert_eq!(item_do_evento(so_item), so_item);
    }

    #[test]
    fn entrega_assincrona_usa_biblioteca_certa_e_retem_a_instancia_no_worker() {
        use std::sync::atomic::AtomicU32;
        let mut biblioteca = [0u64; 8];
        biblioteca[BIBLIOTECA_CAMINHO / 8] = 0xcafe;
        let mut pedido = [0u64; PEDIDO_CAMINHO_EXTERNO / 8 + 1];
        pedido[PEDIDO_NOME / 8] = crate::cname::intern("Linha:Wardrobe.RowController");
        // O layout do pedido é independente da constante usada na leitura.
        let mut pai = [0u64; 8];
        pai[BIBLIOTECA_CAMINHO / 8] = 0xdead;
        pedido[0x50 / 8] = pai.as_ptr() as u64;
        pedido[0x80 / 8] = biblioteca.as_ptr() as u64;
        let mut entrega = [0u64; ENTREGA_PEDIDO / 8 + 1];
        let corpo = pedido.as_mut_ptr();
        entrega[ENTREGA_PEDIDO / 8] = corpo as u64;
        let entrega = entrega.as_ptr().cast::<u8>();
        unsafe {
            assert_eq!(dados_do_spawn(entrega), Some((0xcafe, cname("Linha"))));
            corpo.add(0x80 / 8).write(0);
            assert_eq!(dados_do_spawn(entrega), None);
            corpo.add(0xa0 / 8).write(0xf00d);
            assert_eq!(dados_do_spawn(entrega), Some((0xf00d, cname("Linha"))));
        }
        let refcount = [AtomicU32::new(1), AtomicU32::new(1)];
        let instancia = [INSTANCIA_FALSA, refcount.as_ptr() as u64];
        GAME_THREAD_NO_TESTE.with(|g| {
            let anterior = g.replace(false);
            let pendente = unsafe { evento_da_entrega(entrega, &instancia) }.unwrap();
            assert_eq!((pendente.biblioteca, pendente.item), (0xf00d, cname("Linha")));
            assert_eq!(refcount[0].load(Ordering::Relaxed), 2);
            drop(pendente);
            assert_eq!(refcount[0].load(Ordering::Relaxed), 1);
            refcount[0].store(0, Ordering::Relaxed);
            assert!(unsafe { evento_da_entrega(entrega, &instancia) }.is_none());
            assert_eq!(refcount[0].load(Ordering::Relaxed), 0);
            g.set(anterior);
        });
    }

    #[test]
    fn campos_herdados_pelo_primeiro_nome_e_mesmo_tipo() {
        let origem = [(1, 0x10), (2, 0x20), (3, 0x30), (4, 0x40)];
        // O nome 2 aparece 2 vezes no destino (classe e pai): vale o 1º, de tipo diferente, e o campo não passa — o `GetProperty` não procura o 2º.
        let destino = [(3, 0x30), (2, 0x99), (2, 0x20), (1, 0x10)];
        assert_eq!(campos_herdados(&origem, &destino), vec![(0, 3), (2, 0)]);
        assert_eq!(campos_herdados(&[], &destino), vec![]);
        assert_eq!(campos_herdados(&origem, &[]), vec![]);
    }

    /// Classe falsa com o layout que `rtti::props_crus` lê: props em `+0x28` (tamanho em `+0x34`), pai em `+0x10`; cada prop com o tipo em `+0x00`, o
    /// CName em `+0x08`, o offset do valor em `+0x20` e as flags (sem `inValueHolder`) em `+0x28`.
    struct ClasseFalsa {
        classe: Box<[u64; 16]>,
        lista: Box<[u64; 4]>,
        props: Box<[[u64; 6]; 4]>,
    }

    impl ClasseFalsa {
        fn nova(campos: &[(&str, *const [u64; 12], u32)], pai: *mut c_void) -> Self {
            let mut c = ClasseFalsa { classe: Box::new([0; 16]), lista: Box::new([0; 4]), props: Box::new([[0; 6]; 4]) };
            for (i, (nome, tipo, off)) in campos.iter().enumerate() {
                c.props[i][0] = *tipo as u64;
                c.props[i][1] = cname(nome);
                c.props[i][4] = *off as u64;
                c.lista[i] = c.props[i].as_ptr() as u64;
            }
            c.classe[0x10 / 8] = pai as u64;
            c.classe[0x28 / 8] = c.lista.as_ptr() as u64;
            c.classe[0x30 / 8] = ((campos.len() as u64) << 32) | 4;
            c
        }

        fn cls(&mut self) -> *mut c_void {
            self.classe.as_mut_ptr() as *mut c_void
        }
    }

    /// `Assign` dos tipos falsos (slot `+0x58` da vtable): copia 8 B.
    extern "C" fn assign_de_8(_tipo: *mut c_void, destino: *mut c_void, origem: *const c_void) {
        unsafe { (destino as *mut u64).write_unaligned((origem as *const u64).read_unaligned()) };
    }

    /// Tipo falso: `+0x00` aponta a vtable, que é o próprio array com o `Assign` em `+0x58`.
    fn tipo_falso() -> Box<[u64; 12]> {
        let mut t = Box::new([0u64; 12]);
        t[0x58 / 8] = assign_de_8 as *const () as usize as u64;
        let base = t.as_ptr() as u64;
        t[0] = base;
        t
    }

    // Destino com a classe filha (o controller pedido herda do antigo): os campos do pai entram pela cadeia, o de mesmo nome e outro tipo fica, e o que
    // só a origem tem não vai pra lugar nenhum.
    #[test]
    fn herdar_campos_copia_pelo_assign_so_nome_e_tipo_iguais() {
        let (int, texto) = (tipo_falso(), tipo_falso());
        let (int, texto): (*const [u64; 12], *const [u64; 12]) = (&*int, &*texto);
        let mut origem_cls = ClasseFalsa::nova(&[("widgetA", int, 0x40), ("contador", int, 0x48), ("rotulo", texto, 0x50), ("soNaOrigem", int, 0x58)], std::ptr::null_mut());
        let mut pai = ClasseFalsa::nova(&[("widgetA", int, 0x40), ("contador", int, 0x48)], std::ptr::null_mut());
        let mut filha = ClasseFalsa::nova(&[("rotulo", int, 0x50), ("extra", int, 0x60)], pai.cls());
        let mut origem = [0u64; 16];
        origem[0x40 / 8] = 11;
        origem[0x48 / 8] = 22;
        origem[0x50 / 8] = 33;
        origem[0x58 / 8] = 44;
        let mut destino = [0u64; 16];
        destino[0x50 / 8] = 7;
        let n = unsafe { herdar_campos(destino.as_mut_ptr() as *mut c_void, filha.cls(), origem.as_mut_ptr() as *mut c_void, origem_cls.cls()) };
        assert_eq!(n, 2, "widgetA e contador");
        assert_eq!((destino[0x40 / 8], destino[0x48 / 8], destino[0x50 / 8], destino[0x58 / 8], destino[0x60 / 8]), (11, 22, 7, 0, 0));
    }

    // O hook com a original falsa, pela entrada como o motor chama: spawn achado passa sem pedir de novo; `Item:` vazio refaz com o `Item`; nome sem a
    // forma ou com o item vazio fica vazio com 1 pedido só. Os nomes vêm do espelho (`intern`): o pool do motor não existe no teste. Sem ouvinte, nada
    // de evento; com o controller vazio, nada de RTTI; com a resolução recusada, a biblioteca falsa (fora da memória) não é lida. A trava dos testes de
    // callbacks segura o ouvinte desligado: o `atualizar_eventos_de_entidade` de outro teste o liga junto com o ouvinte de `InkWidget/Spawn`.
    #[test]
    fn hook_refaz_o_spawn_vazio_pelo_item_do_nome() {
        let _serie = TESTES_DE_CALLBACKS_EM_SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let ligado_antes = crate::interface::WIDGET_SPAWN_ARMADO.swap(false, Ordering::Relaxed);
        let externas_antes = EXTERNAS_OFF.swap(EXTERNAS_RECUSADO, Ordering::Relaxed);
        let (root, com_vazio, sem_forma, item_vazio, controller_ausente) = (
            cname("Root"),
            crate::cname::intern("Root:"),
            crate::cname::intern("TesteSemForma"),
            crate::cname::intern(":TesteController"),
            crate::cname::intern("Root:EquipmentEx.WardrobeScreenController"),
        );
        let lib = 0x7e57_6000_0000u64;
        let antes = (publicar(&ORIG_SPAWN_FROM_LOCAL, local_falso_tramp), publicar(&ORIG_SPAWN_FROM_EXTERNAL, externo_falso_tramp));
        let lidos = unsafe {
            [
                pelo_hook(spawn_local_tramp, [lib, root, 0, 0]),
                pelo_hook(spawn_local_tramp, [lib, com_vazio, 0, 0]),
                pelo_hook(spawn_local_tramp, [lib, sem_forma, 0, 0]),
                pelo_hook(spawn_local_tramp, [lib, item_vazio, 0, 0]),
                pelo_hook(spawn_externo_tramp, [lib, 0x1234, root, 0]),
                pelo_hook(spawn_externo_tramp, [lib, 0x1234, com_vazio, 0]),
                pelo_hook(spawn_externo_tramp, [lib, 0x1234, sem_forma, 0]),
                pelo_hook(spawn_local_tramp, [lib, controller_ausente, 0, 0]),
                pelo_hook(spawn_externo_tramp, [lib, 0x1234, controller_ausente, 0]),
            ]
        };
        ORIG_SPAWN_FROM_LOCAL.store(antes.0, Ordering::Relaxed);
        ORIG_SPAWN_FROM_EXTERNAL.store(antes.1, Ordering::Relaxed);
        crate::interface::WIDGET_SPAWN_ARMADO.store(ligado_antes, Ordering::Relaxed);
        EXTERNAS_OFF.store(externas_antes, Ordering::Relaxed);
        let achado = [INSTANCIA_FALSA, 0];
        assert_eq!(lidos[0], (achado, vec![root]));
        assert_eq!(lidos[1], (achado, vec![com_vazio, root]));
        assert_eq!(lidos[2], ([0, 0], vec![sem_forma]));
        assert_eq!(lidos[3], ([0, 0], vec![item_vazio]));
        assert_eq!(lidos[4], (achado, vec![root]));
        assert_eq!(lidos[5], (achado, vec![com_vazio, root]));
        assert_eq!(lidos[6], ([0, 0], vec![sem_forma]));
        assert_eq!(lidos[7], ([0, 0], vec![controller_ausente, root]));
        assert_eq!(lidos[8], ([0, 0], vec![controller_ausente, root]));
        assert!(!DENTRO_DO_EXTERNO.with(|d| d.get()), "o externo devolve a marca");
    }

    // Fora da thread principal e sem script em execução nela, o hook só chama a original, nos dois: o `Item:` vazio fica vazio, sem o 2º pedido pelo
    // `Item`.
    #[test]
    fn fora_da_game_thread_o_hook_so_chama_a_original() {
        let _serie = TESTES_DE_CALLBACKS_EM_SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let ligado_antes = crate::interface::WIDGET_SPAWN_ARMADO.swap(false, Ordering::Relaxed);
        let externas_antes = EXTERNAS_OFF.swap(EXTERNAS_RECUSADO, Ordering::Relaxed);
        let com_vazio = crate::cname::intern("Root:");
        let lib = 0x7e57_6000_0000u64;
        let antes = (publicar(&ORIG_SPAWN_FROM_LOCAL, local_falso_tramp), publicar(&ORIG_SPAWN_FROM_EXTERNAL, externo_falso_tramp));
        GAME_THREAD_NO_TESTE.with(|g| g.set(false));
        let lidos = unsafe { [pelo_hook(spawn_local_tramp, [lib, com_vazio, 0, 0]), pelo_hook(spawn_externo_tramp, [lib, 0x1234, com_vazio, 0])] };
        GAME_THREAD_NO_TESTE.with(|g| g.set(true));
        ORIG_SPAWN_FROM_LOCAL.store(antes.0, Ordering::Relaxed);
        ORIG_SPAWN_FROM_EXTERNAL.store(antes.1, Ordering::Relaxed);
        crate::interface::WIDGET_SPAWN_ARMADO.store(ligado_antes, Ordering::Relaxed);
        EXTERNAS_OFF.store(externas_antes, Ordering::Relaxed);
        assert_eq!(lidos[0], ([0, 0], vec![com_vazio]));
        assert_eq!(lidos[1], ([0, 0], vec![com_vazio]));
    }

    // Fora da thread principal com script em execução nesta thread (o executor aberto, como num worker da gameplay), o hook refaz o `Item:` vazio
    // pelo `Item`, nos dois.
    #[test]
    fn fora_da_principal_com_script_em_execucao_o_hook_refaz() {
        let _serie = TESTES_DE_CALLBACKS_EM_SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let ligado_antes = crate::interface::WIDGET_SPAWN_ARMADO.swap(false, Ordering::Relaxed);
        let externas_antes = EXTERNAS_OFF.swap(EXTERNAS_RECUSADO, Ordering::Relaxed);
        let (root, com_vazio) = (cname("Root"), crate::cname::intern("Root:"));
        let lib = 0x7e57_6000_0000u64;
        let antes = (publicar(&ORIG_SPAWN_FROM_LOCAL, local_falso_tramp), publicar(&ORIG_SPAWN_FROM_EXTERNAL, externo_falso_tramp));
        GAME_THREAD_NO_TESTE.with(|g| g.set(false));
        let lidos = crate::inicio::boot::com_o_executor_aberto(|| unsafe {
            [pelo_hook(spawn_local_tramp, [lib, com_vazio, 0, 0]), pelo_hook(spawn_externo_tramp, [lib, 0x1234, com_vazio, 0])]
        });
        GAME_THREAD_NO_TESTE.with(|g| g.set(true));
        ORIG_SPAWN_FROM_LOCAL.store(antes.0, Ordering::Relaxed);
        ORIG_SPAWN_FROM_EXTERNAL.store(antes.1, Ordering::Relaxed);
        crate::interface::WIDGET_SPAWN_ARMADO.store(ligado_antes, Ordering::Relaxed);
        EXTERNAS_OFF.store(externas_antes, Ordering::Relaxed);
        assert_eq!(lidos[0], ([INSTANCIA_FALSA, 0], vec![com_vazio, root]));
        assert_eq!(lidos[1], ([INSTANCIA_FALSA, 0], vec![com_vazio, root]));
    }

    /// Offset do `externalLibraries` na biblioteca falsa.
    const EXTERNAS_FALSO: u64 = 0x48;

    /// Biblioteca falsa com o `externalLibraries` em [`EXTERNAS_FALSO`]: cabeçalho `{entradas, capacidade u32, tamanho u32}` apontando pra `entradas`.
    fn biblioteca_falsa(entradas: &mut [u64], capacidade: u32, tamanho: u32) -> Box<[u64; 16]> {
        let mut lib = Box::new([0u64; 16]);
        lib[EXTERNAS_FALSO as usize / 8] = entradas.as_mut_ptr() as u64;
        lib[EXTERNAS_FALSO as usize / 8 + 1] = capacidade as u64 | (tamanho as u64) << 32;
        lib
    }

    // A escolha do campo do `InjectController`: classe da família do `gameController` (ela mesma ou filha) vai pro `+0x48` do item; da família do
    // `logicController`, pro `+0x128` da raiz (`+0x38` do item), subindo mais de um pai; raiz nula ou classe de outra família não dão campo. As classes
    // falsas têm o pai em `+0x10`, que é o que o `class_is_kind_of` sobe.
    #[test]
    fn campo_do_controller_pela_familia_da_classe() {
        let mut game = ClasseFalsa::nova(&[], std::ptr::null_mut());
        let mut logica = ClasseFalsa::nova(&[], std::ptr::null_mut());
        let mut filha_game = ClasseFalsa::nova(&[], game.cls());
        let mut filha_logica = ClasseFalsa::nova(&[], logica.cls());
        let mut neta_logica = ClasseFalsa::nova(&[], filha_logica.cls());
        let mut outra = ClasseFalsa::nova(&[], std::ptr::null_mut());
        let mut raiz = Box::new([0u64; 0x140 / 8]);
        let mut item = [0u64; 16];
        item[ITEM_RAIZ / 8] = raiz.as_mut_ptr() as u64;
        let base = item.as_mut_ptr() as *mut u8;
        let (g, l) = (game.cls(), logica.cls());
        unsafe {
            let campo = |cls| campo_do_controller(destino_do_controller(cls, g, l)?, base);
            let no_item = Some(base.add(ITEM_CONTROLLER) as *mut u64);
            let na_raiz = Some((raiz.as_mut_ptr() as *mut u8).add(0x128) as *mut u64);
            assert_eq!(campo(filha_game.cls()), no_item);
            assert_eq!(campo(g), no_item, "a própria classe base");
            assert_eq!(campo(filha_logica.cls()), na_raiz);
            assert_eq!(campo(neta_logica.cls()), na_raiz, "sobe mais de um pai");
            assert_eq!(campo(outra.cls()), None, "outra família");
            (base.add(ITEM_RAIZ) as *mut u64).write_unaligned(0);
            assert_eq!(campo(filha_logica.cls()), None, "raiz nula");
            assert_eq!(campo(filha_game.cls()), no_item, "o gameController não depende da raiz");
        }
    }

    #[test]
    fn caminho_da_biblioteca_le_o_path_do_recurso() {
        let mut lib = [0u64; 8];
        lib[BIBLIOTECA_CAMINHO / 8] = 0xd6b2_a2bc_eeee_5160;
        unsafe {
            assert_eq!(caminho_da_biblioteca(std::ptr::null_mut()), 0, "nula");
            assert_eq!(caminho_da_biblioteca(0x10 as *mut c_void), 0, "ilegível");
            assert_eq!(caminho_da_biblioteca(lib.as_mut_ptr() as *mut c_void), 0xd6b2_a2bc_eeee_5160);
        }
    }

    #[test]
    fn layout_das_externas_so_aceita_referencias_com_caminho_e_token() {
        use rtti::ertti::{ARRAY, RESOURCE_ASYNC_REFERENCE, RESOURCE_REFERENCE, STATIC_ARRAY};
        let certo = |off| layout_das_externas(off, false, Some(ARRAY), Some(RESOURCE_REFERENCE), 0x18);
        assert_eq!(certo(0x50), Some(0x50));
        assert_eq!(certo(0x38), Some(0x38), "logo depois do CResource::path");
        assert_eq!(certo(0x30), None, "em cima do path");
        assert_eq!(certo(0x100), None);
        assert_eq!(layout_das_externas(0x50, true, Some(ARRAY), Some(RESOURCE_REFERENCE), 0x18), None, "no value holder");
        assert_eq!(layout_das_externas(0x50, false, Some(STATIC_ARRAY), Some(RESOURCE_REFERENCE), 0x18), None);
        assert_eq!(layout_das_externas(0x50, false, Some(ARRAY), Some(RESOURCE_ASYNC_REFERENCE), 0x08), None, "raRef: só o caminho, sem token");
        assert_eq!(layout_das_externas(0x50, false, Some(ARRAY), Some(RESOURCE_REFERENCE), 0x10), None, "outro tamanho");
        assert_eq!(layout_das_externas(0x50, false, None, None, 0), None, "RTTI sem resposta");
    }

    #[test]
    fn consulta_de_bibliotecas_tenta_de_novo_com_metadados_incompletos() {
        let cache = AtomicU64::new(0);
        assert_eq!(offset_externo_cacheado(&cache, || None), None);
        assert_eq!(cache.load(Ordering::Relaxed), 0);
        assert_eq!(offset_externo_cacheado(&cache, || Some(Some(0x50))), Some(0x50));
        assert_eq!(offset_externo_cacheado(&cache, || panic!("offset já conhecido")), Some(0x50));

        let incompativel = AtomicU64::new(0);
        assert_eq!(offset_externo_cacheado(&incompativel, || Some(None)), None);
        assert_eq!(incompativel.load(Ordering::Relaxed), EXTERNAS_RECUSADO);
        assert_eq!(offset_externo_cacheado(&incompativel, || panic!("layout já recusado")), None);
    }

    #[test]
    fn carrega_externa_ausente_ou_declarada_sem_token_pronto() {
        let (a, b, c) = (0xaaaa_u64, 0xbbbb_u64, 0xcccc_u64);
        let mut pronto = [0u64; 12];
        pronto[0x28 / 8] = 1;
        pronto[0x58 / 8] = 1;
        let pronto_ptr = pronto.as_ptr() as u64;
        let mut pendente = [0u64; 12];
        pendente[0x28 / 8] = 1;
        let mut falhou = pronto;
        falhou[0x58 / 8] |= 1u64 << 32;
        let mut sem_recurso = pronto;
        sem_recurso[0x28 / 8] = 0;
        let esperar = |token, prazo| unsafe { esperar_dependencia(token, prazo) };
        assert_eq!(esperar(pronto_ptr, Duration::ZERO), Some(1));
        assert_eq!(esperar(pendente.as_ptr() as u64, Duration::ZERO), None);
        assert_eq!(esperar(pendente.as_ptr() as u64, Duration::from_millis(2)), None);
        assert_eq!(esperar(falhou.as_ptr() as u64, Duration::ZERO), None);
        assert_eq!(esperar(sem_recurso.as_ptr() as u64, Duration::ZERO), None);
        let mut entradas = [a, pronto_ptr, 2, b, pronto_ptr, 4, 0, 0, 0, 0, 0, 0];
        let mut lib = biblioteca_falsa(&mut entradas, 4, 2);
        let off = EXTERNAS_FALSO as usize;
        let consulta = |lib: &mut [u64], caminho| unsafe { precisa_carregar_externa(lib.as_mut_ptr().cast(), off, caminho) };
        assert_eq!(consulta(&mut lib[..], a), Some(false));
        assert_eq!(consulta(&mut lib[..], b), Some(false));
        assert_eq!(consulta(&mut lib[..], c), Some(true));
        assert_eq!(lib[off / 8 + 1], 4 | 2 << 32);
        assert_eq!(entradas[6..9], [0; 3]);

        for token in [0, 1, pendente.as_ptr() as u64, falhou.as_ptr() as u64, sem_recurso.as_ptr() as u64] {
            let mut incompletas = [b, token, 0, b, pronto_ptr, 2];
            let mut lib = biblioteca_falsa(&mut incompletas, 2, 1);
            assert_eq!(consulta(&mut lib[..], b), Some(true));
            lib[off / 8 + 1] = 2 | 2 << 32;
            assert_eq!(consulta(&mut lib[..], b), Some(false), "a entrada posterior já está pronta");
        }

        lib[BIBLIOTECA_CAMINHO / 8] = c;
        assert_eq!(consulta(&mut lib[..], c), Some(false));
        lib[off / 8 + 1] = 1 | 2 << 32;
        assert_eq!(consulta(&mut lib[..], a), None);
        lib[off / 8] = 0x1000;
        lib[off / 8 + 1] = 4 | 2 << 32;
        assert_eq!(consulta(&mut lib[..], a), None);
        lib[off / 8] = 0;
        lib[off / 8 + 1] = 0;
        assert_eq!(consulta(&mut lib[..], a), Some(true));

        let mut entradas = [0; 17 * EXTERNA_PASSO / 8];
        entradas[16 * EXTERNA_PASSO / 8] = b;
        entradas[16 * EXTERNA_PASSO / 8 + 1] = pronto_ptr;
        let mut lib = biblioteca_falsa(&mut entradas, 17, 17);
        assert_eq!(consulta(&mut lib[..], b), Some(false));
        assert_eq!(consulta(&mut lib[..], a), Some(true));
    }

    // O `SpawnFromExternal` pela entrada hookada com a biblioteca externa já na lista de quem chama (o caso de todo spawn vanilla) e com caminho 0, as
    // duas com a lista cheia: a lista não muda e a original recebe o pedido uma vez.
    #[test]
    fn hook_externo_nao_mexe_na_lista_que_ja_tem_a_dependencia() {
        let _serie = TESTES_DE_CALLBACKS_EM_SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let ligado_antes = crate::interface::WIDGET_SPAWN_ARMADO.swap(false, Ordering::Relaxed);
        let externas_antes = EXTERNAS_OFF.swap(EXTERNAS_FALSO, Ordering::Relaxed);
        let (caminho, root) = (0xbbbb_u64, cname("Root"));
        let mut pronto = [0u64; 12];
        pronto[0x28 / 8] = 1;
        pronto[0x58 / 8] = 1;
        let pronto_ptr = pronto.as_ptr() as u64;
        let mut entradas = [0xaaaa_u64, 1, 2, caminho, pronto_ptr, 4];
        let mut lib = biblioteca_falsa(&mut entradas, 2, 2);
        let lib_ptr = lib.as_mut_ptr() as u64;
        let antes = publicar(&ORIG_SPAWN_FROM_EXTERNAL, externo_falso_tramp);
        let local = publicar(&ORIG_SPAWN_FROM_LOCAL, local_falso_tramp);
        let busca = publicar(&ORIG_BUSCAR_EXTERNA, busca_vazia);
        let lidos = unsafe { [pelo_hook(spawn_externo_tramp, [lib_ptr, caminho, root, 0]), pelo_hook(spawn_externo_tramp, [lib_ptr, 0, root, 0])] };
        ORIG_BUSCAR_EXTERNA.store(busca, Ordering::Relaxed);
        ORIG_SPAWN_FROM_LOCAL.store(local, Ordering::Relaxed);
        ORIG_SPAWN_FROM_EXTERNAL.store(antes, Ordering::Relaxed);
        EXTERNAS_OFF.store(externas_antes, Ordering::Relaxed);
        crate::interface::WIDGET_SPAWN_ARMADO.store(ligado_antes, Ordering::Relaxed);
        for lido in lidos {
            assert_eq!(lido, ([INSTANCIA_FALSA, 0], vec![root]));
        }
        assert_eq!(lib[EXTERNAS_FALSO as usize / 8 + 1], 2 | 2 << 32, "capacidade e tamanho intactos");
        assert_eq!(entradas, [0xaaaa, 1, 2, caminho, pronto_ptr, 4]);
    }

    // A chave do `BwmsToggleWidgetSpawnEvent` e o ouvinte são atômicos separados, e o registro de qualquer evento regrava só o do ouvinte: a chave
    // nasce ligada, desligada segura o despacho com ouvinte e não volta sozinha no registro de outro evento, e ligada sem ouvinte não despacha.
    #[test]
    fn chave_do_toggle_sobrevive_ao_registro_de_outro_evento() {
        use crate::tipos_do_motor::{atualizar_eventos_de_entidade, CALLBACKS};
        let _serie = TESTES_DE_CALLBACKS_EM_SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let (armado_antes, chave_antes) =
            (crate::interface::WIDGET_SPAWN_ARMADO.load(Ordering::Relaxed), crate::interface::WIDGET_SPAWN_EVENT_ENABLED.load(Ordering::Relaxed));
        let (alvo, outro) = (0x7e57_0013_0000usize, 0x7e57_0014_0000usize);
        let ouvinte = |evento: &str, quem: usize, entra: bool| {
            if let Ok(mut c) = CALLBACKS.lock() {
                if entra {
                    c.push((cname(evento), quem, 1, 0));
                } else {
                    c.retain(|e| e.1 != quem);
                }
            }
            atualizar_eventos_de_entidade();
        };
        let chave = |v: bool| crate::interface::WIDGET_SPAWN_EVENT_ENABLED.store(v, Ordering::Relaxed);
        let estado = || (evento_ligado(), crate::interface::WIDGET_SPAWN_EVENT_ENABLED.load(Ordering::Relaxed));
        ouvinte("InkWidget/Spawn", alvo, true);
        let com_ouvinte = estado();
        chave(false);
        ouvinte("Entity/Assemble", outro, true);
        let desligada_e_outro_registro = estado();
        chave(true);
        let religada = estado();
        ouvinte("InkWidget/Spawn", alvo, false);
        let sem_ouvinte = estado();
        ouvinte("Entity/Assemble", outro, false);
        let sem_ouvinte_e_outra_remocao = estado();
        crate::interface::WIDGET_SPAWN_ARMADO.store(armado_antes, Ordering::Relaxed);
        chave(chave_antes);
        assert!(chave_antes, "a chave nasce ligada");
        assert_eq!(com_ouvinte, (true, true), "o registro sozinho liga");
        assert_eq!(desligada_e_outro_registro, (false, false));
        assert_eq!(religada, (true, true));
        assert_eq!(sem_ouvinte, (false, true));
        assert_eq!(sem_ouvinte_e_outra_remocao, (false, true));
    }

    fn bloco_do_pedido() -> [AtomicU32; 2] {
        [AtomicU32::new(1), AtomicU32::new(1)]
    }

    #[test]
    fn biblioteca_do_proxy_dura_ate_a_ultima_raiz_e_pode_reabrir() {
        let tabela = BibliotecasDasRaizes::nova();
        let (pai, recurso, a, b) = (bloco_do_pedido(), bloco_do_pedido(), bloco_do_pedido(), bloco_do_pedido());
        let origem = [101, pai.as_ptr() as u64];
        let biblioteca = [202, recurso.as_ptr() as u64];
        let primeira = [303, a.as_ptr() as u64];
        let segunda = [404, b.as_ptr() as u64];
        let caminho = 0xce44_de04_cd13_68a9;
        let mut saida = [0, 0];
        unsafe {
            assert!(!tabela.consultar(origem[0], caminho, &mut saida));
            assert!(!tabela.registrar(origem, caminho, [0, 0], biblioteca));
            assert!(!tabela.registrar(origem, caminho, primeira, [biblioteca[0], 0]));
            assert!(tabela.registrar(origem, caminho, primeira, biblioteca));
            assert!(tabela.registrar(origem, caminho, segunda, biblioteca));
            assert_eq!(a[0].load(Ordering::SeqCst), 1, "a tela continua livre para fechar");
            assert_eq!(recurso[0].load(Ordering::SeqCst), 3);
            assert!(!tabela.consultar(999, caminho, &mut saida));
            assert!(!tabela.consultar(origem[0], 0xba4b_0984_4b3f_c584, &mut saida));
            assert!(tabela.consultar(origem[0], caminho, &mut saida));
            assert_eq!(saida, biblioteca);
            assert_eq!(recurso[0].load(Ordering::SeqCst), 4, "o motor recebe uma cópia forte");
            soltar_handle(&mut saida);
            b[0].store(0, Ordering::SeqCst);
            tabela.retirar_expiradas();
            assert_eq!(recurso[0].load(Ordering::SeqCst), 2);
            assert!(tabela.consultar(origem[0], caminho, &mut saida));
            soltar_handle(&mut saida);
            a[0].store(0, Ordering::SeqCst);
            assert!(!tabela.consultar(origem[0], caminho, &mut saida), "sem devolver a tela encerrada entre ticks");
            tabela.retirar_expiradas();
            assert_eq!(recurso[0].load(Ordering::SeqCst), 1);
            assert!(!tabela.ativa.load(Ordering::Acquire));
            let nova = bloco_do_pedido();
            assert!(tabela.registrar(origem, caminho, [303, nova.as_ptr() as u64], biblioteca));
            assert!(tabela.consultar(origem[0], caminho, &mut saida));
            soltar_handle(&mut saida);
            pai[0].store(0, Ordering::SeqCst);
            assert!(!tabela.consultar(origem[0], caminho, &mut saida), "origem reutilizada");
            assert_eq!(recurso[0].load(Ordering::SeqCst), 2, "a raiz ainda usa o proxy");
            nova[0].store(0, Ordering::SeqCst);
            tabela.retirar_expiradas();
            assert_eq!(recurso[0].load(Ordering::SeqCst), 1);
        }
    }

    #[test]
    fn segunda_consulta_por_x8_preserva_a_biblioteca_nativa() {
        #[unsafe(naked)]
        unsafe extern "C" fn buscar_nativa() {
            core::arch::naked_asm!("stp x0, x1, [x8]", "ret");
        }
        let _serie = TESTES_DE_CALLBACKS_EM_SERIE.lock().unwrap_or_else(PoisonError::into_inner);
        let (pai, raiz, recurso) = (bloco_do_pedido(), bloco_do_pedido(), bloco_do_pedido());
        let origem = [33, pai.as_ptr() as u64];
        let biblioteca = [55, recurso.as_ptr() as u64];
        let caminho = 0xba4b_0984_4b3f_c584;
        let consultar = || unsafe {
            let mut h = [0xdeadu64; 2];
            sret_chamar(buscar_externa_tramp as *mut c_void, [origem[0], caminho, 0, 0], h.as_mut_ptr().cast());
            h
        };
        // Layout observado no motor, independente das constantes que a ponte usa para ler.
        let mut instancia = [0u64; 10];
        instancia[7..9].copy_from_slice(&[44, raiz.as_ptr() as u64]);
        let bloco_token = bloco_do_pedido();
        let mut carga = [0u64; 12];
        carga[5..7].copy_from_slice(&biblioteca);
        let token = [carga.as_ptr() as u64, bloco_token.as_ptr() as u64];
        let vincular = |lib| unsafe { vincular_biblioteca(origem, caminho, instancia.as_ptr() as u64, lib, token) };
        let antes = publicar(&ORIG_BUSCAR_EXTERNA, busca_vazia);
        let sem_spawn = consultar();
        let divergente = vincular(999);
        let registrou = vincular(biblioteca[0]);
        let mut completada = consultar();
        publicar(&ORIG_BUSCAR_EXTERNA, buscar_nativa);
        let nativa = consultar();
        raiz[0].store(0, Ordering::SeqCst);
        BIBLIOTECAS_DAS_RAIZES.retirar_expiradas();
        ORIG_BUSCAR_EXTERNA.store(antes, Ordering::Release);
        assert!(!divergente);
        assert!(registrou);
        assert_eq!(bloco_token[0].load(Ordering::SeqCst), 1);
        assert_eq!(sem_spawn, [0, 0]);
        assert_eq!(nativa, [origem[0], caminho]);
        assert_eq!(completada, biblioteca);
        assert_eq!(recurso[0].load(Ordering::SeqCst), 2);
        unsafe { soltar_handle(&mut completada) };
        assert_eq!(recurso[0].load(Ordering::SeqCst), 1);
    }

    fn pedido_simulado(pedido: &[u64], bloco: &[AtomicU32; 2]) -> [u64; 2] {
        [pedido.as_ptr() as u64, bloco.as_ptr() as u64]
    }

    fn callable_do_pedido(pedido: [u64; 2]) -> [u64; 4] {
        [0, 0, pedido[0], pedido[1]]
    }

    #[test]
    fn le_o_callable_em_linha_ou_externo_so_com_a_entrega_do_jogo() {
        let pedido = [0u64; 12];
        let bloco = bloco_do_pedido();
        let id = pedido_simulado(&pedido, &bloco);
        let callable = callable_do_pedido(id);
        let entrega = entrega_falsa as *const () as usize as u64;
        let ops = [entrega];
        let em_linha = [0, 0, id[0], id[1], ops.as_ptr() as u64, 0, 0];
        let externo = [callable.as_ptr() as u64, 0, 0, 0, ops.as_ptr() as u64, 0, 1];
        let ler = |info: &[u64; 7], destino| unsafe {
            pedido_do_info(info.as_ptr().cast_mut().cast(), destino)
        };
        assert_eq!(ler(&em_linha, entrega), Some(id));
        assert_eq!(ler(&externo, entrega), Some(id));
        assert_eq!(ler(&externo, entrega + 4), None);
    }

    #[test]
    fn controllers_da_entrega_soltam_pedidos_expirados() {
        let pedido = [0; 12];
        let bloco = bloco_do_pedido();
        let identidade = pedido_simulado(&pedido, &bloco);
        let tabela = ControllersDaEntrega::nova();
        assert!(unsafe { tabela.registrar(identidade, 1, 0x10) });
        assert!(!unsafe { tabela.registrar(identidade, 1, 0x99) });
        assert_eq!(bloco[1].load(Ordering::Relaxed), 2);
        tabela.retirar_expirados();
        assert!(!tabela.vazia());
        bloco[0].store(0, Ordering::Relaxed);
        tabela.retirar_expirados();
        assert!(tabela.vazia());
        assert!(tabela.retirar(identidade, 1).is_none());
    }

    #[test]
    fn pedido_com_mesmo_nome_que_nao_passou_pelo_fallback_nao_herda_controller() {
        let nome = cname("Root:TesteControllerPorPedido");
        let mut pedido_a = [0u64; 12];
        let mut pedido_b = [0u64; 12];
        pedido_a[PEDIDO_NOME / 8] = nome;
        pedido_b[PEDIDO_NOME / 8] = nome;
        let bloco_a = bloco_do_pedido();
        let bloco_b = bloco_do_pedido();
        let identidade_a = pedido_simulado(&pedido_a, &bloco_a);
        let entrega_a = callable_do_pedido(identidade_a);
        let entrega_b = callable_do_pedido(pedido_simulado(&pedido_b, &bloco_b));
        let instancia = [INSTANCIA_FALSA, 0];
        let tabela = ControllersDaEntrega::nova();
        let trocar = |entrega: &[u64; 4]| unsafe { troca_da_entrega(entrega.as_ptr().cast(), &instancia, &tabela) };

        assert!(unsafe { tabela.registrar(identidade_a, nome, 0xbeef) });
        assert_eq!(trocar(&entrega_b), None);
        assert_eq!(trocar(&entrega_a), Some((INSTANCIA_FALSA as *mut u8, nome, 0xbeef)));
        assert_eq!(trocar(&entrega_a), None);
        assert!(tabela.vazia());
    }

    #[test]
    fn entrega_resolve_mais_de_256_widgets_validos() {
        let pedidos: Vec<_> = (1..=320).map(|nome| {
            let mut dados = [0; 12];
            dados[PEDIDO_NOME / 8] = nome;
            (dados, bloco_do_pedido())
        }).collect();
        let tabela = ControllersDaEntrega::nova();
        std::thread::scope(|threads| {
            for grupo in pedidos.chunks(80) {
                let tabela = &tabela;
                threads.spawn(move || {
                    for (pedido, bloco) in grupo {
                        let nome = pedido[PEDIDO_NOME / 8];
                        assert!(unsafe { tabela.registrar(pedido_simulado(pedido, bloco), nome, nome + 320) });
                    }
                });
            }
        });
        let instancia = [0x7e57_8000_0000u64, 0x7e57_9000_0000];
        for (pedido, bloco) in &pedidos {
            let nome = pedido[PEDIDO_NOME / 8];
            let entrega = callable_do_pedido(pedido_simulado(pedido, bloco));
            let recebido = unsafe { troca_da_entrega(entrega.as_ptr().cast(), &instancia, &tabela) };
            assert_eq!(recebido, Some((instancia[0] as *mut u8, nome, nome + 320)));
        }
        assert!(tabela.vazia());
    }

    /// `(caminho, item, flag, nome inteiro já na tabela da entrega)` que a original falsa do assíncrono recebeu, na ordem.
    static PEDIDOS_ASSINCRONOS: Mutex<Vec<(u64, u64, u64, bool)>> = Mutex::new(Vec::new());
    const NOME_ASSINCRONO: &str = "Root:TesteControllerAssincrono";

    /// Original falsa dos dois `AsyncSpawnFrom*`: a biblioteca contém os itens base, sem o sufixo do controller.
    fn assincrono_falso(info: *mut c_void, caminho: u64, item: u64, flag: u64) -> u32 {
        let pedido = unsafe { pedido_do_info(info, entrega_falsa as *const () as usize as u64) };
        let resultado = u32::from(item == cname("Root") || item == cname("OutfitListEntry"));
        let na_tabela = !CONTROLLERS_DA_ENTREGA.vazia();
        PEDIDOS_ASSINCRONOS.lock().unwrap_or_else(|e| e.into_inner()).push((caminho, item, flag, na_tabela));
        if let Some(pedido) = pedido.filter(|_| resultado == 1) {
            CONTROLLERS_DA_ENTREGA.retirar(pedido, cname(NOME_ASSINCRONO));
        }
        resultado
    }

    unsafe extern "C" fn async_local_falso(_lib: *mut c_void, info: *mut c_void, item: u64, flag: u64) -> u32 {
        assincrono_falso(info, 0, item, flag)
    }

    unsafe extern "C" fn async_externo_falso(_lib: *mut c_void, info: *mut c_void, caminho: u64, item: u64, flag: u64) -> u32 {
        assincrono_falso(info, caminho, item, flag)
    }

    // O assíncrono pela entrada: o achado pelo nome inteiro passa com 1 pedido; sem o hook da entrega, `Item:Controller` sem item fica com o 0 da
    // original (refeito, nasceria com o controller do pacote); com ele, refaz pelo `Item` com o nome inteiro já na tabela da entrega no 2º pedido (a
    // entrega roda dentro dele); `Item:` refaz sem pôr nome; nome sem a forma e `:Controller` ficam com o 0. Caminho e flag passam inteiros. Com a
    // resolução recusada, a biblioteca falsa (fora da memória) não é lida. Nomes do espelho (`intern`): o pool do motor não existe no teste.
    #[test]
    fn hook_assincrono_refaz_pelo_item_e_guarda_o_nome() {
        let _serie = TESTES_DE_CALLBACKS_EM_SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let externas_antes = EXTERNAS_OFF.swap(EXTERNAS_RECUSADO, Ordering::Relaxed);
        let root = cname("Root");
        let (com_controller, vazio, sem_forma, item_vazio) = (
            crate::cname::intern(NOME_ASSINCRONO),
            crate::cname::intern("Root:"),
            crate::cname::intern("TesteSemFormaAssincrono"),
            crate::cname::intern(":TesteControllerAssincrono"),
        );
        let lib = 0x7e57_6000_0000usize as *mut c_void;
        let pedido = [0u64; 12];
        let bloco = bloco_do_pedido();
        let callable = callable_do_pedido(pedido_simulado(&pedido, &bloco));
        let ops = [entrega_falsa as *const () as usize as u64];
        let mut info_falso = [callable[0], callable[1], callable[2], callable[3], ops.as_ptr() as u64, 0, 0];
        let info = info_falso.as_mut_ptr().cast();
        let antes = (
            ORIG_ASYNC_SPAWN_FROM_LOCAL.swap(async_local_falso as *const () as usize as u64, Ordering::Relaxed),
            ORIG_ASYNC_SPAWN_FROM_EXTERNAL.swap(async_externo_falso as *const () as usize as u64, Ordering::Relaxed),
        );
        let pelo = |f: &dyn Fn() -> u32| {
            PEDIDOS_ASSINCRONOS.lock().unwrap_or_else(|e| e.into_inner()).clear();
            let r = f();
            (r, PEDIDOS_ASSINCRONOS.lock().unwrap_or_else(|e| e.into_inner()).clone())
        };
        let entrega_antes = ORIG_ENTREGA_DO_SPAWN_ASSINCRONO.swap(0, Ordering::Relaxed);
        let sem_entrega = unsafe {
            [pelo(&|| async_spawn_local(lib, info, com_controller, 0x5a)), pelo(&|| async_spawn_externo(lib, info, 0x1234, com_controller, 0x5a))]
        };
        ORIG_ENTREGA_DO_SPAWN_ASSINCRONO.store(entrega_falsa as *const () as usize as u64, Ordering::Relaxed);
        let ausente = crate::cname::intern("OutfitListEntry:EquipmentEx.OutfitListEntryController");
        let sem_controller = unsafe {
            [pelo(&|| async_spawn_local(lib, info, ausente, 0x5a)), pelo(&|| async_spawn_externo(lib, info, 0x1234, ausente, 0x5a))]
        };
        CONTROLLER_PRESENTE_NO_TESTE.with(|c| c.set(Some(cname("TesteControllerAssincrono"))));
        let falhou = crate::cname::intern("NaoExiste:TesteControllerAssincrono");
        let rejeitado = unsafe { pelo(&|| async_spawn_local(lib, info, falhou, 0x5a)) };
        let limpou_recusa = CONTROLLERS_DA_ENTREGA.vazia();
        let lidos = unsafe {
            [
                pelo(&|| async_spawn_local(lib, info, root, 0x5a)),
                pelo(&|| async_spawn_local(lib, info, vazio, 0x5a)),
                pelo(&|| async_spawn_local(lib, info, sem_forma, 0x5a)),
                pelo(&|| async_spawn_local(lib, info, item_vazio, 0x5a)),
                pelo(&|| async_spawn_externo(lib, info, 0x1234, com_controller, 0x5a)),
                pelo(&|| async_spawn_local(lib, info, com_controller, 0x5a)),
                pelo(&|| async_spawn_externo(lib, info, 0x1234, sem_forma, 0x5a)),
                pelo(&|| async_spawn_externo_com(lib, info, 0x1234, root, 0x5a, || Some(async_spawn_local(lib, info, root, 0x5a)))),
                pelo(&|| async_spawn_externo_com(lib, info, 0x1234, root, 0x5a, || Some(0))),
            ]
        };
        CONTROLLER_PRESENTE_NO_TESTE.with(|c| c.set(None));
        ORIG_ASYNC_SPAWN_FROM_LOCAL.store(antes.0, Ordering::Relaxed);
        ORIG_ASYNC_SPAWN_FROM_EXTERNAL.store(antes.1, Ordering::Relaxed);
        ORIG_ENTREGA_DO_SPAWN_ASSINCRONO.store(entrega_antes, Ordering::Relaxed);
        EXTERNAS_OFF.store(externas_antes, Ordering::Relaxed);
        assert_eq!(sem_entrega[0], (0, vec![(0, com_controller, 0x5a, false)]), "sem o hook da entrega: não refaz");
        assert_eq!(sem_entrega[1], (0, vec![(0x1234, com_controller, 0x5a, false)]));
        assert_eq!(sem_controller[0], (0, vec![(0, ausente, 0x5a, false)]));
        assert_eq!(sem_controller[1], (0, vec![(0x1234, ausente, 0x5a, false)]));
        assert_eq!(rejeitado, (0, vec![(0, falhou, 0x5a, false), (0, cname("NaoExiste"), 0x5a, true)]));
        assert!(limpou_recusa);
        assert!(CONTROLLERS_DA_ENTREGA.vazia(), "pedido encerrado não fica na fila");
        assert_eq!(lidos[0], (1, vec![(0, root, 0x5a, false)]));
        assert_eq!(lidos[1], (1, vec![(0, vazio, 0x5a, false), (0, root, 0x5a, false)]), "controller vazio: refaz sem pôr nome");
        assert_eq!(lidos[2], (0, vec![(0, sem_forma, 0x5a, false)]));
        assert_eq!(lidos[3], (0, vec![(0, item_vazio, 0x5a, false)]));
        assert_eq!(lidos[4], (1, vec![(0x1234, com_controller, 0x5a, false), (0x1234, root, 0x5a, true)]), "o nome entra antes do 2º pedido");
        assert_eq!(lidos[5], (1, vec![(0, com_controller, 0x5a, false), (0, root, 0x5a, true)]));
        assert_eq!(lidos[6], (0, vec![(0x1234, sem_forma, 0x5a, false)]));
        assert_eq!(lidos[7], (1, vec![(0, root, 0x5a, false)]), "biblioteca externa resolvida usa só o caminho local");
        assert_eq!(lidos[8], (0, vec![]), "a falta do item na externa resolvida não repete o pedido na biblioteca original");
    }

    #[test]
    fn entrega_troca_so_o_pedido_que_a_indicou() {
        let (nome, outro) = (0xaaaa_u64, 0xbbbb_u64);
        let mut pedido = [0u64; 12];
        let bloco = bloco_do_pedido();
        let mut entrega = callable_do_pedido(pedido_simulado(&pedido, &bloco));
        let t = ControllersDaEntrega::nova();
        let inst = [0x7e57_8000_0000u64, 0x7e57_9000_0000];
        let e = entrega.as_mut_ptr().cast::<u8>();
        unsafe {
            assert!(t.registrar(pedido_simulado(&pedido, &bloco), nome, 0xc0c0));
            pedido[PEDIDO_NOME / 8] = outro;
            assert_eq!(troca_da_entrega(e, &inst, &t), None, "nome diferente no mesmo pedido");
            assert_eq!(troca_da_entrega(std::ptr::null(), &inst, &t), None);
            e.add(ENTREGA_PEDIDO).cast::<u64>().write(0);
            assert_eq!(troca_da_entrega(e, &inst, &t), None, "pedido nulo");
            e.add(ENTREGA_PEDIDO).cast::<u64>().write(pedido.as_ptr() as u64);
            pedido[PEDIDO_NOME / 8] = nome;
            assert_eq!(troca_da_entrega(e, &[0, 0], &t), None, "instância nula");
            assert!(t.vazia(), "a entrega encerra o registro mesmo sem instância");
        }
    }

    /// `(callable, instância)` que a entrega falsa recebeu.
    static ENTREGAS: Mutex<Vec<(u64, [u64; 2])>> = Mutex::new(Vec::new());

    pub(super) unsafe extern "C" fn entrega_falsa(entrega: *mut c_void, instancia: *mut [u64; 2]) {
        ENTREGAS.lock().unwrap_or_else(|e| e.into_inner()).push((entrega as u64, *instancia));
    }

    // A entrega pela entrada, com a tabela global não vazia e o nome do pedido fora dela (todo spawn do jogo depois que um mod pediu
    // `Item:Controller`): a original recebe os mesmos argumentos, uma vez, e a instância não muda.
    #[test]
    fn entrega_com_o_nome_fora_da_tabela_so_chama_a_original() {
        let _serie = TESTES_DE_CALLBACKS_EM_SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let outro_pedido = [0; 12];
        let outro_bloco = bloco_do_pedido();
        let id = pedido_simulado(&outro_pedido, &outro_bloco);
        let outro_nome = cname("TesteEntregaNaTabela:Controller");
        assert!(unsafe { CONTROLLERS_DA_ENTREGA.registrar(id, outro_nome, cname("Controller")) });
        let mut pedido = [0u64; 12];
        pedido[PEDIDO_NOME / 8] = cname("TesteEntregaForaDaTabela:Controller");
        let mut entrega = [0u64; 5];
        entrega[ENTREGA_PEDIDO / 8] = pedido.as_mut_ptr() as u64;
        let mut inst = [0x7e57_8000_0000u64, 0x7e57_9000_0000];
        let antes = ORIG_ENTREGA_DO_SPAWN_ASSINCRONO.swap(entrega_falsa as *const () as usize as u64, Ordering::Relaxed);
        ENTREGAS.lock().unwrap_or_else(|e| e.into_inner()).clear();
        unsafe { antes_da_entrega(entrega.as_mut_ptr() as *mut c_void, &mut inst) };
        ORIG_ENTREGA_DO_SPAWN_ASSINCRONO.store(antes, Ordering::Relaxed);
        assert!(CONTROLLERS_DA_ENTREGA.retirar(id, outro_nome).is_some());
        assert_eq!(*ENTREGAS.lock().unwrap_or_else(|e| e.into_inner()), vec![(entrega.as_ptr() as u64, [0x7e57_8000_0000, 0x7e57_9000_0000])]);
        assert_eq!(inst, [0x7e57_8000_0000, 0x7e57_9000_0000]);
    }

    /// O que os hooks do assíncrono somam a cada spawn achado pelo nome (o caso de todo spawn do jogo) e o que a entrega soma sem troca, com a tabela
    /// vazia e com 8 nomes (o nome do pedido fora dela): ns por chamada pelo hook menos a original falsa chamada direto. No `AsyncSpawnFromExternal`, a
    /// biblioteca externa na 4ª de 4 referências. Mediana de 5 rodadas de 10M. Microbenchmark offline: fica
    /// de fora o salto do patch e o trampolim com o prólogo relocado. `cargo test --release --lib -- --ignored custo_do_assincrono_por_spawn --nocapture`.
    #[test]
    #[ignore]
    fn custo_do_assincrono_por_spawn() {
        let _serie = TESTES_DE_CALLBACKS_EM_SERIE.lock().unwrap_or_else(|e| e.into_inner());
        const CHAMADAS: usize = 10_000_000;
        unsafe extern "C" fn achado_local(_lib: *mut c_void, _info: *mut c_void, _item: u64, _flag: u64) -> u32 {
            1
        }
        unsafe extern "C" fn achado_externo(_lib: *mut c_void, _info: *mut c_void, _caminho: u64, _item: u64, _flag: u64) -> u32 {
            1
        }
        unsafe extern "C" fn entrega_vazia(_entrega: *mut c_void, _instancia: *mut [u64; 2]) {}
        let caminho = 0xdddd_u64;
        let mut entradas = [0xaaaa_u64, 0, 0, 0xbbbb, 0, 0, 0xcccc, 0, 0, caminho, 0, 0];
        let mut lib = biblioteca_falsa(&mut entradas, 4, 4);
        let lib_ptr = lib.as_mut_ptr() as *mut c_void;
        let mut pedido = [0u64; 12];
        pedido[PEDIDO_NOME / 8] = cname("TesteCustoForaDaTabela:Controller");
        let mut callable = [0u64; 5];
        callable[ENTREGA_PEDIDO / 8] = pedido.as_mut_ptr() as u64;
        let callable_ptr = callable.as_mut_ptr() as *mut c_void;
        let antes = (
            ORIG_ASYNC_SPAWN_FROM_LOCAL.swap(achado_local as *const () as usize as u64, Ordering::Relaxed),
            ORIG_ASYNC_SPAWN_FROM_EXTERNAL.swap(achado_externo as *const () as usize as u64, Ordering::Relaxed),
            ORIG_ENTREGA_DO_SPAWN_ASSINCRONO.swap(entrega_vazia as *const () as usize as u64, Ordering::Relaxed),
        );
        let externas_antes = EXTERNAS_OFF.swap(EXTERNAS_FALSO, Ordering::Relaxed);
        let medir = |f: &dyn Fn()| {
            let mut rodadas = [0f64; 5];
            for r in rodadas.iter_mut() {
                let inicio = std::time::Instant::now();
                for _ in 0..CHAMADAS {
                    f();
                }
                *r = inicio.elapsed().as_nanos() as f64 / CHAMADAS as f64;
            }
            rodadas.sort_by(f64::total_cmp);
            rodadas
        };
        let (l, e, f): (AsyncLocal, AsyncExterno, Entrega) = (achado_local, achado_externo, entrega_vazia);
        let (hl, he, hf): (AsyncLocal, AsyncExterno, Entrega) = (async_spawn_local, async_spawn_externo, antes_da_entrega);
        let mut inst = [INSTANCIA_FALSA, 0];
        let ip = &mut inst as *mut [u64; 2];
        let local = unsafe {
            (
                medir(&|| { let _ = std::hint::black_box(std::hint::black_box(l)(lib_ptr, lib_ptr, 2, 0)); }),
                medir(&|| { let _ = std::hint::black_box(std::hint::black_box(hl)(lib_ptr, lib_ptr, 2, 0)); }),
            )
        };
        let externo = unsafe {
            (
                medir(&|| { let _ = std::hint::black_box(std::hint::black_box(e)(lib_ptr, lib_ptr, caminho, 2, 0)); }),
                medir(&|| { let _ = std::hint::black_box(std::hint::black_box(he)(lib_ptr, lib_ptr, caminho, 2, 0)); }),
            )
        };
        let entrega_vazia_ns =
            unsafe { (medir(&|| std::hint::black_box(f)(callable_ptr, ip)), medir(&|| std::hint::black_box(hf)(callable_ptr, ip))) };
        let pendentes = std::array::from_fn::<_, 8, _>(|_| ([0; 12], bloco_do_pedido()));
        for (i, (dados, bloco)) in pendentes.iter().enumerate() {
            let nome = cname("TesteCusto:Controller") ^ (i as u64 + 1);
            assert!(unsafe { CONTROLLERS_DA_ENTREGA.registrar(pedido_simulado(dados, bloco), nome, i as u64 + 1) });
        }
        let entrega_com_nomes =
            unsafe { (medir(&|| std::hint::black_box(f)(callable_ptr, ip)), medir(&|| std::hint::black_box(hf)(callable_ptr, ip))) };
        ORIG_ASYNC_SPAWN_FROM_LOCAL.store(antes.0, Ordering::Relaxed);
        ORIG_ASYNC_SPAWN_FROM_EXTERNAL.store(antes.1, Ordering::Relaxed);
        ORIG_ENTREGA_DO_SPAWN_ASSINCRONO.store(antes.2, Ordering::Relaxed);
        EXTERNAS_OFF.store(externas_antes, Ordering::Relaxed);
        for (_, bloco) in &pendentes {
            bloco[0].store(0, Ordering::Relaxed);
        }
        CONTROLLERS_DA_ENTREGA.retirar_expirados();
        let rotulo_vazia = "entrega, tabela vazia";
        let rotulo_cheia = "entrega, tabela com 8 pedidos";
        for (nome, (direto, pelo_hook)) in [
            ("AsyncSpawnFromLocal", local),
            ("AsyncSpawnFromExternal", externo),
            (rotulo_vazia, entrega_vazia_ns),
            (rotulo_cheia, entrega_com_nomes),
        ] {
            println!(
                "[spawn] {nome}: original direta {:.2} ns, pelo hook {:.2} ns: +{:.2} ns por spawn (medianas de 5; hook min {:.2} max {:.2})",
                direto[2],
                pelo_hook[2],
                pelo_hook[2] - direto[2],
                pelo_hook[0],
                pelo_hook[4]
            );
        }
        assert_eq!(inst, [INSTANCIA_FALSA, 0], "nome fora da tabela: a instância não muda");
        assert_eq!(lib[EXTERNAS_FALSO as usize / 8 + 1], 4 | 4 << 32, "a lista com a dependência não cresce");
    }

    /// O que o hook soma a cada spawn achado, sem ouvinte e sem `Item:Controller` (o caso de todo spawn do jogo): ns por chamada pela entrada hookada
    /// menos a original falsa chamada direto. No `SpawnFromExternal`, com a biblioteca externa na 4ª de 4 referências da lista de quem chama.
    /// Mediana de 5 rodadas de 10M. Microbenchmark offline: fica de fora o salto do patch (`ldr x17` +
    /// `br x17`) e o trampolim com o prólogo relocado. `cargo test --release --lib -- --ignored custo_do_hook_por_spawn --nocapture`.
    #[test]
    #[ignore]
    fn custo_do_hook_por_spawn() {
        let _serie = TESTES_DE_CALLBACKS_EM_SERIE.lock().unwrap_or_else(|e| e.into_inner());
        const CHAMADAS: usize = 10_000_000;
        unsafe extern "C" fn achado_local_alvo(_lib: *mut c_void, _item: u64, saida: *mut [u64; 2]) {
            *saida = [INSTANCIA_FALSA, 0];
        }
        #[unsafe(naked)]
        unsafe extern "C" fn achado_local_tramp() {
            core::arch::naked_asm!("mov x2, x8", "b {f}", f = sym achado_local_alvo)
        }
        unsafe extern "C" fn achado_externo_alvo(_lib: *mut c_void, _caminho: u64, _item: u64, saida: *mut [u64; 2]) {
            *saida = [INSTANCIA_FALSA, 0];
        }
        #[unsafe(naked)]
        unsafe extern "C" fn achado_externo_tramp() {
            core::arch::naked_asm!("mov x3, x8", "b {f}", f = sym achado_externo_alvo)
        }
        let caminho = 0xdddd_u64;
        let mut entradas = [0xaaaa_u64, 0, 0, 0xbbbb, 0, 0, 0xcccc, 0, 0, caminho, 0, 0];
        let mut lib = biblioteca_falsa(&mut entradas, 4, 4);
        let lib_ptr = lib.as_mut_ptr() as u64;
        let antes = (publicar(&ORIG_SPAWN_FROM_LOCAL, achado_local_tramp), publicar(&ORIG_SPAWN_FROM_EXTERNAL, achado_externo_tramp));
        let ligado_antes = crate::interface::WIDGET_SPAWN_ARMADO.swap(false, Ordering::Relaxed);
        let externas_antes = EXTERNAS_OFF.swap(EXTERNAS_FALSO, Ordering::Relaxed);
        let medir = |alvo: unsafe extern "C" fn(), args: [u64; 4]| {
            let mut rodadas = [0f64; 5];
            for r in rodadas.iter_mut() {
                let mut saida = [0u64; 2];
                let inicio = std::time::Instant::now();
                for _ in 0..CHAMADAS {
                    unsafe { sret_chamar(std::hint::black_box(alvo as *mut c_void), args, saida.as_mut_ptr() as *mut c_void) };
                }
                std::hint::black_box(saida);
                *r = inicio.elapsed().as_nanos() as f64 / CHAMADAS as f64;
            }
            rodadas.sort_by(f64::total_cmp);
            rodadas
        };
        let local = (medir(achado_local_tramp, [1, 2, 0, 0]), medir(spawn_local_tramp, [1, 2, 0, 0]));
        let externo = (medir(achado_externo_tramp, [lib_ptr, caminho, 2, 0]), medir(spawn_externo_tramp, [lib_ptr, caminho, 2, 0]));
        ORIG_SPAWN_FROM_LOCAL.store(antes.0, Ordering::Relaxed);
        ORIG_SPAWN_FROM_EXTERNAL.store(antes.1, Ordering::Relaxed);
        crate::interface::WIDGET_SPAWN_ARMADO.store(ligado_antes, Ordering::Relaxed);
        EXTERNAS_OFF.store(externas_antes, Ordering::Relaxed);
        for (nome, (direto, pelo_hook)) in [("SpawnFromLocal", local), ("SpawnFromExternal", externo)] {
            println!(
                "[spawn] {nome}: original direta {:.2} ns, pelo hook {:.2} ns: +{:.2} ns por spawn (medianas de 5; hook min {:.2} max {:.2})",
                direto[2],
                pelo_hook[2],
                pelo_hook[2] - direto[2],
                pelo_hook[0],
                pelo_hook[4]
            );
        }
        assert_eq!(lib[EXTERNAS_FALSO as usize / 8 + 1], 4 | 4 << 32, "a lista com a dependência não cresce");
    }
}
