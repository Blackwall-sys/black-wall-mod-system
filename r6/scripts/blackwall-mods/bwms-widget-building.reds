public native func BwmsWidgetAttachTree(widget: ref<inkWidget>) -> Bool;

public native func BwmsWidgetAttachController(widget: ref<inkWidget>, controller: ref<inkLogicController>, secondary: Bool) -> Bool;

public native func BwmsWidgetConcluirInicializacao(controller: ref<inkLogicController>) -> Bool;

@addMethod(inkWidget)
public func BwmsAttachWidgetTree() -> Bool {
    let anexou: Bool = BwmsWidgetAttachTree(this);
    return anexou;
}

@addMethod(inkWidget)
public func BwmsBindController(controller: ref<inkLogicController>, opt secondary: Bool) -> Bool {
    let ligou: Bool = BwmsWidgetAttachController(this, controller, secondary);
    return ligou;
}
