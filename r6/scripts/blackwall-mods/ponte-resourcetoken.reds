public class ResourceToken extends IScriptable {
    private let m_owner: ref<IScriptable>;
    private let m_propName: CName;
    private let m_id: Uint64;

    public static func FromReference(owner: ref<IScriptable>, propName: CName) -> ref<ResourceToken> {
        let self: ref<ResourceToken> = new ResourceToken();
        self.m_owner = owner;
        self.m_propName = propName;
        return self;
    }

    public static func FromId(id: Uint64) -> ref<ResourceToken> {
        let self: ref<ResourceToken> = new ResourceToken();
        self.m_id = id;
        return self;
    }

    public func GetResource() -> ref<IScriptable> {
        let id: Uint64 = this.m_id;
        if id != 0ul {
            let r: ref<IScriptable> = BwmsResourceTokenIdResource(id);
            return r;
        }
        return BwmsGetResourceReferenceResource(this.m_owner, this.m_propName);
    }

    public func GetPath() -> ResRef {
        return BwmsHashToResRef(this.GetHash());
    }

    public func GetHash() -> Uint64 {
        let id: Uint64 = this.m_id;
        if id != 0ul {
            let h: Uint64 = BwmsResourceTokenIdHash(id);
            return h;
        }
        return BwmsGetResourceReferencePath(this.m_owner, this.m_propName);
    }

    private func Status() -> Int32 {
        let id: Uint64 = this.m_id;
        if id != 0ul {
            let si: Int32 = BwmsResourceTokenIdStatus(id);
            return si;
        }
        let sp: Int32 = BwmsGetResourceReferenceTokenStatus(this.m_owner, this.m_propName);
        return sp;
    }

    public func IsFinished() -> Bool {
        let s: Int32 = this.Status();
        return s == 1 || s == 2;
    }

    public func IsLoaded() -> Bool {
        let s: Int32 = this.Status();
        return s == 1;
    }

    public func IsFailed() -> Bool {
        let s: Int32 = this.Status();
        return s == 2;
    }

    public func GetJobHandle() -> Uint64 {
        let id: Uint64 = this.m_id;
        if id != 0ul {
            let ji: Uint64 = BwmsResourceTokenIdJob(id);
            return ji;
        }
        let jp: Uint64 = BwmsGetResourceReferenceTokenJob(this.m_owner, this.m_propName);
        return jp;
    }

    public func WaitForJob() -> Bool {
        let id: Uint64 = this.m_id;
        if id != 0ul {
            let wi: Bool = BwmsResourceTokenIdWait(id);
            return wi;
        }
        let wp: Bool = BwmsResourceReferenceTokenWait(this.m_owner, this.m_propName);
        return wp;
    }

    public func RegisterCallback(target: ref<IScriptable>, function: CName) -> Void {
        if !IsDefined(target) {
            return;
        }
        BwmsResourceTokenWatch(this, target, function, this.m_id, this.m_owner, this.m_propName);
    }
}

native func BwmsGetResourceReferenceTokenStatus(owner: ref<IScriptable>, propName: CName) -> Int32
native func BwmsGetResourceReferenceTokenJob(owner: ref<IScriptable>, propName: CName) -> Uint64
native func BwmsResourceReferenceTokenWait(owner: ref<IScriptable>, propName: CName) -> Bool
native func BwmsResourceTokenIdStatus(id: Uint64) -> Int32
native func BwmsResourceTokenIdHash(id: Uint64) -> Uint64
native func BwmsResourceTokenIdResource(id: Uint64) -> ref<IScriptable>
native func BwmsResourceTokenIdJob(id: Uint64) -> Uint64
native func BwmsResourceTokenIdWait(id: Uint64) -> Bool
native func BwmsResourceTokenWatch(token: ref<IScriptable>, target: ref<IScriptable>, function: CName, id: Uint64, owner: ref<IScriptable>, propName: CName) -> Bool
