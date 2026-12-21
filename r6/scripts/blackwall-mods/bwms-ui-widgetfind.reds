public abstract class BwmsWidgetFind {

    public static func MaxNodes() -> Int32 = 4096

    public static func CollectByType(root: ref<inkWidget>, typeName: CName,
                                     out found: array<wref<inkLogicController>>) -> Int32 {
        ArrayClear(found);
        if !IsDefined(root) {
            return 0;
        }
        let pending: array<wref<inkWidget>>;
        ArrayPush(pending, root);
        let visited: Int32 = 0;

        while ArraySize(pending) > 0 && visited < BwmsWidgetFind.MaxNodes() {
            let last: Int32 = ArraySize(pending) - 1;
            let current: wref<inkWidget> = pending[last];
            ArrayErase(pending, last);
            visited += 1;
            if IsDefined(current) {
                BwmsWidgetFind.CollectFromWidget(current, typeName, found);

                let container: ref<inkCompoundWidget> = current as inkCompoundWidget;
                if IsDefined(container) {
                    let count: Int32 = container.GetNumChildren();
                    let i: Int32 = 0;
                    while i < count {
                        let child: wref<inkWidget> = container.GetWidgetByIndex(i);
                        if IsDefined(child) {
                            ArrayPush(pending, child);
                        }
                        i += 1;
                    }
                }
            }
        }
        return ArraySize(found);
    }

    public static func FirstByType(root: ref<inkWidget>, typeName: CName) -> wref<inkLogicController> {
        let all: array<wref<inkLogicController>>;
        if BwmsWidgetFind.CollectByType(root, typeName, all) > 0 {
            return all[0];
        }
        let empty: wref<inkLogicController>;
        return empty;
    }

    public static func IsUnder(root: ref<inkWidget>, target: ref<inkWidget>) -> Bool {
        if !IsDefined(root) || !IsDefined(target) {
            return false;
        }
        let pending: array<wref<inkWidget>>;
        ArrayPush(pending, root);
        let visited: Int32 = 0;

        while ArraySize(pending) > 0 && visited < BwmsWidgetFind.MaxNodes() {
            let last: Int32 = ArraySize(pending) - 1;
            let current: wref<inkWidget> = pending[last];
            ArrayErase(pending, last);
            visited += 1;
            if IsDefined(current) {
                if current == target {
                    return true;
                }
                let container: ref<inkCompoundWidget> = current as inkCompoundWidget;
                if IsDefined(container) {
                    let count: Int32 = container.GetNumChildren();
                    let i: Int32 = 0;
                    while i < count {
                        let child: wref<inkWidget> = container.GetWidgetByIndex(i);
                        if IsDefined(child) {
                            ArrayPush(pending, child);
                        }
                        i += 1;
                    }
                }
            }
        }
        return false;
    }

    public static func CountNodes(root: ref<inkWidget>) -> Int32 {
        if !IsDefined(root) {
            return 0;
        }
        let pending: array<wref<inkWidget>>;
        ArrayPush(pending, root);
        let visited: Int32 = 0;
        while ArraySize(pending) > 0 && visited < BwmsWidgetFind.MaxNodes() {
            let last: Int32 = ArraySize(pending) - 1;
            let current: wref<inkWidget> = pending[last];
            ArrayErase(pending, last);
            visited += 1;
            let container: ref<inkCompoundWidget> = current as inkCompoundWidget;
            if IsDefined(container) {
                let count: Int32 = container.GetNumChildren();
                let i: Int32 = 0;
                while i < count {
                    let child: wref<inkWidget> = container.GetWidgetByIndex(i);
                    if IsDefined(child) {
                        ArrayPush(pending, child);
                    }
                    i += 1;
                }
            }
        }
        return visited;
    }

    public static func Parent(widget: ref<inkWidget>) -> ref<inkWidget> {
        if !IsDefined(widget) {
            return null;
        }
        return widget.GetParentWidget();
    }

    public static func Root(widget: ref<inkWidget>) -> ref<inkWidget> {
        let atual: ref<inkWidget> = widget;
        let passos: Int32 = 0;
        while IsDefined(atual) && passos < BwmsWidgetFind.MaxNodes() {
            let pai: ref<inkWidget> = atual.GetParentWidget();
            if !IsDefined(pai) {
                return atual;
            }
            atual = pai;
            passos += 1;
        }
        return atual;
    }

    public static func Depth(widget: ref<inkWidget>) -> Int32 {
        let atual: ref<inkWidget> = widget;
        let n: Int32 = 0;
        while IsDefined(atual) && n < BwmsWidgetFind.MaxNodes() {
            let pai: ref<inkWidget> = atual.GetParentWidget();
            if !IsDefined(pai) {
                return n;
            }
            atual = pai;
            n += 1;
        }
        return n;
    }

    public static func IsMounted(widget: ref<inkWidget>) -> Bool {
        if !IsDefined(widget) {
            return false;
        }
        return IsDefined(widget.GetParentWidget());
    }

    public static func FirstAncestorOfType(widget: ref<inkWidget>, typeName: CName) -> ref<inkWidget> {
        let atual: ref<inkWidget> = BwmsWidgetFind.Parent(widget);
        let passos: Int32 = 0;
        while IsDefined(atual) && passos < BwmsWidgetFind.MaxNodes() {
            if atual.IsA(typeName) {
                return atual;
            }
            atual = atual.GetParentWidget();
            passos += 1;
        }
        return null;
    }

    private static func CollectFromWidget(widget: wref<inkWidget>, typeName: CName,
                                          out found: array<wref<inkLogicController>>) -> Void {
        let vanilla: array<wref<inkLogicController>> = widget.GetControllers();
        for ctrl in vanilla {
            if IsDefined(ctrl) && ctrl.IsA(typeName) && !ArrayContains(found, ctrl) {
                ArrayPush(found, ctrl);
            }
        }
        let attached: ref<inkLogicController> = widget.BwmsGetController();
        if IsDefined(attached) && attached.IsA(typeName) {
            let asWeak: wref<inkLogicController> = attached;
            if !ArrayContains(found, asWeak) {
                ArrayPush(found, asWeak);
            }
        }
    }
}
