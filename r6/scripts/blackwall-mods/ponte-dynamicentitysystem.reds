public native class DynamicEntitySystem extends IGameSystem {
    public native func IsReady() -> Bool
    public native func IsRestored() -> Bool

    public native func IsManaged(id: EntityID) -> Bool
    public native func IsTagged(id: EntityID, tag: CName) -> Bool

    public native func IsPopulated(tag: CName) -> Bool
    public native func AssignTag(id: EntityID, tag: CName) -> Void
    public native func UnassignTag(id: EntityID, tag: CName) -> Void
    public native func DeleteTagged(tag: CName) -> Void

    public native func GetTaggedID(tag: CName) -> EntityID
    public native func GetTaggedCount(tag: CName) -> Int32
    public native func GetTaggedIDByIndex(tag: CName, index: Int32) -> EntityID
    public native func GetTagCount(id: EntityID) -> Int32
    public native func GetTagByIndex(id: EntityID, index: Int32) -> CName

    public native func CreateEntity(spec: ref<DynamicEntitySpec>) -> EntityID
    public native func DeleteEntity(id: EntityID) -> Bool
    public native func IsSpawned(id: EntityID) -> Bool
    public native func IsSpawning(id: EntityID) -> Bool
    public native func GetEntity(id: EntityID) -> ref<Entity>

    public native func EnableEntity(id: EntityID) -> Bool
    public native func DisableEntity(id: EntityID) -> Bool
    public native func GetTags(id: EntityID) -> array<CName>
    public native func GetTagged(tag: CName) -> array<ref<Entity>>
    public native func GetTaggedIDs(tag: CName) -> array<EntityID>
    public native func EnableTagged(tag: CName) -> Void
    public native func DisableTagged(tag: CName) -> Void
    public native func RegisterListener(tag: CName, target: ref<IScriptable>, function: CName) -> Void
    public native func UnregisterListener(tag: CName, target: ref<IScriptable>, function: CName) -> Void
    public native func UnregisterListeners(tag: CName) -> Void
}

public enum DynamicEntityEventType {
    Created = 0,
    Deleted = 1,
    Spawned = 2,
    Despawned = 3,
    Dead = 4
}

public class DynamicEntityEvent {
    private let bwmsTipo: Int32;
    private let bwmsId: EntityID;
    private let bwmsTag: CName;

    public func GetEventType() -> DynamicEntityEventType = IntEnum<DynamicEntityEventType>(this.bwmsTipo)
    public func GetEntityID() -> EntityID = this.bwmsId
    public func GetEntityTag() -> CName = this.bwmsTag

    public static func BwmsNovo(tipo: Int32, id: EntityID, tag: CName) -> ref<DynamicEntityEvent> {
        let ev: ref<DynamicEntityEvent> = new DynamicEntityEvent();
        ev.bwmsTipo = tipo;
        ev.bwmsId = id;
        ev.bwmsTag = tag;
        return ev;
    }
}

public func BwmsDynamicEntityEventDispatch(alvo: ref<IScriptable>, funcao: CName, tipo: Int32, id: Uint64, tag: CName) -> Void {
    let ev: ref<DynamicEntityEvent> = DynamicEntityEvent.BwmsNovo(tipo, BwmsHashToEntityID(id), tag);
    BwmsCallMethodWithArg(alvo, funcao, ev);
}

public static native func BwmsGetDynamicEntitySystem() -> ref<DynamicEntitySystem>
