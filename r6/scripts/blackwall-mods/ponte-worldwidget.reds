native func BwmsInkWorldWidgetComponent(userData: ref<IScriptable>) -> ref<IScriptable>;
native func BwmsWidgetParent(widget: ref<IScriptable>) -> ref<IScriptable>;

@addMethod(worlduiIGameController)
public func GetWorldWidgetComponent() -> ref<IComponent> {
    let widget: ref<inkWidget> = this.GetRootWidget();
    let niveis: Int32 = 0;
    while IsDefined(widget) && niveis < 256 {
        let dados: ref<inkUserData> = widget.GetUserData(n"inkWorldWidgetInfos");
        if IsDefined(dados) {
            return BwmsInkWorldWidgetComponent(dados) as IComponent;
        }
        widget = BwmsWidgetParent(widget) as inkWidget;
        niveis += 1;
    }
    return null;
}
