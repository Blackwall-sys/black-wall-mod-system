public class BwmsSerializable extends IScriptable {
    private let object: ref<IScriptable>;

    public func GetObjectClassName() -> CName {
        let nome: CName = BwmsSerializableClassName(this);
        return nome;
    }

    public func IsObjectA(className: CName) -> Bool {
        let ok: Bool = BwmsSerializableIsA(this, className);
        return ok;
    }

    public func GetResourcePathHash() -> Uint64 {
        let hash: Uint64 = BwmsSerializableResourceHash(this);
        return hash;
    }

    public func GetEntryCount() -> Int32 {
        return BwmsDistantLightCount(this);
    }

    public func GetEntry(index: Int32) -> ref<CDistantLightsResourceEntryWrapper> {
        return CDistantLightsResourceEntryWrapper.FromResource(this, index);
    }

    public func GetNodeSetupCount() -> Int32 {
        return BwmsNodeSetupCount(this);
    }

    public func GetNodeSetup(index: Int32) -> ref<WorldNodeSetupWrapper> {
        return WorldNodeSetupWrapper.FromSector(this, index);
    }
}

public native func BwmsSerializableClassName(obj: ref<IScriptable>) -> CName

public native func BwmsSerializableIsA(obj: ref<IScriptable>, className: CName) -> Bool

public native func BwmsSerializableResourceHash(obj: ref<IScriptable>) -> Uint64

public native func ToScriptable(value: ref<ISerializable>) -> ref<IScriptable>;
public native func ToSerializable(value: ref<IScriptable>) -> ref<ISerializable>;
