native func BwmsMappinSystemCookedMappinCount(sys: ref<MappinSystem>) -> Int32;
native func BwmsMappinSystemCookedMultiMappinCount(sys: ref<MappinSystem>) -> Int32;
native func BwmsMappinSystemCookedPoiCount(sys: ref<MappinSystem>) -> Int32;

@addMethod(MappinSystem)
public func GetCookedMappinCount() -> Int32 {
    return BwmsMappinSystemCookedMappinCount(this);
}

@addMethod(MappinSystem)
public func GetCookedMultiMappinCount() -> Int32 {
    return BwmsMappinSystemCookedMultiMappinCount(this);
}

@addMethod(MappinSystem)
public func GetCookedPoiCount() -> Int32 {
    return BwmsMappinSystemCookedPoiCount(this);
}
