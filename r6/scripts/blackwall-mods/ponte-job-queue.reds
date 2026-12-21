public abstract native class JobQueue {
  public static native func DispatchJob(job: ref<IScriptable>) -> Bool;
  public static native func SyncWaitUntilFinished(opt timeout: Uint32) -> Void;
  public static func Create(opt group: Uint64) -> ref<BwmsJobQueue> {
    return BwmsJobQueue.Create(group);
  }
}
