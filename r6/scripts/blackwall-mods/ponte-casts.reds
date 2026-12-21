native func BwmsHashToName(hash: Uint64) -> CName
native func BwmsNameToHash(value: CName) -> Uint64
native func BwmsHashToCRUID(hash: Uint64) -> CRUID
native func BwmsCRUIDToHash(value: CRUID) -> Uint64
native func BwmsHashToNodeRef(hash: Uint64) -> NodeRef
native func BwmsNodeRefToHash(value: NodeRef) -> Uint64
native func BwmsCreateNodeRef(path: String) -> NodeRef
native func BwmsEntityIDToHash(value: EntityID) -> Uint64
native func BwmsHashToEntityID(hash: Uint64) -> EntityID

public func BwmsNodeRefToEntityID(value: NodeRef) -> EntityID = BwmsHashToEntityID(BwmsNodeRefToHash(value))
public func BwmsEntityIDToNodeRef(value: EntityID) -> NodeRef = BwmsHashToNodeRef(BwmsEntityIDToHash(value))

public func BwmsTweakDBIDToUint64(value: TweakDBID) -> Uint64 = TDBID.ToNumber(value)
native func BwmsHashToTweakDBID(hash: Uint64) -> TweakDBID
native func BwmsHashToResRef(hash: Uint64) -> ResRef
native func BwmsResRefToHash(value: ResRef) -> Uint64

native func BwmsPersistentIDHash(entityHash: Uint64, componentHash: Uint64) -> Uint64

@addMethod(TDBID)
public static func FromNumber(number: Uint64) -> TweakDBID = BwmsHashToTweakDBID(number)

public func ToEntityID(value: Uint64) -> EntityID = BwmsHashToEntityID(value)
public func ToEntityID(value: NodeRef) -> EntityID = BwmsNodeRefToEntityID(value)

@addMethod(EntityID)
public static func FromHash(hash: Uint64) -> EntityID = BwmsHashToEntityID(hash)
@addMethod(EntityID)
public static func ToHash(id: EntityID) -> Uint64 = BwmsEntityIDToHash(id)

@addMethod(PersistentID)
public static func ForEntity(id: EntityID) -> PersistentID = Cast(id)
@addMethod(PersistentID)
public static func ToHash(id: PersistentID) -> Uint64 {
    let entityHash: Uint64 = BwmsEntityIDToHash(PersistentID.ExtractEntityID(id));
    let compHash: Uint64 = BwmsNameToHash(PersistentID.GetComponentName(id));
    return BwmsPersistentIDHash(entityHash, compHash);
}
@addMethod(PersistentID)
public static func ForComponent(component: ref<IComponent>) -> PersistentID {
    let gc: ref<GameComponent> = component as GameComponent;
    if IsDefined(gc) {
        return gc.GetPersistentID();
    }
    let undef: PersistentID;
    return undef;
}

public func HashToName(value: Uint64) -> CName = BwmsHashToName(value)
public func NameToHash(value: CName) -> Uint64 = BwmsNameToHash(value)
public func ToName(value: Uint64) -> CName = BwmsHashToName(value)
public func ToName(value: String) -> CName = StringToName(value)

public func HashToCRUID(value: Uint64) -> CRUID = BwmsHashToCRUID(value)
public func CRUIDToHash(value: CRUID) -> Uint64 = BwmsCRUIDToHash(value)
public func CreateCRUID(value: Uint64) -> CRUID = BwmsHashToCRUID(value)
public func ToCRUID(value: Uint64) -> CRUID = BwmsHashToCRUID(value)

public func HashToNodeRef(value: Uint64) -> NodeRef = BwmsHashToNodeRef(value)
public func NodeRefToHash(value: NodeRef) -> Uint64 = BwmsNodeRefToHash(value)
public func ToNodeRef(value: Uint64) -> NodeRef = BwmsHashToNodeRef(value)
public func ToNodeRef(value: EntityID) -> NodeRef = BwmsEntityIDToNodeRef(value)
public func CreateNodeRef(path: String) -> NodeRef = BwmsCreateNodeRef(path)
public func ToNodeRef(value: String) -> NodeRef = BwmsCreateNodeRef(value)

public func BwmsGetSystemRequestsHandler() -> wref<inkISystemRequestsHandler> = new inkMenuScenario().GetSystemRequestsHandler()
