native func BwmsInkWidgetRefSet(self: script_ref<inkWidgetRef>, widget: ref<inkWidget>) -> Void;

public abstract class BwmsWidgetRef {

    public static func Bind(target: script_ref<inkWidgetRef>, widget: ref<inkWidget>) -> Void {
        BwmsInkWidgetRefSet(target, widget);
    }

    public static func Of(widget: ref<inkWidget>) -> inkWidgetRef {
        let r: inkWidgetRef;
        BwmsInkWidgetRefSet(r, widget);
        return r;
    }

    public static func Text(widget: ref<inkText>) -> inkTextRef {
        let r: inkTextRef;
        BwmsInkWidgetRefSet(r, widget);
        return r;
    }

    public static func Image(widget: ref<inkImage>) -> inkImageRef {
        let r: inkImageRef;
        BwmsInkWidgetRefSet(r, widget);
        return r;
    }

    public static func Video(widget: ref<inkVideo>) -> inkVideoRef {
        let r: inkVideoRef;
        BwmsInkWidgetRefSet(r, widget);
        return r;
    }

    public static func Mask(widget: ref<inkMask>) -> inkMaskRef {
        let r: inkMaskRef;
        BwmsInkWidgetRefSet(r, widget);
        return r;
    }

    public static func Border(widget: ref<inkBorder>) -> inkBorderRef {
        let r: inkBorderRef;
        BwmsInkWidgetRefSet(r, widget);
        return r;
    }

    public static func Rectangle(widget: ref<inkRectangle>) -> inkRectangleRef {
        let r: inkRectangleRef;
        BwmsInkWidgetRefSet(r, widget);
        return r;
    }

    public static func Circle(widget: ref<inkCircle>) -> inkCircleRef {
        let r: inkCircleRef;
        BwmsInkWidgetRefSet(r, widget);
        return r;
    }

    public static func Shape(widget: ref<inkShape>) -> inkShapeRef {
        let r: inkShapeRef;
        BwmsInkWidgetRefSet(r, widget);
        return r;
    }

    public static func Canvas(widget: ref<inkCanvas>) -> inkCanvasRef {
        let r: inkCanvasRef;
        BwmsInkWidgetRefSet(r, widget);
        return r;
    }

    public static func Flex(widget: ref<inkFlex>) -> inkFlexRef {
        let r: inkFlexRef;
        BwmsInkWidgetRefSet(r, widget);
        return r;
    }

    public static func HorizontalPanel(widget: ref<inkHorizontalPanel>) -> inkHorizontalPanelRef {
        let r: inkHorizontalPanelRef;
        BwmsInkWidgetRefSet(r, widget);
        return r;
    }

    public static func VerticalPanel(widget: ref<inkVerticalPanel>) -> inkVerticalPanelRef {
        let r: inkVerticalPanelRef;
        BwmsInkWidgetRefSet(r, widget);
        return r;
    }

    public static func UniformGrid(widget: ref<inkUniformGrid>) -> inkUniformGridRef {
        let r: inkUniformGridRef;
        BwmsInkWidgetRefSet(r, widget);
        return r;
    }

    public static func ScrollArea(widget: ref<inkScrollArea>) -> inkScrollAreaRef {
        let r: inkScrollAreaRef;
        BwmsInkWidgetRefSet(r, widget);
        return r;
    }

    public static func Cache(widget: ref<inkCacheWidget>) -> inkCacheRef {
        let r: inkCacheRef;
        BwmsInkWidgetRefSet(r, widget);
        return r;
    }

    public static func VirtualCompound(widget: ref<inkVirtualCompoundWidget>) -> inkVirtualCompoundRef {
        let r: inkVirtualCompoundRef;
        BwmsInkWidgetRefSet(r, widget);
        return r;
    }
}
