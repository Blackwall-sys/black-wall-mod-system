native func BwmsQuestsSystemExecuteNode(sys: ref<QuestsSystem>, node: ref<IScriptable>, inputSocket: CName) -> Int32;

@addMethod(QuestsSystem)
public func BwmsExecuteNode(node: ref<IScriptable>, opt inputSocket: CName) -> Int32 {
    return BwmsQuestsSystemExecuteNode(this, node, inputSocket);
}
