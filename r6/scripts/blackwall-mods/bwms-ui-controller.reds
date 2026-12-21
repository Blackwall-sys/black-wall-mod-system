public struct BwmsPendingCallback {
    public let EventName: CName;
    public let Target: ref<IScriptable>;
    public let FunctionName: CName;
}

public abstract class BwmsUIController extends inkLogicController {

    private let m_root: wref<inkWidget>;
    private let m_rootStrong: ref<inkWidget>;
    private let m_pending: array<BwmsPendingCallback>;
    private let m_created: Bool;
    private let m_initialized: Bool;

    public func Construct() -> Void {
        if this.m_created {
            return;
        }
        this.m_created = true;
        let root: ref<inkWidget> = this.OnCreate();
        if IsDefined(root) {
            this.SetRoot(root);
        }
    }

    protected func OnCreate() -> ref<inkWidget> {
        return null;
    }

    protected cb func OnInitialize() -> Bool {
        return true;
    }

    protected cb func OnUninitialize() -> Bool {
        return true;
    }

    public func SetRoot(root: ref<inkWidget>) -> Void {
        if !IsDefined(root) {
            return;
        }
        this.m_root = root;
        this.m_rootStrong = root;
        root.BwmsAttachController(this);

        let queued: Int32 = ArraySize(this.m_pending);
        if queued > 0 {
            let i: Int32 = 0;
            while i < queued {
                let item: BwmsPendingCallback = this.m_pending[i];
                root.RegisterToCallback(item.EventName, item.Target, item.FunctionName);
                i += 1;
            }
            ArrayClear(this.m_pending);
        }

        if !this.m_initialized {
            this.m_initialized = true;
            this.OnInitialize();
        }
    }

    public func GetRoot() -> wref<inkWidget> {
        return this.m_root;
    }

    public func GetRootWidget() -> wref<inkWidget> {
        return this.m_root;
    }

    public func GetRootCompoundWidget() -> wref<inkCompoundWidget> {
        return this.m_root as inkCompoundWidget;
    }

    public func IsConstructed() -> Bool {
        return this.m_created;
    }

    public func IsInitialized() -> Bool {
        return this.m_initialized;
    }

    public func On(eventName: CName, target: ref<IScriptable>, functionName: CName) -> Void {
        let root: ref<inkWidget> = this.m_rootStrong;
        if IsDefined(root) {
            root.RegisterToCallback(eventName, target, functionName);
        } else {
            let item: BwmsPendingCallback;
            item.EventName = eventName;
            item.Target = target;
            item.FunctionName = functionName;
            ArrayPush(this.m_pending, item);
        }
    }

    public func OnSelf(eventName: CName, functionName: CName) -> Void {
        this.On(eventName, this, functionName);
    }

    public func PendingCallbackCount() -> Int32 {
        return ArraySize(this.m_pending);
    }

    public func Mount(parent: ref<inkCompoundWidget>) -> Bool {
        return this.MountAt(parent, -1);
    }

    public func MountAt(parent: ref<inkCompoundWidget>, index: Int32) -> Bool {
        this.Construct();
        let root: ref<inkWidget> = this.m_rootStrong;
        if !IsDefined(root) || !IsDefined(parent) {
            return false;
        }
        root.Reparent(parent, index);
        return true;
    }

    public func Unmount() -> Void {
        if this.m_initialized {
            this.m_initialized = false;
            this.OnUninitialize();
        }
    }
}
