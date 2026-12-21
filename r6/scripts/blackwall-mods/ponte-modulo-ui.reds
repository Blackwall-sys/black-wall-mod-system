module Codeware.UI

public abstract class inkCustomController extends inkLogicController {
    private let m_bwmsRaizForte: ref<inkWidget>;
    private let m_bwmsRaiz: wref<inkWidget>;
    private let m_bwmsCriado: Bool;
    private let m_bwmsControladorDoJogo: wref<inkGameController>;

    protected cb func OnCreate() -> Void {}

    protected func OnReparent(parent: ref<inkCompoundWidget>) -> Void {}

    public func CreateInstance() -> Void {
        if this.m_bwmsCriado {
            return;
        }
        this.m_bwmsCriado = true;
        this.OnCreate();
    }

    public func SetRootWidget(root: ref<inkWidget>) -> Void {
        if !IsDefined(root) {
            return;
        }
        this.m_bwmsRaizForte = root;
        this.m_bwmsRaiz = root;
        let ligou: Bool = BwmsWidgetAttachController(root, this, false);
    }

    public func GetRootWidget() -> wref<inkWidget> {
        return this.m_bwmsRaiz;
    }

    public func GetRootCompoundWidget() -> wref<inkCompoundWidget> {
        return this.m_bwmsRaiz as inkCompoundWidget;
    }

    public func GetContainerWidget() -> wref<inkCompoundWidget> {
        return this.m_bwmsRaiz as inkCompoundWidget;
    }

    public func GetGame() -> GameInstance {
        let jogo: GameInstance = BwmsSessionGame();
        return jogo;
    }

    public func SetName(name: CName) -> Void {
        let raiz: ref<inkWidget> = this.m_bwmsRaiz;
        if IsDefined(raiz) {
            raiz.SetName(name);
        }
    }

    public func IsAttached() -> Bool {
        let raiz: ref<inkWidget> = this.m_bwmsRaiz;
        return IsDefined(raiz) && !IsDefined(this.m_bwmsRaizForte);
    }

    public func Reparent(parent: wref<inkCompoundWidget>) -> Void {
        this.BwmsPendurar(parent, -1);
    }

    public func Reparent(parent: wref<inkCompoundWidget>, index: Int32) -> Void {
        this.BwmsPendurar(parent, index);
    }

    public func Reparent(parent: wref<inkCompoundWidget>, gameController: ref<inkGameController>) -> Void {
        this.m_bwmsControladorDoJogo = gameController;
        this.BwmsPendurar(parent, -1);
    }

    public func GetGameController() -> wref<inkGameController> {
        return this.m_bwmsControladorDoJogo;
    }

    public func Reparent(parent: ref<inkCustomController>) -> Void {
        if !IsDefined(parent) {
            return;
        }
        this.BwmsPendurar(parent.GetContainerWidget(), -1);
        parent.BwmsFilhoAnexado(this);
    }

    public func BwmsFilhoAnexado(filho: ref<inkCustomController>) -> Void {}

    protected func BwmsPendurar(pai: wref<inkCompoundWidget>, indice: Int32) -> Void {
        this.CreateInstance();
        let raiz: ref<inkWidget> = this.m_bwmsRaiz;
        if !IsDefined(raiz) || !IsDefined(pai) {
            return;
        }
        raiz.Reparent(pai, indice);
        this.m_bwmsRaizForte = null;
        this.OnReparent(pai);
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

public class SimpleButton extends inkCustomController {
    protected let m_root: wref<inkCompoundWidget>;
    protected let m_bg: wref<inkImage>;
    protected let m_frame: wref<inkImage>;
    protected let m_label: wref<inkText>;
    private let m_bwmsDesabilitado: Bool;

    public static func Create() -> ref<SimpleButton> {
        let botao: ref<SimpleButton> = new SimpleButton();
        botao.CreateInstance();
        return botao;
    }

    protected cb func OnCreate() -> Void {
        this.CreateWidgets();
    }

    protected func CreateWidgets() -> Void {
        let raiz: ref<inkCanvas> = new inkCanvas();
        raiz.SetName(n"button");
        raiz.SetSize(Vector2(360.0, 72.0));
        raiz.SetInteractive(true);

        let fundo: ref<inkImage> = SimpleButton.BwmsCamadaDoBotao(n"bg", n"cell_bg", n"MainColors.Fullscreen_PrimaryBackgroundDarkest", 0.8);
        fundo.Reparent(raiz);
        let moldura: ref<inkImage> = SimpleButton.BwmsCamadaDoBotao(n"frame", n"cell_fg", n"MainColors.Red", 0.6);
        moldura.Reparent(raiz);

        let rotulo: ref<inkText> = new inkText();
        rotulo.SetName(n"label");
        rotulo.SetFontFamily(BwmsTextMeasurer.DefaultFont());
        rotulo.SetFontStyle(n"Medium");
        rotulo.SetFontSize(38);
        rotulo.SetLetterCase(textLetterCase.UpperCase);
        rotulo.SetStyle(r"base\\gameplay\\gui\\common\\main_colors.inkstyle");
        rotulo.BindProperty(n"tintColor", n"MainColors.Red");
        rotulo.SetAnchor(inkEAnchor.Centered);
        rotulo.SetAnchorPoint(Vector2(0.5, 0.5));
        rotulo.SetHorizontalAlignment(textHorizontalAlignment.Center);
        rotulo.SetVerticalAlignment(textVerticalAlignment.Center);
        rotulo.SetInteractive(false);
        rotulo.Reparent(raiz);

        this.m_root = raiz;
        this.m_bg = fundo;
        this.m_frame = moldura;
        this.m_label = rotulo;
        raiz.RegisterToCallback(n"OnHoverOver", this, n"BwmsBotaoSobre");
        raiz.RegisterToCallback(n"OnHoverOut", this, n"BwmsBotaoFora");
        this.SetRootWidget(raiz);
    }

    private static func BwmsCamadaDoBotao(nome: CName, parte: CName, cor: CName, opacidade: Float) -> ref<inkImage> {
        let imagem: ref<inkImage> = new inkImage();
        imagem.SetName(nome);
        imagem.SetAtlasResource(r"base\\gameplay\\gui\\common\\shapes\\atlas_shapes_sync.inkatlas");
        imagem.SetTexturePart(parte);
        imagem.SetStyle(r"base\\gameplay\\gui\\common\\main_colors.inkstyle");
        imagem.BindProperty(n"tintColor", cor);
        imagem.SetAnchor(inkEAnchor.Fill);
        imagem.SetInteractive(false);
        let noveFatias: Bool = BwmsImageNineSlice(imagem, 50.0, 30.0, 100.0, 30.0);
        imagem.SetOpacity(opacidade);
        return imagem;
    }

    public func SetText(text: String) -> Void {
        let rotulo: ref<inkText> = this.m_label;
        if IsDefined(rotulo) {
            rotulo.SetText(text);
        }
    }

    public func GetText() -> String {
        let rotulo: ref<inkText> = this.m_label;
        return IsDefined(rotulo) ? rotulo.GetText() : "";
    }

    public func SetDisabled(disabled: Bool) -> Void {
        this.m_bwmsDesabilitado = disabled;
        let raiz: ref<inkWidget> = this.m_root;
        if IsDefined(raiz) {
            raiz.SetOpacity(disabled ? 0.35 : 1.0);
        }
    }

    public func IsEnabled() -> Bool {
        return !this.m_bwmsDesabilitado;
    }

    public func IsDisabled() -> Bool {
        return this.m_bwmsDesabilitado;
    }

    protected cb func BwmsBotaoSobre(evt: ref<inkPointerEvent>) -> Bool {
        let fundo: ref<inkImage> = this.m_bg;
        if IsDefined(fundo) && !this.m_bwmsDesabilitado {
            fundo.BindProperty(n"tintColor", n"MainColors.Red");
            fundo.SetOpacity(0.25);
        }
        return false;
    }

    protected cb func BwmsBotaoFora(evt: ref<inkPointerEvent>) -> Bool {
        let fundo: ref<inkImage> = this.m_bg;
        if IsDefined(fundo) {
            fundo.BindProperty(n"tintColor", n"MainColors.Fullscreen_PrimaryBackgroundDarkest");
            fundo.SetOpacity(0.8);
        }
        return false;
    }
}

public class HubTextInput extends inkCustomController {
    protected let m_root: wref<inkCompoundWidget>;
    protected let m_frame: wref<inkImage>;
    protected let m_hover: wref<inkImage>;
    protected let m_focus: wref<inkImage>;
    private let m_bwmsCampo: ref<BwmsCampoDaPonte>;

    public static func Create() -> ref<HubTextInput> {
        let campo: ref<HubTextInput> = new HubTextInput();
        campo.CreateInstance();
        return campo;
    }

    protected cb func OnCreate() -> Void {
        this.CreateWidgets();
    }

    protected func CreateWidgets() -> Void {
        let campo: ref<BwmsCampoDaPonte> = BwmsCampoDaPonte.Novo(600.0);
        campo.OnChange(this, n"BwmsAoMudar");
        let moldura: ref<inkCompoundWidget> = campo.GetRoot() as inkCompoundWidget;
        this.m_bwmsCampo = campo;
        this.m_root = moldura;
        this.m_frame = moldura.GetWidgetByPathName(n"hub_frame") as inkImage;
        this.m_hover = moldura.GetWidgetByPathName(n"hub_hover") as inkImage;
        this.m_focus = moldura.GetWidgetByPathName(n"hub_focus") as inkImage;
        this.SetRootWidget(moldura);
        this.RegisterToCallback(n"OnRelease", this, n"BwmsAoClicarNoCampo");
    }

    protected cb func BwmsAoClicarNoCampo(evento: ref<inkPointerEvent>) -> Bool {
        if !this.IsEnabled() || evento.IsHandled() || !(evento.IsAction(n"mouse_left") || evento.IsAction(n"click")) {
            return false;
        }
        if !this.IsFocused() {
            this.RequestSetFocus();
        }
        if !this.IsFocused() {
            return false;
        }
        this.m_bwmsCampo.PosicionarCursorNoClique(evento.GetScreenSpacePosition());
        evento.Handle();
        return true;
    }

    public func BwmsAoMudar() -> Void {
        this.CallCustomCallback(n"OnInput");
    }

    public func GetName() -> CName {
        let raiz: ref<inkWidget> = this.GetRootWidget();
        return IsDefined(raiz) ? raiz.GetName() : n"";
    }

    public func SetText(text: String) -> Void {
        this.m_bwmsCampo.SetText(text);
    }

    public func GetText() -> String {
        return this.m_bwmsCampo.GetText();
    }

    public func GetDefaultText() -> String {
        return this.m_bwmsCampo.GetDefaultText();
    }

    public func SetDefaultText(text: String) -> Void {
        this.m_bwmsCampo.DefinirDica(text);
    }

    public func GetMaxLength() -> Int32 {
        return this.m_bwmsCampo.GetMaxLength();
    }

    public func SetMaxLength(maxLength: Int32) -> Void {
        this.m_bwmsCampo.SetMaxLength(maxLength);
    }

    public func GetWidth() -> Float {
        let raiz: ref<inkWidget> = this.GetRootWidget();
        return IsDefined(raiz) ? raiz.GetWidth() : 0.0;
    }

    public func SetWidth(width: Float) -> Void {
        if IsDefined(this.m_bwmsCampo) {
            this.m_bwmsCampo.SetWidth(width);
        }
    }

    public func SetCaretToEnd() -> Void {
        if IsDefined(this.m_bwmsCampo) {
            this.m_bwmsCampo.SetCaretToEnd();
        }
    }

    public func GetCaretPosition() -> Int32 {
        if IsDefined(this.m_bwmsCampo) {
            return this.m_bwmsCampo.GetCaretPosition();
        }
        return 0;
    }

    public func SetCaretPosition(position: Int32) -> Void {
        if IsDefined(this.m_bwmsCampo) {
            this.m_bwmsCampo.SetCaretPosition(position);
        }
    }

    public func SetCaretToStart() -> Void {
        if IsDefined(this.m_bwmsCampo) {
            this.m_bwmsCampo.SetCaretToStart();
        }
    }

    public func SelectAll() -> Void {
        if IsDefined(this.m_bwmsCampo) {
            this.m_bwmsCampo.SelectAll();
        }
    }

    public func RequestSetFocus() -> Void {
        if !IsDefined(this.m_bwmsCampo) {
            return;
        }
        let controller: ref<inkGameController> = this.GetGameController();
        let widget: ref<inkWidget> = this.GetRootWidget();
        while !IsDefined(controller) && IsDefined(widget) {
            widget = BwmsWidgetParent(widget) as inkWidget;
            if IsDefined(widget) {
                let custom: ref<inkCustomController> = widget.GetController() as inkCustomController;
                if IsDefined(custom) {
                    controller = custom.GetGameController();
                }
            }
        }
        if IsDefined(controller) {
            this.BwmsFocus(controller);
        } else {
            this.m_bwmsCampo.RequestSetFocus();
        }
    }

    public func GetLetterCase() -> textLetterCase {
        return this.m_bwmsCampo.GetLetterCase();
    }

    public func SetLetterCase(letterCase: textLetterCase) -> Void {
        this.m_bwmsCampo.DefinirCaixa(letterCase);
    }

    public func IsHovered() -> Bool {
        return this.IsEnabled() && this.m_bwmsCampo.IsHovered();
    }

    public func IsFocused() -> Bool {
        return this.IsEnabled() && this.m_bwmsCampo.IsFocused();
    }

    public func IsDisabled() -> Bool {
        return IsDefined(this.m_bwmsCampo) && this.m_bwmsCampo.IsDisabled();
    }

    public func IsEnabled() -> Bool {
        return IsDefined(this.m_bwmsCampo) && !this.m_bwmsCampo.IsDisabled();
    }

    public func SetDisabled(disabled: Bool) -> Void {
        this.m_bwmsCampo.SetDisabled(disabled);
    }

    public func BwmsFocus(controller: ref<inkGameController>) -> Void {
        this.m_bwmsCampo.Focus(controller);
    }
}

class BwmsCampoDaPonte extends BwmsHubTextInput {
    private let m_bwmsDica: wref<inkText>;
    private let m_bwmsCaixa: textLetterCase;

    public static func Novo(largura: Float) -> ref<BwmsCampoDaPonte> {
        let campo: ref<BwmsCampoDaPonte> = new BwmsCampoDaPonte();
        campo.m_width = largura;
        campo.m_fontSize = 38;
        campo.m_height = 80.0;
        campo.m_padding = 18.0;
        campo.SetAnimated(true);
        campo.Construct();
        campo.SetMaxLength(4096);
        return campo;
    }

    public func SetText(text: String) -> Void {
        this.DefinirTexto(text, true);
        this.BwmsAtualizarDica();
    }

    protected func DecorateFrame(frame: ref<inkCanvas>) -> Void {
        super.DecorateFrame(frame);
        let dica: ref<inkText> = new inkText();
        dica.SetName(n"bwms_dica");
        dica.SetFontFamily(BwmsTextMeasurer.DefaultFont());
        dica.SetFontSize(this.m_fontSize);
        dica.SetStyle(BwmsHubTextInput.Style());
        dica.BindProperty(n"tintColor", n"MainColors.Red");
        dica.SetOpacity(0.45);
        dica.SetAnchor(inkEAnchor.CenterLeft);
        dica.SetAnchorPoint(Vector2(0.0, 0.5));
        dica.SetMargin(this.m_padding, 0.0, this.m_padding, 0.0);
        dica.Reparent(frame);
        this.m_bwmsDica = dica;
    }

    protected func OnStateChanged() -> Void {
        super.OnStateChanged();
        this.BwmsAtualizarDica();
    }

    private func BwmsAtualizarDica() -> Void {
        let dica: ref<inkText> = this.m_bwmsDica;
        if IsDefined(dica) {
            dica.SetVisible(StrLen(this.GetText()) == 0 && !this.m_focused);
        }
    }

    public func HandleKey(key: Int32, character: String, isCharacter: Bool, shift: Bool, ctrl: Bool) -> Bool {
        if !this.m_focused && !this.m_disabled {
            this.AtualizarFoco(true);
        }
        let tratou: Bool = super.HandleKey(key, character, isCharacter, shift, ctrl);
        this.BwmsAtualizarDica();
        return tratou;
    }

    public func GetDefaultText() -> String {
        let dica: ref<inkText> = this.m_bwmsDica;
        return IsDefined(dica) ? dica.GetText() : "";
    }

    public func DefinirDica(texto: String) -> Void {
        let dica: ref<inkText> = this.m_bwmsDica;
        if IsDefined(dica) {
            dica.SetText(texto);
        }
        this.BwmsAtualizarDica();
    }

    protected func PrepararCaractere(caractere: String) -> String {
        let convertido: String = caractere;
        if Equals(this.m_bwmsCaixa, textLetterCase.UpperCase) {
            convertido = BwmsUTF8StrUpper(caractere);
        } else if Equals(this.m_bwmsCaixa, textLetterCase.LowerCase) {
            convertido = BwmsUTF8StrLower(caractere);
        };
        return BwmsUTF8StrLen(convertido) == BwmsUTF8StrLen(caractere) ? convertido : caractere;
    }

    public func GetLetterCase() -> textLetterCase {
        return this.m_bwmsCaixa;
    }

    public func DefinirCaixa(caixa: textLetterCase) -> Void {
        this.m_bwmsCaixa = caixa;
        this.DefinirCaixaVisual(caixa);
        let dica: ref<inkText> = this.m_bwmsDica;
        if IsDefined(dica) {
            dica.SetLetterCase(caixa);
        }
    }
}

public class InMenuPopup extends inkCustomController {
    private let m_bwmsSolicitante: wref<inkGameController>;
    private let m_bwmsCorpo: wref<inkVerticalPanel>;
    private let m_bwmsRodape: wref<InMenuPopupFooter>;
    private let m_bwmsAberto: Bool;
    private let m_bwmsProcessandoAcao: Bool;
    private let m_bwmsInicializacaoPopup: Uint32;
    private let m_bwmsRaizFechada: ref<inkWidget>;

    protected cb func OnCreate() -> Void {
        let raiz: ref<inkCanvas> = new inkCanvas();
        raiz.SetName(n"bwms_in_menu_popup");
        raiz.SetAnchor(inkEAnchor.Fill);
        raiz.SetInteractive(true);

        let sombra: ref<inkRectangle> = new inkRectangle();
        sombra.SetName(n"shade");
        sombra.SetAnchor(inkEAnchor.Fill);
        sombra.SetTintColor(new HDRColor(0.0, 0.0, 0.0, 1.0));
        sombra.SetOpacity(0.72);
        sombra.Reparent(raiz);

        let janela: ref<inkFlex> = new inkFlex();
        janela.SetName(n"window");
        janela.SetAnchor(inkEAnchor.Centered);
        janela.SetAnchorPoint(Vector2(0.5, 0.5));
        janela.SetFitToContent(true);
        janela.Reparent(raiz);

        let fundo: ref<inkImage> = InMenuPopup.BwmsCamada(n"bg", n"cell_bg", n"MainColors.Fullscreen_PrimaryBackgroundDarkest", 0.97);
        fundo.Reparent(janela);
        let moldura: ref<inkImage> = InMenuPopup.BwmsCamada(n"frame", n"cell_fg", n"MainColors.Red", 0.6);
        moldura.Reparent(janela);

        let corpo: ref<inkVerticalPanel> = new inkVerticalPanel();
        corpo.SetName(n"body");
        corpo.SetFitToContent(true);
        corpo.SetHAlign(inkEHorizontalAlign.Left);
        corpo.SetVAlign(inkEVerticalAlign.Top);
        corpo.SetMargin(48.0, 36.0, 48.0, 36.0);
        corpo.Reparent(janela);

        this.m_bwmsCorpo = corpo;
        this.SetRootWidget(raiz);
        let solicitante: ref<inkGameController> = this.m_bwmsSolicitante;
        if IsDefined(solicitante) {
            this.BwmsPendurar(solicitante.GetRootCompoundWidget(), -1);
        }
    }

    private static func BwmsCamada(nome: CName, parte: CName, cor: CName, opacidade: Float) -> ref<inkImage> {
        let imagem: ref<inkImage> = new inkImage();
        imagem.SetName(nome);
        imagem.SetAtlasResource(r"base\\gameplay\\gui\\common\\shapes\\atlas_shapes_sync.inkatlas");
        imagem.SetTexturePart(parte);
        imagem.SetStyle(r"base\\gameplay\\gui\\common\\main_colors.inkstyle");
        imagem.BindProperty(n"tintColor", cor);
        imagem.SetAnchor(inkEAnchor.Fill);
        let noveFatias: Bool = BwmsImageNineSlice(imagem, 50.0, 30.0, 100.0, 30.0);
        imagem.SetOpacity(opacidade);
        return imagem;
    }

    public func GetContainerWidget() -> wref<inkCompoundWidget> {
        return this.m_bwmsCorpo;
    }

    public func BwmsFilhoAnexado(filho: ref<inkCustomController>) -> Void {
        let rodape: ref<InMenuPopupFooter> = filho as InMenuPopupFooter;
        if IsDefined(rodape) {
            this.m_bwmsRodape = rodape;
            rodape.BwmsDefinirDono(this);
        }
    }

    public func Open(requester: ref<inkGameController>) -> Void {
        if this.m_bwmsAberto || !IsDefined(requester) {
            return;
        }
        this.m_bwmsAberto = true;
        this.m_bwmsSolicitante = requester;
        requester.BwmsRegistrarPopup(this);
        requester.RequestSetFocus(null);
        if this.m_bwmsInicializacaoPopup == Cast<Uint32>(0) {
            this.m_bwmsInicializacaoPopup = Cast<Uint32>(1);
        }
        let reaberto: Bool = IsDefined(this.m_bwmsRaizFechada);
        this.CreateInstance();
        if reaberto || !this.IsAttached() {
            this.Reparent(requester.GetRootCompoundWidget(), -1);
            this.m_bwmsRaizFechada = null;
        }
        if this.m_bwmsAberto && this.m_bwmsInicializacaoPopup != Cast<Uint32>(0) {
            let inicializou: Bool = BwmsWidgetConcluirInicializacao(this);
        }
        if !this.m_bwmsAberto {
            return;
        }
        this.RegisterToGlobalInputCallback(n"OnPostOnRelease", this, n"BwmsPopupEntrada");
        this.OnShown();
    }

    public func Close() -> Void {
        if !this.m_bwmsAberto {
            return;
        }
        let solicitante: ref<inkGameController> = this.m_bwmsSolicitante;
        let eraTopo: Bool = IsDefined(solicitante) && solicitante.BwmsPopupNoTopo(this);
        this.m_bwmsAberto = false;
        this.UnregisterFromGlobalInputCallback(n"OnPostOnRelease", this, n"BwmsPopupEntrada");
        if IsDefined(solicitante) {
            solicitante.BwmsRemoverPopup(this);
            if eraTopo {
                solicitante.RequestSetFocus(null);
            }
        }
        let raiz: ref<inkWidget> = this.GetRootWidget();
        if IsDefined(raiz) && IsDefined(solicitante) {
            let pai: ref<inkCompoundWidget> = solicitante.GetRootCompoundWidget();
            if IsDefined(pai) {
                this.m_bwmsRaizFechada = raiz;
                pai.RemoveChild(raiz);
            }
        }
    }

    public func IsOpen() -> Bool {
        return this.m_bwmsAberto;
    }

    public func GetGameController() -> wref<inkGameController> {
        if IsDefined(this.m_bwmsSolicitante) {
            return this.m_bwmsSolicitante;
        }
        return super.GetGameController();
    }

    protected cb func OnConfirm() -> Void {}

    protected cb func OnInitialize() -> Void {}

    protected func OnCancel() -> Void {}

    protected func OnShown() -> Void {}

    protected cb func BwmsPopupEntrada(evt: ref<inkPointerEvent>) -> Bool {
        if evt.IsHandled() || !this.BwmsPodeAcionar() {
            return false;
        }
        let rodape: ref<InMenuPopupFooter> = this.m_bwmsRodape;
        if IsDefined(rodape) {
            for acao in rodape.BwmsAcoes() {
                if evt.IsAction(acao) {
                    evt.Handle();
                    this.BwmsAcionar(acao);
                    return true;
                }
            }
        }
        if evt.IsAction(n"cancel") || evt.IsAction(n"back") {
            evt.Handle();
            this.BwmsAcionar(n"cancel");
            return true;
        }
        return false;
    }

    private func BwmsPodeAcionar() -> Bool {
        let solicitante: ref<inkGameController> = this.m_bwmsSolicitante;
        return this.m_bwmsAberto && !this.m_bwmsProcessandoAcao
            && IsDefined(solicitante) && solicitante.BwmsPopupNoTopo(this);
    }

    public func BwmsAcionar(acao: CName) -> Void {
        if !this.BwmsPodeAcionar() {
            return;
        }
        this.m_bwmsProcessandoAcao = true;
        if Equals(acao, n"cancel") || Equals(acao, n"cancel_popup") || Equals(acao, n"back") || Equals(acao, n"UI_Cancel") {
            this.OnCancel();
            this.CallCustomCallback(n"OnCancel");
        } else {
            this.OnConfirm();
            this.CallCustomCallback(n"OnConfirm");
        }
        this.Close();
        this.m_bwmsProcessandoAcao = false;
    }
}

@addField(inkGameController)
private let m_bwmsPopups: array<wref<InMenuPopup>>;

@addMethod(inkGameController)
public func BwmsRegistrarPopup(popup: ref<InMenuPopup>) -> Void {
    let i: Int32 = ArraySize(this.m_bwmsPopups) - 1;
    while i >= 0 {
        let anterior: ref<InMenuPopup> = this.m_bwmsPopups[i];
        if !IsDefined(anterior) || !anterior.IsOpen() {
            ArrayErase(this.m_bwmsPopups, i);
        }
        i -= 1;
    }
    ArrayPush(this.m_bwmsPopups, popup);
}

@addMethod(inkGameController)
public func BwmsRemoverPopup(popup: ref<InMenuPopup>) -> Void {
    let fraco: wref<InMenuPopup> = popup;
    ArrayRemove(this.m_bwmsPopups, fraco);
}

@addMethod(inkGameController)
public func BwmsPopupNoTopo(popup: ref<InMenuPopup>) -> Bool {
    let i: Int32 = ArraySize(this.m_bwmsPopups) - 1;
    while i >= 0 {
        let aberto: ref<InMenuPopup> = this.m_bwmsPopups[i];
        if IsDefined(aberto) && aberto.IsOpen() {
            return Equals(aberto, popup);
        }
        i -= 1;
    }
    return false;
}

public class InMenuPopupContent extends inkCustomController {
    private let m_bwmsTitulo: wref<inkText>;
    private let m_bwmsConteudo: wref<inkVerticalPanel>;

    public static func Create() -> ref<InMenuPopupContent> {
        let conteudo: ref<InMenuPopupContent> = new InMenuPopupContent();
        conteudo.CreateInstance();
        return conteudo;
    }

    protected cb func OnCreate() -> Void {
        let raiz: ref<inkVerticalPanel> = new inkVerticalPanel();
        raiz.SetName(n"content");
        raiz.SetFitToContent(true);

        let titulo: ref<inkText> = new inkText();
        titulo.SetName(n"title");
        titulo.SetFontFamily("base\\gameplay\\gui\\fonts\\raj\\raj.inkfontfamily");
        titulo.SetFontStyle(n"Medium");
        titulo.SetFontSize(52);
        titulo.SetStyle(r"base\\gameplay\\gui\\common\\main_colors.inkstyle");
        titulo.BindProperty(n"tintColor", n"MainColors.Red");
        titulo.SetMargin(0.0, 0.0, 0.0, 20.0);
        titulo.Reparent(raiz);
        titulo.SetLetterCase(textLetterCase.UpperCase);

        let conteudo: ref<inkVerticalPanel> = new inkVerticalPanel();
        conteudo.SetName(n"container");
        conteudo.SetFitToContent(true);
        conteudo.Reparent(raiz);

        this.m_bwmsTitulo = titulo;
        this.m_bwmsConteudo = conteudo;
        this.SetRootWidget(raiz);
    }

    public func SetTitle(title: String) -> Void {
        let titulo: ref<inkText> = this.m_bwmsTitulo;
        if IsDefined(titulo) {
            titulo.SetText(title);
        }
    }

    public func GetContainerWidget() -> wref<inkCompoundWidget> {
        return this.m_bwmsConteudo;
    }
}

public class InMenuPopupFooter extends inkCustomController {
    private let m_bwmsBotoes: array<wref<PopupButton>>;
    private let m_bwmsDono: wref<InMenuPopup>;

    public static func Create() -> ref<InMenuPopupFooter> {
        let rodape: ref<InMenuPopupFooter> = new InMenuPopupFooter();
        rodape.CreateInstance();
        return rodape;
    }

    protected cb func OnCreate() -> Void {
        let raiz: ref<inkHorizontalPanel> = new inkHorizontalPanel();
        raiz.SetName(n"footer");
        raiz.SetHAlign(inkEHorizontalAlign.Right);
        raiz.SetMargin(0.0, 32.0, 0.0, 0.0);
        raiz.SetChildMargin(new inkMargin(20.0, 0.0, 0.0, 0.0));
        this.SetRootWidget(raiz);
    }

    public func BwmsFilhoAnexado(filho: ref<inkCustomController>) -> Void {
        let botao: ref<PopupButton> = filho as PopupButton;
        if IsDefined(botao) {
            ArrayPush(this.m_bwmsBotoes, botao);
            botao.BwmsDefinirRodape(this);
        }
    }

    public func BwmsDefinirDono(dono: ref<InMenuPopup>) -> Void {
        this.m_bwmsDono = dono;
    }

    public func BwmsAcoes() -> array<CName> {
        let acoes: array<CName>;
        for botao in this.m_bwmsBotoes {
            let vivo: ref<PopupButton> = botao;
            if IsDefined(vivo) && NotEquals(vivo.GetInputAction(), n"") {
                ArrayPush(acoes, vivo.GetInputAction());
            }
        }
        return acoes;
    }

    public func BwmsAcionar(acao: CName) -> Void {
        let dono: ref<InMenuPopup> = this.m_bwmsDono;
        if IsDefined(dono) {
            dono.BwmsAcionar(acao);
        }
    }
}

public class PopupButton extends SimpleButton {
    private let m_bwmsAcao: CName;
    private let m_bwmsRodape: wref<InMenuPopupFooter>;

    public static func Create() -> ref<PopupButton> {
        let botao: ref<PopupButton> = new PopupButton();
        botao.CreateInstance();
        return botao;
    }

    protected func CreateWidgets() -> Void {
        super.CreateWidgets();
        let raiz: ref<inkWidget> = this.m_root;
        raiz.SetSize(Vector2(300.0, 72.0));
        raiz.RegisterToCallback(n"OnRelease", this, n"BwmsBotaoSolto");
    }

    public func SetInputAction(action: CName) -> Void {
        this.m_bwmsAcao = action;
    }

    public func GetInputAction() -> CName {
        return this.m_bwmsAcao;
    }

    public func BwmsDefinirRodape(rodape: ref<InMenuPopupFooter>) -> Void {
        this.m_bwmsRodape = rodape;
    }

    protected cb func BwmsBotaoSolto(evt: ref<inkPointerEvent>) -> Bool {
        let rodape: ref<InMenuPopupFooter> = this.m_bwmsRodape;
        if evt.IsAction(n"click") && IsDefined(rodape) && this.IsEnabled() {
            rodape.BwmsAcionar(this.m_bwmsAcao);
            return true;
        }
        return false;
    }
}
