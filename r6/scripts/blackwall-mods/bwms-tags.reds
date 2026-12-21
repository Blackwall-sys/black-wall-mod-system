native func BwmsTagSystemAssignTag(sys: ref<IScriptable>, entityID: EntityID, tag: CName) -> Bool;
native func BwmsTagSystemUnassignTag(sys: ref<IScriptable>, entityID: EntityID, tag: CName) -> Bool;

@addMethod(GameTagSystem)
public func AssignEntityTag(entityID: EntityID, tag: CName) -> Bool {
    return BwmsTagSystemAssignTag(this, entityID, tag);
}

@addMethod(GameTagSystem)
public func UnassignEntityTag(entityID: EntityID, tag: CName) -> Bool {
    return BwmsTagSystemUnassignTag(this, entityID, tag);
}
