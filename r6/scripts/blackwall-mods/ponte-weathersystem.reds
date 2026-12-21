native func BwmsWeatherSystemGetCurrentStateIndex(sys: ref<WeatherSystem>) -> Uint32;
native func BwmsWeatherSystemGetCurrentSource(sys: ref<WeatherSystem>) -> CName;
native func BwmsWeatherSystemGetPreviousStateIndex(sys: ref<WeatherSystem>) -> Uint32;

@addMethod(WeatherSystem)
public func GetCurrentWeatherStateIndex() -> Uint32 {
    return BwmsWeatherSystemGetCurrentStateIndex(this);
}

@addMethod(WeatherSystem)
public func GetCurrentWeatherSource() -> CName {
    return BwmsWeatherSystemGetCurrentSource(this);
}

@addMethod(WeatherSystem)
public func GetPreviousWeatherStateIndex() -> Uint32 {
    return BwmsWeatherSystemGetPreviousStateIndex(this);
}

native func BwmsWeatherSystemSetWeather(sys: ref<WeatherSystem>, weather: CName, blendTime: Float, priority: Int32) -> Bool;
native func BwmsWeatherSystemResetWeather(sys: ref<WeatherSystem>, forceRestore: Bool, blendTime: Float) -> Bool;

@addMethod(WeatherSystem)
public func SetWeatherState(weather: CName, blendTime: Float, priority: Int32) -> Bool {
    return BwmsWeatherSystemSetWeather(this, weather, blendTime, priority);
}

@addMethod(WeatherSystem)
public func ResetWeatherState(forceRestore: Bool, blendTime: Float) -> Bool {
    return BwmsWeatherSystemResetWeather(this, forceRestore, blendTime);
}

native func BwmsWeatherSystemGetEnvironmentDefinition(sys: ref<WeatherSystem>) -> ref<BwmsSerializable>;
native func BwmsWeatherSystemGetWeatherState(sys: ref<WeatherSystem>) -> ref<BwmsSerializable>;

@addMethod(WeatherSystem)
public func GetEnvironmentDefinitionObject() -> ref<BwmsSerializable> {
    return BwmsWeatherSystemGetEnvironmentDefinition(this);
}

@addMethod(WeatherSystem)
public func GetWeatherStateObject() -> ref<BwmsSerializable> {
    return BwmsWeatherSystemGetWeatherState(this);
}
