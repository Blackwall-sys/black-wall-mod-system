native func BwmsInkLayerGetName(layer: ref<IScriptable>) -> CName;
native func BwmsInkLayerGetWindow(layer: ref<IScriptable>) -> wref<IScriptable>;
native func BwmsInkLayerGetGameController(layer: ref<IScriptable>) -> wref<IScriptable>;
native func BwmsInkLayerGetControllerCount(layer: ref<IScriptable>) -> Int32;
native func BwmsInkLayerGetControllerAt(layer: ref<IScriptable>, index: Int32) -> wref<IScriptable>;
