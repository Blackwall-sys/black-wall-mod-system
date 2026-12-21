native func BwmsRenderProxyFlags(component: ref<IComponent>) -> Int32

public func BwmsRenderProxyIsVisible(component: ref<IComponent>) -> Bool {
    let flags: Int32 = BwmsRenderProxyFlags(component);
    if flags < 0 {
        return false;
    };
    return (flags & 6) == 6;
}
