native func BwmsJobQueueCreate(group: Uint64) -> Uint64;
native func BwmsJobQueueCreateManaged(owner: ref<IScriptable>, group: Uint64) -> Uint64;
native func BwmsJobQueueDispatch(queue: Uint64, job: ref<IScriptable>, size: Int32, batch: Int32) -> Bool;
native func BwmsJobQueueWait(queue: Uint64, job: Uint64) -> Bool;
native func BwmsJobQueueFinalize(queue: Uint64) -> Uint64;
native func BwmsJobQueueSyncWait(queue: Uint64, timeout: Uint32) -> Bool;

public class BwmsJobQueue extends IScriptable {
    private let m_queue: Uint64;

    public static func Create(opt group: Uint64) -> ref<BwmsJobQueue> {
        let fila: ref<BwmsJobQueue> = new BwmsJobQueue();
        fila.m_queue = BwmsJobQueueCreateManaged(fila, group);
        return fila;
    }

    public func IsValid() -> Bool {
        return this.m_queue != 0ul;
    }

    public func DispatchJob(job: ref<IScriptable>, opt size: Int32, opt batch: Int32) -> Bool {
        let ok: Bool = BwmsJobQueueDispatch(this.m_queue, job, size, batch);
        return ok;
    }

    public func DispatchWait(job: Uint64) -> Bool {
        let ok: Bool = BwmsJobQueueWait(this.m_queue, job);
        return ok;
    }

    public func Finalize() -> Uint64 {
        let job: Uint64 = BwmsJobQueueFinalize(this.m_queue);
        this.m_queue = 0ul;
        return job;
    }

    public func SyncWaitUntilFinished(opt timeout: Uint32) -> Bool {
        let ok: Bool = BwmsJobQueueSyncWait(this.m_queue, timeout);
        this.m_queue = 0ul;
        return ok;
    }
}
