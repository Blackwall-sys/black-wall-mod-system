public class BwmsButton extends BwmsUIController {

    private let m_scale: Float;
    private let m_bg: ref<inkRectangle>;
    private let m_label: ref<inkText>;
    private let m_text: String;
    private let m_hovered: Bool;
    private let m_pressed: Bool;
    private let m_enabled: Bool;

    private let m_clickTarget: wref<IScriptable>;
    private let m_clickFn: CName;

    public static func Create(text: String, game: GameInstance) -> ref<BwmsButton> {
        let btn: ref<BwmsButton> = new BwmsButton();
        btn.m_text = text;
        btn.m_enabled = true;
        btn.m_scale = ScreenHelper.GetSmartScale(game);
        btn.Construct();
        return btn;
    }

    public static func CreateUnscaled(text: String) -> ref<BwmsButton> {
        let btn: ref<BwmsButton> = new BwmsButton();
        btn.m_text = text;
        btn.m_enabled = true;
        btn.m_scale = 1.0;
        btn.Construct();
        return btn;
    }

    public static func BaseWidth() -> Float = 320.0
    public static func BaseHeight() -> Float = 56.0
    public static func BasePadX() -> Float = 16.0
    public static func BasePadY() -> Float = 14.0

    private func Scale() -> Float {
        if this.m_scale <= 0.0 {
            return 1.0;
        }
        return this.m_scale;
    }

    public func SetBaseSize(width: Float, height: Float) -> Void {
        let k: Float = this.Scale();
        if IsDefined(this.m_bg) {
            this.m_bg.SetSize(width * k, height * k);
        }
        let root: ref<inkWidget> = this.GetRoot();
        if IsDefined(root) {
            root.SetSize(width * k, height * k);
        }
    }

    protected func OnCreate() -> ref<inkWidget> {
        let k: Float = this.Scale();
        let w: Float = BwmsButton.BaseWidth() * k;
        let h: Float = BwmsButton.BaseHeight() * k;
        let padX: Float = BwmsButton.BasePadX() * k;
        let padY: Float = BwmsButton.BasePadY() * k;

        let root: ref<inkCanvas> = new inkCanvas();
        root.SetName(n"BwmsButton");
        root.SetSize(w, h);
        root.SetInteractive(true);

        let bg: ref<inkRectangle> = new inkRectangle();
        bg.SetName(n"bg");
        bg.SetSize(w, h);
        bg.SetOpacity(0.25);
        bg.Reparent(root, -1);
        this.m_bg = bg;

        let label: ref<inkText> = new inkText();
        label.SetName(n"label");
        label.SetText(this.m_text);
        label.SetFitToContent(true);
        label.SetMargin(padX, padY, padX, padY);
        label.Reparent(root, -1);
        this.m_label = label;

        return root;
    }

    protected cb func OnInitialize() -> Bool {
        this.OnSelf(n"OnEnter", n"OnBtnEnter");
        this.OnSelf(n"OnLeave", n"OnBtnLeave");
        this.OnSelf(n"OnPress", n"OnBtnPress");
        this.OnSelf(n"OnRelease", n"OnBtnRelease");
        this.Repaint();
        return true;
    }

    public func SetText(text: String) -> Void {
        this.m_text = text;
        if IsDefined(this.m_label) {
            this.m_label.SetText(text);
        }
    }

    public func GetText() -> String {
        return this.m_text;
    }

    public func OnClick(target: ref<IScriptable>, functionName: CName) -> Void {
        this.m_clickTarget = target;
        this.m_clickFn = functionName;
    }

    public func SetEnabled(enabled: Bool) -> Void {
        this.m_enabled = enabled;
        let root: ref<inkWidget> = this.GetRoot();
        if IsDefined(root) {
            root.SetInteractive(enabled);
        }
        this.Repaint();
    }

    public func IsEnabled() -> Bool {
        return this.m_enabled;
    }

    public func IsHovered() -> Bool {
        return this.m_hovered;
    }

    protected cb func OnBtnEnter(evt: ref<inkPointerEvent>) -> Bool {
        this.m_hovered = true;
        this.Repaint();
        return true;
    }

    protected cb func OnBtnLeave(evt: ref<inkPointerEvent>) -> Bool {
        this.m_hovered = false;
        this.m_pressed = false;
        this.Repaint();
        return true;
    }

    protected cb func OnBtnPress(evt: ref<inkPointerEvent>) -> Bool {
        if !this.m_enabled {
            return false;
        }
        this.m_pressed = true;
        this.Repaint();
        return true;
    }

    protected cb func OnBtnRelease(evt: ref<inkPointerEvent>) -> Bool {
        let wasPressed: Bool = this.m_pressed;
        this.m_pressed = false;
        this.Repaint();
        if this.m_enabled && wasPressed && this.m_hovered {
            this.Fire();
        }
        return true;
    }

    private func Fire() -> Void {
        let target: ref<IScriptable> = this.m_clickTarget;
        if IsDefined(target) && NotEquals(this.m_clickFn, n"") {
            let root: ref<inkWidget> = this.GetRoot();
            if IsDefined(root) {
                root.CallCustomCallback(this.m_clickFn);
            }
        }
    }

    private func Repaint() -> Void {
        if !IsDefined(this.m_bg) {
            return;
        }
        let opacity: Float = 0.25;
        if !this.m_enabled {
            opacity = 0.10;
        } else {
            if this.m_pressed {
                opacity = 0.65;
            } else {
                if this.m_hovered {
                    opacity = 0.45;
                }
            }
        }
        this.m_bg.SetOpacity(opacity);
    }
}
