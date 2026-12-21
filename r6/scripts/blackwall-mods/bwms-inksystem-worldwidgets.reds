native func BwmsInkWorldWidgetCount() -> Int32
native func BwmsInkWorldWidgetController(index: Int32) -> wref<IScriptable>

public func BwmsInkSystemGetWorldWidgets() -> array<wref<inkIGameController>> {
    let lista: array<wref<inkIGameController>>;
    let n: Int32 = BwmsInkWorldWidgetCount();
    let i: Int32 = 0;
    while i < n {
        let fraco: wref<IScriptable> = BwmsInkWorldWidgetController(i);
        let forte: ref<IScriptable> = fraco;
        let c: ref<inkIGameController> = forte as inkIGameController;
        if IsDefined(c) {
            ArrayPush(lista, c);
        };
        i += 1;
    };
    return lista;
}
