@addMethod(inkUserData)
public native func GetWorldWidgetComponent() -> wref<IComponent>

public abstract class BwmsWorldWidget {

    public static func InfosKey() -> CName = n"inkWorldWidgetInfos"

    public static func ComponentOf(widget: ref<inkWidget>) -> wref<IComponent> {
        let vazio: wref<IComponent>;
        if !IsDefined(widget) {
            return vazio;
        }
        let data: ref<inkUserData> = widget.GetUserData(BwmsWorldWidget.InfosKey());
        if !IsDefined(data) {
            return vazio;
        }
        return data.GetWorldWidgetComponent();
    }

    public static func IsWorldWidget(widget: ref<inkWidget>) -> Bool {
        return IsDefined(BwmsWorldWidget.ComponentOf(widget));
    }

    public static func ComponentNameOf(widget: ref<inkWidget>) -> CName {
        let comp: wref<IComponent> = BwmsWorldWidget.ComponentOf(widget);
        if !IsDefined(comp) {
            return n"";
        }
        return comp.GetName();
    }
}
