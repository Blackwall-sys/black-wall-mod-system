native func BwmsCommunityActivate(sys: ref<CommunitySystem>, communityId: EntityID, entryName: CName) -> Void;
native func BwmsCommunityDeactivate(sys: ref<CommunitySystem>, communityId: EntityID, entryName: CName) -> Void;
native func BwmsCommunityReset(sys: ref<CommunitySystem>, communityId: EntityID, entryName: CName) -> Void;
native func BwmsCommunitySetPhase(sys: ref<CommunitySystem>, communityId: EntityID, entryName: CName, phaseName: CName) -> Void;
native func BwmsCommunitySpawnerActivate(sys: ref<CommunitySystem>, spawnerId: Uint64) -> Void;
native func BwmsCommunitySpawnerDeactivate(sys: ref<CommunitySystem>, spawnerId: Uint64) -> Void;
native func BwmsCommunitySpawnerReset(sys: ref<CommunitySystem>, spawnerId: Uint64) -> Void;
native func BwmsCommunityGetCommunity(sys: ref<CommunitySystem>, communityId: Uint64) -> Uint64;
native func BwmsCommunityGetSpawner(sys: ref<CommunitySystem>, spawnerId: Uint64) -> Uint64;

@addMethod(CommunitySystem)
public func BwmsActivateCommunity(communityId: EntityID, entryName: CName) -> Void {
    BwmsCommunityActivate(this, communityId, entryName);
}
@addMethod(CommunitySystem)
public func BwmsDeactivateCommunity(communityId: EntityID, entryName: CName) -> Void {
    BwmsCommunityDeactivate(this, communityId, entryName);
}
@addMethod(CommunitySystem)
public func BwmsResetCommunity(communityId: EntityID, entryName: CName) -> Void {
    BwmsCommunityReset(this, communityId, entryName);
}
@addMethod(CommunitySystem)
public func BwmsSetCommunityPhase(communityId: EntityID, entryName: CName, phaseName: CName) -> Void {
    BwmsCommunitySetPhase(this, communityId, entryName, phaseName);
}
@addMethod(CommunitySystem)
public func BwmsActivateSpawner(spawnerId: Uint64) -> Void {
    BwmsCommunitySpawnerActivate(this, spawnerId);
}
@addMethod(CommunitySystem)
public func BwmsDeactivateSpawner(spawnerId: Uint64) -> Void {
    BwmsCommunitySpawnerDeactivate(this, spawnerId);
}
@addMethod(CommunitySystem)
public func BwmsResetSpawner(spawnerId: Uint64) -> Void {
    BwmsCommunitySpawnerReset(this, spawnerId);
}
@addMethod(CommunitySystem)
public func BwmsGetCommunity(communityId: Uint64) -> Uint64 {
    return BwmsCommunityGetCommunity(this, communityId);
}
@addMethod(CommunitySystem)
public func BwmsGetSpawner(spawnerId: Uint64) -> Uint64 {
    return BwmsCommunityGetSpawner(this, spawnerId);
}
