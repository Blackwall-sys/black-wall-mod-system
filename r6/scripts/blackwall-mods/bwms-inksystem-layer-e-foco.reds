native func BwmsInkSystemFocusIs(widget: ref<IScriptable>) -> Int32

public func BwmsInkSystemGetLayerByName(name: CName) -> ref<IScriptable> {
    let i: Int32 = BwmsInkSystemFindLayerIndexByClassName(name);
    if i < 0 {
        return null;
    };
    let layer: ref<IScriptable> = BwmsInkSystemGetLayer(i);
    return layer;
}

public func BwmsInkSystemFocusController() -> ref<inkIGameController> {
    let layer: ref<IScriptable> = BwmsInkSystemGetLayerByName(n"inkGameNotificationsLayer");
    if !IsDefined(layer) {
        return null;
    };
    let fraco: wref<IScriptable> = BwmsInkLayerGetGameController(layer);
    let c: ref<IScriptable> = fraco;
    return c as inkIGameController;
}

public func BwmsInkSystemSetFocus(widget: ref<inkWidget>) -> Bool {
    let c: ref<inkIGameController> = BwmsInkSystemFocusController();
    if !IsDefined(c) {
        return false;
    };
    c.RequestSetFocus(widget);
    let foco: Int32 = BwmsInkSystemFocusIs(widget);
    return IsDefined(widget) ? foco == 1 : foco == -1;
}

public func BwmsInkSystemResetFocus() -> Bool {
    return BwmsInkSystemSetFocus(null);
}
