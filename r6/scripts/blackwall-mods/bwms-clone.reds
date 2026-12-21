native func BwmsCloneObject(obj: ref<IScriptable>) -> ref<IScriptable>;

@addMethod(IScriptable)
public func BwmsClone() -> ref<IScriptable> {
    let copia: ref<IScriptable> = BwmsCloneObject(this);
    return copia;
}
