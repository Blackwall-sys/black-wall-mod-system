native func BwmsInkSystemGetLayerManagerCount() -> Int32;
native func BwmsInkSystemGetLayerCount() -> Int32;
native func BwmsInkSystemGetLayerClassNameAt(index: Int32) -> CName;
native func BwmsInkSystemFindLayerIndexByClassName(name: CName) -> Int32;
native func BwmsInkSystemFindWorldLayerIndex() -> Int32;

native func BwmsInkSystemGetLayer(index: Int32) -> ref<IScriptable>;

public func BwmsInkSystemGetLayers() -> array<ref<IScriptable>> {
    let result: array<ref<IScriptable>>;
    let count: Int32 = BwmsInkSystemGetLayerCount();
    let i: Int32 = 0;
    while i < count {
        ArrayPush(result, BwmsInkSystemGetLayer(i));
        i += 1;
    }
    return result;
}
