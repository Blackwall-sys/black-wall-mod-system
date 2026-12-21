public native class CommunityEntryWrapper extends IScriptable {
    public native func IsActive() -> Bool
    public native func GetName() -> CName
    public native func GetPhases() -> array<CName>
    public native func GetRestoredEntityIDs() -> array<EntityID>
    public native func GetSpawnedEntityIDs() -> array<EntityID>
    public native func GetSpawningEntityIDs() -> array<EntityID>
    public native func GetReservedEntityIDs() -> array<EntityID>
    public native func GetTemplateEntryData() -> Variant
}

public native class CommunityWrapper extends IScriptable {
    public native func GetEntries() -> array<ref<CommunityEntryWrapper>>
    public native func GetActiveEntityIDs() -> array<EntityID>
    public native func GetTemplateData() -> Variant
}

public native func BwmsCommunityGetWrapper(sys: ref<CommunitySystem>, communityId: Uint64) -> ref<CommunityWrapper>
