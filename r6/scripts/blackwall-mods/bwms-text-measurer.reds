public class BwmsTextMeasurer extends BwmsUIController {
    private let m_shadow: ref<inkText>;
    private let m_tick: ref<inkAnimProxy>;
    private let m_widths: ref<inkStringMap>;
    private let m_queue: array<String>;
    private let m_current: String;
    private let m_readyTarget: wref<IScriptable>;
    private let m_readyFn: CName;
    private let m_font: String;
    private let m_fontSize: Int32;
    private let m_ticks: Int32;
    private let m_splitText: String;
    private let m_chars: array<String>;
    private let m_prefix: array<Float>;

    public func TickCount() -> Int32 {
        return this.m_ticks;
    }

    public static func DefaultFont() -> String = "base\\gameplay\\gui\\fonts\\raj\\raj.inkfontfamily"
    public static func SpaceProbe() -> String = "M M"

    public static func Create() -> ref<BwmsTextMeasurer> {
        let m: ref<BwmsTextMeasurer> = new BwmsTextMeasurer();
        m.Construct();
        return m;
    }

    protected func OnCreate() -> ref<inkWidget> {
        if Equals(this.m_font, "") {
            this.m_font = BwmsTextMeasurer.DefaultFont();
            this.m_fontSize = 38;
        }
        if !IsDefined(this.m_widths) {
            this.m_widths = new inkStringMap();
        }
        let shadow: ref<inkText> = new inkText();
        shadow.SetName(n"bwmsTextMeasurerShadow");
        shadow.SetFontFamily(this.m_font);
        shadow.SetFontSize(this.m_fontSize);
        shadow.SetVisible(false);
        shadow.SetAffectsLayoutWhenHidden(true);
        shadow.SetHorizontalAlignment(textHorizontalAlignment.Left);
        shadow.SetVerticalAlignment(textVerticalAlignment.Center);
        this.m_shadow = shadow;
        return shadow;
    }

    public static func TickPeriod() -> Float = 0.0166

    private func EnsureTick() -> Void {
        if IsDefined(this.m_tick) || !IsDefined(this.m_shadow) {
            return;
        }
        let fade: ref<inkAnimTransparency> = new inkAnimTransparency();
        fade.SetStartTransparency(1.0);
        fade.SetEndTransparency(1.0);
        fade.SetDuration(BwmsTextMeasurer.TickPeriod());
        let def: ref<inkAnimDef> = new inkAnimDef();
        def.AddInterpolator(fade);
        let options: inkAnimOptions;
        options.loopType = inkanimLoopType.Cycle;
        options.loopInfinite = true;
        this.m_tick = this.m_shadow.PlayAnimationWithOptions(def, options);
        if IsDefined(this.m_tick) {
            this.m_tick.RegisterToCallback(inkanimEventType.OnEndLoop, this, n"OnMeasureTick");
        }
    }

    public func SetFont(family: String, size: Int32) -> Void {
        this.m_font = family;
        this.m_fontSize = size;
        this.m_widths.Clear();
        ArrayClear(this.m_prefix);
        if IsDefined(this.m_shadow) {
            this.m_shadow.SetFontFamily(family);
            this.m_shadow.SetFontSize(size);
        }
    }

    public func SetLetterCase(caixa: textLetterCase) -> Void {
        if Equals(this.m_shadow.GetLetterCase(), caixa) {
            return;
        }
        this.m_shadow.SetLetterCase(caixa);
        this.m_widths.Clear();
        ArrayClear(this.m_prefix);
        ArrayClear(this.m_queue);
        this.PausarMedicao();
    }

    public func OnReady(target: ref<IScriptable>, functionName: CName) -> Void {
        this.m_readyTarget = target;
        this.m_readyFn = functionName;
    }

    public func IsBusy() -> Bool {
        return NotEquals(this.m_current, "") || ArraySize(this.m_queue) > 0;
    }

    public func Knows(char: String) -> Bool {
        return this.m_widths.KeyExist(char);
    }

    public func Width(char: String) -> Float {
        let known: Bool = this.m_widths.KeyExist(char);
        if !known {
            return -1.0;
        }
        let stored: Uint64 = this.m_widths.Get(char);
        return Cast<Float>(stored) / 1000.0;
    }

    public func Queue(text: String) -> Int32 {
        this.Split(text);
        let count: Int32 = ArraySize(this.m_chars);
        let added: Int32 = 0;
        let i: Int32 = 0;
        while i < count {
            let char: String = this.m_chars[i];
            if !this.Knows(char) && !this.InQueue(char) {
                ArrayPush(this.m_queue, char);
                added += 1;
            }
            i += 1;
        }
        let space: Bool = this.InQueue(" ");
        if space && !this.Knows("M") && NotEquals(this.m_current, "M") {
            if !ArrayRemove(this.m_queue, "M") {
                added += 1;
            }
            ArrayInsert(this.m_queue, 0, "M");
        }
        if !this.IsBusy() {
            this.NotifyReady();
        } else {
            if Equals(this.m_current, "") {
                this.Advance();
            }
        }
        return added;
    }

    public func Offset(text: String, position: Int32) -> Float {
        this.Split(text);
        if ArraySize(this.m_prefix) == 0 {
            this.SumWidths();
        }
        let limit: Int32 = Min(position, ArraySize(this.m_chars));
        if limit <= 0 {
            return 0.0;
        }
        if limit >= ArraySize(this.m_prefix) {
            return -1.0;
        }
        return this.m_prefix[limit];
    }

    private func Split(text: String) -> Void {
        if Equals(text, this.m_splitText) {
            return;
        }
        let count: Int32 = BwmsUTF8Split(text);
        ArrayClear(this.m_chars);
        let i: Int32 = 0;
        while i < count {
            let char: String = BwmsUTF8SplitChar(i);
            ArrayPush(this.m_chars, char);
            i += 1;
        }
        this.m_splitText = text;
        ArrayClear(this.m_prefix);
    }

    private func SumWidths() -> Void {
        let total: Float = 0.0;
        ArrayPush(this.m_prefix, total);
        let i: Int32 = 0;
        let count: Int32 = ArraySize(this.m_chars);
        while i < count {
            let w: Float = this.Width(this.m_chars[i]);
            if w < 0.0 {
                return;
            }
            total += w;
            ArrayPush(this.m_prefix, total);
            i += 1;
        }
    }

    private func InQueue(char: String) -> Bool {
        if Equals(this.m_current, char) {
            return true;
        }
        let i: Int32 = 0;
        let n: Int32 = ArraySize(this.m_queue);
        while i < n {
            if Equals(this.m_queue[i], char) {
                return true;
            }
            i += 1;
        }
        return false;
    }

    private func PausarMedicao() -> Void {
        this.m_current = "";
        this.m_shadow.SetText("");
        if IsDefined(this.m_tick) {
            this.m_tick.Pause();
        }
    }

    private func Advance() -> Void {
        if ArraySize(this.m_queue) == 0 {
            this.PausarMedicao();
            this.NotifyReady();
            return;
        }
        let next: String = this.m_queue[0];
        ArrayErase(this.m_queue, 0);
        this.m_current = next;
        if Equals(next, " ") {
            this.m_shadow.SetText(BwmsTextMeasurer.SpaceProbe());
        } else {
            this.m_shadow.SetText(next);
        }
        this.EnsureTick();
        this.m_tick.Resume();
    }

    protected cb func OnMeasureTick(anim: ref<inkAnimProxy>) -> Bool {
        this.m_ticks += 1;
        if Equals(this.m_current, "") {
            if IsDefined(this.m_tick) {
                this.m_tick.Pause();
            }
            return true;
        }
        let tamanho: Vector2 = this.m_shadow.GetDesiredSize();
        let width: Float = tamanho.X;
        if width < 0.01 {
            return true;
        }
        if Equals(this.m_current, " ") {
            width -= 2.0 * this.Width("M");
        }
        if width < 0.0 {
            width = 0.0;
        }
        let stored: Uint64 = Cast<Uint64>(width * 1000.0);
        if this.m_widths.KeyExist(this.m_current) {
            this.m_widths.Set(this.m_current, stored);
        } else {
            this.m_widths.Insert(this.m_current, stored);
        }
        ArrayClear(this.m_prefix);
        this.Advance();
        return true;
    }

    private func NotifyReady() -> Void {
        let target: ref<IScriptable> = this.m_readyTarget;
        if IsDefined(target) {
            BwmsCallMethod(target, this.m_readyFn);
        }
    }
}

native func BwmsUTF8Split(s: String) -> Int32
native func BwmsUTF8SplitChar(index: Int32) -> String
