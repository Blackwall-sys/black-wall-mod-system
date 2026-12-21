native func BwmsQuestPhaseGetRootGraph(sys: ref<QuestsSystem>) -> ref<IScriptable>;
native func BwmsQuestGraphNodeCount(graph: ref<IScriptable>, typeName: CName) -> Int32;
native func BwmsQuestGraphNodeAt(graph: ref<IScriptable>, typeName: CName, index: Int32) -> ref<IScriptable>;

@addMethod(QuestsSystem)
public func BwmsGetRootQuestGraph() -> ref<IScriptable> {
    return BwmsQuestPhaseGetRootGraph(this);
}

native func BwmsQuestNodeHandleField(node: ref<IScriptable>, offset: Int32) -> ref<IScriptable>;
native func BwmsQuestNodeArrayCount(node: ref<IScriptable>, offset: Int32, typeName: CName) -> Int32;
native func BwmsQuestNodeArrayAt(node: ref<IScriptable>, offset: Int32, typeName: CName, index: Int32) -> ref<IScriptable>;

public static func BwmsQuestSingleHandleFieldOffset() -> Int32 {
    return 72;
}

public static func BwmsQuestSpawnActionsOffset() -> Int32 {
    return 72;
}
