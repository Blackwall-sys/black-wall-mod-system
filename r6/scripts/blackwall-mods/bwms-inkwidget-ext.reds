@addField(inkWidget) let m_bwmsLogicController: wref<inkLogicController>;

@addMethod(inkWidget)
public func BwmsAttachController(controller: ref<inkLogicController>) -> Void {
    this.m_bwmsLogicController = controller;
}

@addMethod(inkWidget)
public func BwmsGetController() -> ref<inkLogicController> {
    let result: ref<inkLogicController> = this.m_bwmsLogicController;
    return result;
}
