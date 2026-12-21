native func BwmsGetFlatFloat(path: TweakDBID) -> Float
native func BwmsGetRecordCount(className: String) -> Int32
native func BwmsGetRecordByIndex(className: String, index: Int32) -> ref<IScriptable>

native func BwmsGetRecordsArray(className: String, limit: Int32) -> array<ref<IScriptable>>
