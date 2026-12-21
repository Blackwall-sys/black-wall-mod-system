public abstract class inkComponent extends inkLogicController {
    private let m_bwmsRaizForte: ref<inkWidget>;
    private let m_bwmsRaiz: wref<inkWidget>;
    private let m_bwmsCriado: Bool;

    protected cb func OnCreate() -> ref<inkWidget> {
        return null;
    }

    private func BwmsMontar() -> Void {
        if this.m_bwmsCriado {
            return;
        }
        this.m_bwmsCriado = true;
        let raiz: ref<inkWidget> = this.OnCreate();
        if !IsDefined(raiz) {
            return;
        }
        this.m_bwmsRaizForte = raiz;
        this.m_bwmsRaiz = raiz;
        let ligou: Bool = BwmsWidgetAttachController(raiz, this, false);
    }

    public func Reparent(newParent: wref<inkCompoundWidget>) -> Void {
        this.BwmsPendurar(newParent, -1);
    }

    public func Reparent(newParent: wref<inkCompoundWidget>, index: Int32) -> Void {
        this.BwmsPendurar(newParent, index);
    }

    private func BwmsPendurar(pai: wref<inkCompoundWidget>, indice: Int32) -> Void {
        this.BwmsMontar();
        let raiz: ref<inkWidget> = this.m_bwmsRaiz;
        if !IsDefined(raiz) || !IsDefined(pai) {
            return;
        }
        raiz.Reparent(pai, indice);
        this.m_bwmsRaizForte = null;
    }

    public func GetRootWidget() -> wref<inkWidget> {
        this.BwmsMontar();
        return this.m_bwmsRaiz;
    }

    public func GetRootCompoundWidget() -> wref<inkCompoundWidget> {
        return this.GetRootWidget() as inkCompoundWidget;
    }

    public func IsAttached() -> Bool {
        let raiz: ref<inkWidget> = this.m_bwmsRaiz;
        return IsDefined(raiz) && !IsDefined(this.m_bwmsRaizForte);
    }

    public func RegisterToCallback(eventName: CName, object: ref<IScriptable>, functionName: CName) -> Void {
        let raiz: ref<inkWidget> = this.m_bwmsRaiz;
        if IsDefined(raiz) {
            raiz.RegisterToCallback(eventName, object, functionName);
        }
    }

    public func UnregisterFromCallback(eventName: CName, object: ref<IScriptable>, functionName: CName) -> Void {
        let raiz: ref<inkWidget> = this.m_bwmsRaiz;
        if IsDefined(raiz) {
            raiz.UnregisterFromCallback(eventName, object, functionName);
        }
    }
}
