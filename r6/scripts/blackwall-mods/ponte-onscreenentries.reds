module Codeware.Localization

public abstract class ModLocalizationPackage extends IScriptable {
    private let m_textos: array<localizationPersistenceOnScreenEntry>;
    private let m_definido: Bool;

    protected func DefineTexts() -> Void {}

    protected func Text(key: String, value: String) -> Void {
        this.Text(key, value, value);
    }

    protected func Text(key: String, valueF: String, valueM: String) -> Void {
        let entrada: localizationPersistenceOnScreenEntry;
        entrada.secondaryKey = key;
        entrada.femaleVariant = valueF;
        entrada.maleVariant = valueM;
        ArrayPush(this.m_textos, entrada);
    }

    protected func TextF(key: String, value: String) -> Void {
        this.Text(key, value, "");
    }

    protected func TextM(key: String, value: String) -> Void {
        this.Text(key, "", value);
    }

    public func BwmsCopiarTextos(out entries: array<localizationPersistenceOnScreenEntry>) -> Void {
        if !this.m_definido {
            this.m_definido = true;
            this.DefineTexts();
        }
        for entrada in this.m_textos {
            ArrayPush(entries, entrada);
        }
    }
}

public abstract class ModLocalizationProvider extends ScriptableSystem {
    protected func OnAttach() -> Void {
        let jogo: GameInstance = this.GetGameInstance();
        let catalogo: ref<BwmsCatalogoDeTextos> = BwmsCatalogoDeTextos.Get(jogo);
        if IsDefined(catalogo) {
            catalogo.Registrar(this, jogo);
            return;
        }
        let container: ref<ScriptableSystemsContainer> = GameInstance.GetScriptableSystemsContainer(jogo);
        if IsDefined(container) {
            let pedido: ref<BwmsRegistrarTextosRequest> = new BwmsRegistrarTextosRequest();
            pedido.provider = this;
            container.QueueRequest(pedido);
        }
    }

    protected func OnDetach() -> Void {
        let catalogo: ref<BwmsCatalogoDeTextos> = BwmsCatalogoDeTextos.Get(this.GetGameInstance());
        if IsDefined(catalogo) {
            catalogo.Remover(this);
        }
    }

    public func GetPackage(language: CName) -> ref<ModLocalizationPackage> {
        return null;
    }

    public func GetFallback() -> CName {
        return n"en-us";
    }

    public func GetOnScreenEntries(language: CName, out entries: array<localizationPersistenceOnScreenEntry>) -> Void {
        let reserva: CName = this.GetFallback();
        if NotEquals(language, reserva) {
            let aux: ref<ModLocalizationPackage> = this.GetPackage(reserva);
            if IsDefined(aux) {
                aux.BwmsCopiarTextos(entries);
            }
        }
        let pacote: ref<ModLocalizationPackage> = this.GetPackage(language);
        if IsDefined(pacote) {
            pacote.BwmsCopiarTextos(entries);
        }
    }
}

class BwmsRegistrarTextosRequest extends ScriptableSystemRequest {
    public let provider: wref<ModLocalizationProvider>;
}

class BwmsCatalogoDeTextos extends ScriptableSystem {
    private let m_providers: array<wref<ModLocalizationProvider>>;
    private let m_idioma: CName;
    private let m_sujo: Bool;

    public static func Get(game: GameInstance) -> ref<BwmsCatalogoDeTextos> {
        let container: ref<ScriptableSystemsContainer> = GameInstance.GetScriptableSystemsContainer(game);
        if !IsDefined(container) {
            return null;
        }
        return container.Get(n"Codeware.Localization.BwmsCatalogoDeTextos") as BwmsCatalogoDeTextos;
    }

    public func Registrar(provider: wref<ModLocalizationProvider>, jogo: GameInstance) -> Void {
        if IsDefined(provider) && !ArrayContains(this.m_providers, provider) {
            ArrayPush(this.m_providers, provider);
            this.m_sujo = true;
            this.Exportar(BwmsIdiomaDosTextosDoJogo(jogo), false);
        }
    }

    private func OnBwmsRegistrarTextosRequest(pedido: ref<BwmsRegistrarTextosRequest>) -> Void {
        this.Registrar(pedido.provider, this.GetGameInstance());
    }

    public func Remover(provider: wref<ModLocalizationProvider>) -> Void {
        let i: Int32 = ArrayFindFirst(this.m_providers, provider);
        if i >= 0 {
            ArrayErase(this.m_providers, i);
            this.m_sujo = true;
        }
    }

    public func Exportar(idioma: CName, regravar: Bool) -> Bool {
        if !regravar && !this.m_sujo && Equals(idioma, this.m_idioma) {
            return false;
        }
        if !BwmsIniciarColetaDePacotes() {
            return false;
        }
        this.m_idioma = idioma;
        this.m_sujo = false;
        let entradas: array<localizationPersistenceOnScreenEntry>;
        for provider in this.m_providers {
            if IsDefined(provider) {
                provider.GetOnScreenEntries(idioma, entradas);
            }
        }
        let completa: Bool = true;
        for entrada in entradas {
            if !BwmsAnotarTextoDePacote(entrada.secondaryKey, entrada.femaleVariant, entrada.maleVariant) {
                completa = false;
                break;
            }
        }
        if !BwmsConcluirColetaDePacotes(completa) {
            this.m_sujo = true;
            return false;
        }
        return true;
    }
}

@addMethod(PlayerPuppet)
public func BwmsExportarTextosDePacotes(regravar: Bool) -> Bool {
    let catalogo: ref<BwmsCatalogoDeTextos> = BwmsCatalogoDeTextos.Get(this.GetGame());
    if !IsDefined(catalogo) {
        return false;
    }
    return catalogo.Exportar(this.BwmsIdiomaDosTextos(), regravar);
}
