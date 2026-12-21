@addMethod(CommunitySystem)
public func BwmsActivateCommunityByNodeRef(nodeRef: NodeRef, opt entryName: CName) -> Bool {
    let communityId: EntityID;
    if !BwmsResolveCommunityNodeRef(nodeRef, communityId) {
        return false;
    }
    this.BwmsActivateCommunity(communityId, entryName);
    return true;
}

@addMethod(CommunitySystem)
public func BwmsDeactivateCommunityByNodeRef(nodeRef: NodeRef, opt entryName: CName) -> Bool {
    let communityId: EntityID;
    if !BwmsResolveCommunityNodeRef(nodeRef, communityId) {
        return false;
    }
    this.BwmsDeactivateCommunity(communityId, entryName);
    return true;
}

@addMethod(CommunitySystem)
public func BwmsResetCommunityByNodeRef(nodeRef: NodeRef, opt entryName: CName) -> Bool {
    let communityId: EntityID;
    if !BwmsResolveCommunityNodeRef(nodeRef, communityId) {
        return false;
    }
    this.BwmsResetCommunity(communityId, entryName);
    return true;
}

@addMethod(CommunitySystem)
public func BwmsSetCommunityPhaseByNodeRef(nodeRef: NodeRef, entryName: CName, phaseName: CName) -> Bool {
    let communityId: EntityID;
    if !BwmsResolveCommunityNodeRef(nodeRef, communityId) {
        return false;
    }
    this.BwmsSetCommunityPhase(communityId, entryName, phaseName);
    return true;
}

@addMethod(CommunitySystem)
public func BwmsActivateSpawnerByNodeRef(nodeRef: NodeRef) -> Bool {
    let spawnerId: Uint64;
    if !BwmsResolveSpawnerNodeRef(nodeRef, spawnerId) {
        return false;
    }
    this.BwmsActivateSpawner(spawnerId);
    return true;
}

@addMethod(CommunitySystem)
public func BwmsDeactivateSpawnerByNodeRef(nodeRef: NodeRef) -> Bool {
    let spawnerId: Uint64;
    if !BwmsResolveSpawnerNodeRef(nodeRef, spawnerId) {
        return false;
    }
    this.BwmsDeactivateSpawner(spawnerId);
    return true;
}

@addMethod(CommunitySystem)
public func BwmsResetSpawnerByNodeRef(nodeRef: NodeRef) -> Bool {
    let spawnerId: Uint64;
    if !BwmsResolveSpawnerNodeRef(nodeRef, spawnerId) {
        return false;
    }
    this.BwmsResetSpawner(spawnerId);
    return true;
}

@addMethod(CommunitySystem)
public func BwmsGetCommunityByNodeRef(nodeRef: NodeRef) -> Uint64 {
    let communityId: EntityID;
    if !BwmsResolveCommunityNodeRef(nodeRef, communityId) {
        return 0ul;
    }
    return this.BwmsGetCommunity(EntityID.ToHash(communityId));
}

@addMethod(CommunitySystem)
public func BwmsGetSpawnerByNodeRef(nodeRef: NodeRef) -> Uint64 {
    let spawnerId: Uint64;
    if !BwmsResolveSpawnerNodeRef(nodeRef, spawnerId) {
        return 0ul;
    }
    return this.BwmsGetSpawner(spawnerId);
}

func BwmsResolveCommunityNodeRef(nodeRef: NodeRef, out communityId: EntityID) -> Bool {
    if !IsNodeRefDefined(nodeRef) {
        return false;
    }
    let resolved: GlobalNodeRef = ResolveNodeRef(nodeRef, Cast<GlobalNodeRef>(GlobalNodeID.GetRoot()));
    if !GlobalNodeRef.IsDefined(resolved) {
        return false;
    }
    communityId = Cast<EntityID>(resolved);
    return true;
}

func BwmsResolveSpawnerNodeRef(nodeRef: NodeRef, out spawnerId: Uint64) -> Bool {
    let communityId: EntityID;
    if !BwmsResolveCommunityNodeRef(nodeRef, communityId) {
        return false;
    }
    spawnerId = EntityID.ToHash(communityId);
    return true;
}
