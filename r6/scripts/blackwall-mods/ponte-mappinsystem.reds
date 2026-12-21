@addMethod(MappinSystem)
private final func BwmsCollectMappins(targetType: gamemappinsMappinTargetType, all: array<ref<IMappin>>) -> array<ref<IMappin>> {
    let batch: array<ref<IMappin>>;
    this.GetMappins(targetType, batch);

    let i: Int32 = 0;
    while i < ArraySize(batch) {
        if !ArrayContains(all, batch[i]) {
            ArrayPush(all, batch[i]);
        }
        i += 1;
    }

    return all;
}

@addMethod(MappinSystem)
public func GetAllMappins() -> array<ref<IMappin>> {
    let all: array<ref<IMappin>>;
    all = this.BwmsCollectMappins(gamemappinsMappinTargetType.World, all);
    all = this.BwmsCollectMappins(gamemappinsMappinTargetType.Minimap, all);
    all = this.BwmsCollectMappins(gamemappinsMappinTargetType.Map, all);
    return all;
}

native func BwmsMappinSystemSetPoiPhase(sys: ref<MappinSystem>, journalPath: Uint32, phase: Int32) -> Void;
native func BwmsMappinSystemGetPoiPhase(sys: ref<MappinSystem>, journalPath: Uint32) -> Int32;

@addMethod(MappinSystem)
public func SetPoiMappinPhase(journalPath: Uint32, phase: gamedataMappinPhase) -> Void {
    BwmsMappinSystemSetPoiPhase(this, journalPath, EnumInt(phase));
}

@addMethod(MappinSystem)
public func GetPoiMappinPhase(journalPath: Uint32) -> gamedataMappinPhase {
    return IntEnum<gamedataMappinPhase>(BwmsMappinSystemGetPoiPhase(this, journalPath));
}
