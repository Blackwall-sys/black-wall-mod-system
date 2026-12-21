native func BwmsProcessPostLoad(obj: ref<IScriptable>, disablePreInitialization: Bool) -> Bool

@addMethod(IScriptable)
public func ProcessPostLoad(opt disablePreInitialization: Bool) -> Bool {
    return BwmsProcessPostLoad(this, disablePreInitialization);
}

@addMethod(IScriptable)
public func RefreshResource(opt disablePreInitialization: Bool) -> Bool {
    return this.ProcessPostLoad(disablePreInitialization);
}
