@addMethod(ScriptableSystem)
public func BwmsSaveState(key: String, value: String) -> Bool {
    return BwmsModConfigSet(NameToString(this.GetClassName()), key, value);
}

@addMethod(ScriptableSystem)
public func BwmsLoadState(key: String) -> String {
    return BwmsModConfigGet(NameToString(this.GetClassName()), key);
}
