public class BwmsTextInput extends BwmsUIController {
    private let m_editor: ref<BwmsTextEdit>;
    private let m_limiteDeTexto: Int32;
    private let m_measurer: ref<BwmsTextMeasurer>;
    private let m_content: ref<inkCanvas>;
    private let m_text: ref<inkText>;
    private let m_selection: ref<inkRectangle>;
    private let m_caret: ref<inkRectangle>;
    private let m_scroll: Float;
    private let m_caretX: Float;
    private let m_changeTarget: wref<IScriptable>;
    private let m_changeFn: CName;
    private let m_submitTarget: wref<IScriptable>;
    private let m_submitFn: CName;

    protected let m_frame: ref<inkCanvas>;
    protected let m_width: Float;
    protected let m_height: Float;
    protected let m_padding: Float;
    protected let m_fontSize: Int32;
    protected let m_focused: Bool;
    private let m_selectAllOnFocus: Bool;
    protected let m_hovered: Bool;
    protected let m_disabled: Bool;

    public static func CaretWidth() -> Float = 2.0

    public static func Create(width: Float, fontSize: Int32) -> ref<BwmsTextInput> {
        let input: ref<BwmsTextInput> = new BwmsTextInput();
        input.m_width = width;
        input.m_fontSize = fontSize;
        input.Construct();
        return input;
    }

    protected func OnCreate() -> ref<inkWidget> {
        if this.m_width <= 0.0 {
            this.m_width = 400.0;
        }
        if this.m_fontSize <= 0 {
            this.m_fontSize = 38;
        }
        if this.m_height <= 0.0 {
            this.m_height = Cast<Float>(this.m_fontSize) * 1.4;
        }
        this.m_editor = BwmsTextEdit.Abrir();

        let frame: ref<inkCanvas> = new inkCanvas();
        frame.SetName(n"bwms_text_input");
        frame.SetSize(new Vector2(this.m_width, this.m_height));
        frame.SetInteractive(true);
        frame.SetSupportFocus(true);

        let viewport: ref<inkScrollArea> = new inkScrollArea();
        viewport.SetName(n"bwms_viewport");
        viewport.SetAnchor(inkEAnchor.Fill);
        viewport.SetMargin(this.m_padding, 0.0, this.m_padding, 0.0);
        viewport.SetUseInternalMask(true);
        viewport.Reparent(frame);

        let content: ref<inkCanvas> = new inkCanvas();
        content.SetName(n"content");
        content.SetSize(new Vector2(this.m_width, this.m_height));
        content.Reparent(viewport);

        let selection: ref<inkRectangle> = new inkRectangle();
        selection.SetName(n"selection");
        selection.SetSize(new Vector2(0.0, this.m_height));
        selection.SetOpacity(0.35);
        selection.SetVisible(false);
        selection.Reparent(content);

        let text: ref<inkText> = new inkText();
        text.SetName(n"text");
        text.SetFontFamily(BwmsTextMeasurer.DefaultFont());
        text.SetFontSize(this.m_fontSize);
        text.SetHorizontalAlignment(textHorizontalAlignment.Left);
        text.SetVerticalAlignment(textVerticalAlignment.Center);
        text.SetAnchor(inkEAnchor.CenterLeft);
        text.SetAnchorPoint(new Vector2(0.0, 0.5));
        text.SetText("");
        text.Reparent(content);

        let caret: ref<inkRectangle> = new inkRectangle();
        caret.SetName(n"caret");
        caret.SetSize(new Vector2(BwmsTextInput.CaretWidth(), this.m_height));
        caret.SetVisible(false);
        caret.Reparent(content);

        this.m_frame = frame;
        this.m_content = content;
        this.m_selection = selection;
        this.m_text = text;
        this.m_caret = caret;
        this.DecorateFrame(frame);
        return frame;
    }

    protected cb func OnInitialize() -> Bool {
        this.OnSelf(n"OnBwmsInputKey", n"OnKey");
        this.OnSelf(n"OnFocusReceived", n"BwmsAoReceberFoco");
        this.OnSelf(n"OnFocusLost", n"BwmsAoPerderFoco");
        this.OnSelf(n"OnHoverOver", n"OnFrameHoverOver");
        this.OnSelf(n"OnHoverOut", n"OnFrameHoverOut");
        let measurer: ref<BwmsTextMeasurer> = BwmsTextMeasurer.Create();
        measurer.SetFont(BwmsTextMeasurer.DefaultFont(), this.m_fontSize);
        measurer.SetLetterCase(this.m_text.GetLetterCase());
        measurer.Mount(this.m_frame);
        measurer.OnReady(this, n"OnMeasured");
        this.m_measurer = measurer;
        this.OnStateChanged();
        return true;
    }

    protected cb func OnUninitialize() -> Bool {
        this.AtualizarFoco(false);
        this.m_selectAllOnFocus = false;
        if IsDefined(this.m_editor) {
            this.m_editor.Fechar();
            this.m_editor = null;
        }
        return true;
    }

    private func Editor() -> ref<BwmsTextEdit> {
        if !IsDefined(this.m_editor) {
            this.m_editor = BwmsTextEdit.Abrir();
            if this.m_limiteDeTexto > 0 {
                this.m_editor.DefinirLimite(this.m_limiteDeTexto);
            }
        }
        return this.m_editor;
    }

    protected func DecorateFrame(frame: ref<inkCanvas>) -> Void {}

    protected func OnStateChanged() -> Void {
        this.m_caret.SetVisible(this.m_focused && !this.m_disabled);
        if !this.m_focused || this.m_disabled {
            this.m_selection.SetVisible(false);
        }
    }

    public func Focus(controller: ref<inkGameController>) -> Void {
        if this.m_disabled || !IsDefined(controller) || !IsDefined(this.m_frame) {
            return;
        }
        this.m_frame.SetSupportFocus(true);
        controller.RequestSetFocus(this.m_frame);
        let foco: Int32 = BwmsInkSystemFocusIs(this.m_frame);
        if foco == 1 {
            this.AtualizarFoco(true);
        }
    }

    public func RequestSetFocus() -> Void {
        if !this.m_disabled && IsDefined(this.m_frame) && BwmsInkSystemSetFocus(this.m_frame) {
            this.AtualizarFoco(true);
        }
    }

    public func Blur(controller: ref<inkGameController>) -> Void {
        let foco: Int32 = BwmsInkSystemFocusIs(this.m_frame);
        if foco == 1 && IsDefined(controller) {
            controller.RequestSetFocus(null);
            foco = BwmsInkSystemFocusIs(this.m_frame);
        }
        if foco == -1 || foco == 0 {
            this.AtualizarFoco(false);
        }
    }

    protected cb func BwmsAoReceberFoco(evt: ref<inkEvent>) -> Bool {
        this.AtualizarFoco(true);
        return false;
    }

    protected cb func BwmsAoPerderFoco(evt: ref<inkEvent>) -> Bool {
        this.AtualizarFoco(false);
        return false;
    }

    protected func AtualizarFoco(focado: Bool) -> Void {
        if (focado && this.m_disabled) || Equals(this.m_focused, focado) {
            return;
        }
        this.m_focused = focado;
        this.OnStateChanged();
        if focado {
            this.LayoutSeMedido();
        }
    }

    public func SetDisabled(disabled: Bool) -> Void {
        this.m_disabled = disabled;
        if disabled {
            this.m_focused = false;
            this.m_hovered = false;
        }
        if IsDefined(this.m_frame) {
            if disabled {
                let foco: Int32 = BwmsInkSystemFocusIs(this.m_frame);
                if foco == 1 {
                    BwmsInkSystemResetFocus();
                }
            }
            this.m_frame.SetSupportFocus(!disabled);
        }
        this.OnStateChanged();
    }

    public func IsFocused() -> Bool {
        return this.m_focused;
    }

    public func IsHovered() -> Bool {
        return this.m_hovered;
    }

    public func SetWidth(width: Float) -> Void {
        if !(width > 0.0) || !IsDefined(this.m_frame) || !IsDefined(this.m_content) {
            return;
        }
        this.m_width = width;
        this.m_frame.SetWidth(width);
        this.m_content.SetWidth(width);
        this.LayoutSeMedido();
    }

    public func IsDisabled() -> Bool {
        return this.m_disabled;
    }

    protected cb func OnFrameHoverOver(evt: ref<inkPointerEvent>) -> Bool {
        this.m_hovered = !this.m_disabled;
        this.OnStateChanged();
        return false;
    }

    protected cb func OnFrameHoverOut(evt: ref<inkPointerEvent>) -> Bool {
        this.m_hovered = false;
        this.OnStateChanged();
        return false;
    }

    public func SetText(text: String) -> Void {
        this.DefinirTexto(text, false);
    }

    protected final func DefinirTexto(text: String, cursorNoInicio: Bool) -> Void {
        let editor: ref<BwmsTextEdit> = this.Editor();
        editor.DefinirTexto(text);
        if cursorNoInicio {
            editor.DefinirCursor(0);
        }
        this.Refresh();
    }

    public func SetMaxLength(maxLength: Int32) -> Void {
        let editor: ref<BwmsTextEdit> = this.Editor();
        this.m_limiteDeTexto = maxLength;
        let mudou: Int32 = editor.DefinirLimite(maxLength);
        if (mudou & BwmsTextEditMudou.Texto()) != 0 {
            this.Refresh();
        }
    }

    public func GetMaxLength() -> Int32 {
        return this.m_limiteDeTexto;
    }

    public func GetText() -> String {
        return this.Editor().Texto();
    }

    protected func DefinirCaixaVisual(caixa: textLetterCase) -> Void {
        if Equals(this.m_text.GetLetterCase(), caixa) {
            return;
        }
        this.m_text.SetLetterCase(caixa);
        this.m_measurer.SetLetterCase(caixa);
        this.m_measurer.Queue(this.GetText());
    }

    public func GetSelectedText() -> String {
        return this.Editor().TextoSelecionado();
    }

    public func GetCaretPosition() -> Int32 {
        return this.Editor().Cursor();
    }

    public func SetCaretPosition(position: Int32) -> Void {
        let mudou: Int32 = this.Editor().DefinirCursor(position);
        if mudou != 0 {
            this.LayoutSeMedido();
        }
    }

    public func PosicionarCursorNoClique(posicao: Vector2) -> Void {
        let texto: String = this.GetText();
        let limite: Int32 = this.Editor().Comprimento();
        if this.m_measurer.IsBusy() || this.m_measurer.Offset(texto, limite) < 0.0 {
            return;
        }
        let x: Float = WidgetUtils.GlobalToLocal(this.m_content, posicao).X;
        let inicio: Int32 = 0;
        while inicio < limite {
            let meio: Int32 = inicio + (limite - inicio) / 2;
            let esquerda: Float = this.m_measurer.Offset(texto, meio);
            let direita: Float = this.m_measurer.Offset(texto, meio + 1);
            if x <= (esquerda + direita) * 0.5 {
                limite = meio;
            } else {
                inicio = meio + 1;
            }
        }
        this.SetCaretPosition(inicio);
    }

    public func SetCaretToEnd() -> Void {
        let mudou: Int32 = this.Editor().Mover(BwmsTextEditMov.Fim(), false);
        if mudou != 0 {
            this.LayoutSeMedido();
        }
    }

    public func SetCaretToStart() -> Void {
        let mudou: Int32 = this.Editor().Mover(BwmsTextEditMov.Inicio(), false);
        if mudou != 0 {
            this.LayoutSeMedido();
        }
    }

    public func SelectAll() -> Void {
        if this.m_focused {
            this.SelecionarComCaretNoInicio();
            this.LayoutSeMedido();
        } else {
            this.m_selectAllOnFocus = true;
        }
    }

    private func SelecionarComCaretNoInicio() -> Void {
        let editor: ref<BwmsTextEdit> = this.Editor();
        editor.Mover(BwmsTextEditMov.Fim(), false);
        editor.Mover(BwmsTextEditMov.Inicio(), true);
        this.m_selectAllOnFocus = false;
    }

    public func GetSelectionStart() -> Int32 {
        return this.Editor().SelecaoInicio();
    }

    public func GetSelectionEnd() -> Int32 {
        return this.Editor().SelecaoFim();
    }

    public func GetCaretOffset() -> Float {
        return this.m_caretX;
    }

    public func GetScroll() -> Float {
        return this.m_scroll;
    }

    public func OnChange(target: ref<IScriptable>, functionName: CName) -> Void {
        this.m_changeTarget = target;
        this.m_changeFn = functionName;
    }

    public func OnSubmit(target: ref<IScriptable>, functionName: CName) -> Void {
        this.m_submitTarget = target;
        this.m_submitFn = functionName;
    }

    protected cb func OnKey(evt: ref<BwmsInkKeyEvent>) -> Bool {
        let action: Int32 = EnumInt(evt.GetAction());
        if action != 1 {
            return false;
        }
        let key: Int32 = EnumInt(evt.GetKey());
        let character: String = evt.GetCharacter();
        let isCharacter: Bool = evt.IsCharacter();
        let shift: Bool = evt.IsShiftDown();
        let ctrl: Bool = evt.IsControlDown();
        let handled: Bool = this.HandleKey(key, character, isCharacter, shift, ctrl);
        return handled;
    }

    protected func PrepararCaractere(caractere: String) -> String {
        return caractere;
    }

    public func HandleKey(key: Int32, character: String, isCharacter: Bool, shift: Bool, ctrl: Bool) -> Bool {
        if this.m_disabled {
            return false;
        }
        if this.m_focused && this.m_selectAllOnFocus {
            this.SelecionarComCaretNoInicio();
        }
        let handled: Bool = true;
        let changed: Int32 = 0;
        if ctrl && key == 65 {
            changed = this.Editor().SelecionarTudo();
        } else if ctrl && key == 67 {
            let selected: String = this.Editor().TextoSelecionado();
            if StrLen(selected) > 0 {
                BwmsSetClipboardText(selected);
            }
        } else if ctrl && key == 88 {
            let cut: String = this.Editor().Recortar();
            if StrLen(cut) > 0 {
                BwmsSetClipboardText(cut);
                changed = BwmsTextEditMudou.Texto() | BwmsTextEditMudou.Caret();
            }
        } else if ctrl && key == 86 {
            let pasted: String = BwmsInkSystemGetClipboardTextFull();
            if StrLen(pasted) > 0 {
                changed = this.Editor().Inserir(pasted);
            }
        } else if key == 8 {
            changed = this.Editor().Backspace();
        } else if key == 46 {
            changed = this.Editor().Delete();
        } else if key == 37 {
            changed = this.Editor().Mover(ctrl ? BwmsTextEditMov.PalavraEsquerda() : BwmsTextEditMov.Esquerda(), shift);
        } else if key == 39 {
            changed = this.Editor().Mover(ctrl ? BwmsTextEditMov.PalavraDireita() : BwmsTextEditMov.Direita(), shift);
        } else if key == 36 {
            changed = this.Editor().Mover(BwmsTextEditMov.Inicio(), shift);
        } else if key == 35 {
            changed = this.Editor().Mover(BwmsTextEditMov.Fim(), shift);
        } else if key == 13 {
            let target: ref<IScriptable> = this.m_submitTarget;
            if IsDefined(target) {
                BwmsCallMethod(target, this.m_submitFn);
            }
        } else if isCharacter && !ctrl {
            let caractere: String = this.PrepararCaractere(character);
            changed = this.Editor().Inserir(caractere);
        } else {
            handled = false;
        }
        let textChanged: Int32 = BwmsTextEditMudou.Texto();
        if (changed & textChanged) != 0 {
            this.Refresh();
        } else if changed != 0 {
            this.LayoutSeMedido();
        }
        return handled;
    }

    private func Refresh() -> Void {
        let text: String = this.Editor().Texto();
        this.m_text.SetText(text);
        this.m_measurer.Queue(text);
        let target: ref<IScriptable> = this.m_changeTarget;
        if IsDefined(target) {
            BwmsCallMethod(target, this.m_changeFn);
        }
    }

    protected cb func OnMeasured() -> Bool {
        this.LayoutSeMedido();
        return true;
    }

    private func LayoutSeMedido() -> Void {
        if this.m_focused && this.m_selectAllOnFocus {
            this.SelecionarComCaretNoInicio();
        }
        if this.m_measurer.IsBusy() {
            return;
        }
        this.Layout();
    }

    private func Layout() -> Void {
        let text: String = this.Editor().Texto();
        let cursor: Int32 = this.Editor().Cursor();
        let caretX: Float = this.m_measurer.Offset(text, cursor);
        if caretX < 0.0 {
            return;
        }
        let length: Int32 = this.Editor().Comprimento();
        let contentWidth: Float = this.m_measurer.Offset(text, length);
        let window: Float = this.m_width - 2.0 * this.m_padding;
        let scroll: Float = BwmsTextEditScroll(contentWidth, window, caretX, BwmsTextInput.CaretWidth(), this.m_scroll);
        this.m_scroll = scroll;
        this.m_caretX = caretX;
        this.m_content.SetTranslation(scroll, 0.0);
        this.m_caret.SetTranslation(caretX, 0.0);
        let hasSelection: Bool = this.Editor().TemSelecao();
        if hasSelection && this.m_focused && !this.m_disabled {
            let start: Float = this.m_measurer.Offset(text, this.Editor().SelecaoInicio());
            let end: Float = this.m_measurer.Offset(text, this.Editor().SelecaoFim());
            this.m_selection.SetTranslation(start, 0.0);
            this.m_selection.SetSize(new Vector2(end - start, this.m_height));
            this.m_selection.SetVisible(true);
        } else {
            this.m_selection.SetVisible(false);
        }
    }
}
