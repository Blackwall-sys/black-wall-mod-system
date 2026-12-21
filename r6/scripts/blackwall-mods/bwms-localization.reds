public abstract class BwmsLocProvider extends IScriptable {

    public func GetProviderName() -> CName {
        return n"unnamed";
    }

    public func GetText(key: CName) -> String {
        return "";
    }

    public func GetTextForGender(key: CName, gender: CName) -> String {
        return this.GetText(key);
    }

    public func GetKeys() -> array<CName> {
        let vazio: array<CName>;
        return vazio;
    }
}

public native struct localizationPersistenceOnScreenEntry {
  public native let primaryKey: Uint64;
  public native let secondaryKey: String;
  public native let femaleVariant: String;
  public native let maleVariant: String;
}

public native func BwmsIniciarColetaDePacotes() -> Bool;
public native func BwmsConcluirColetaDePacotes(completa: Bool) -> Bool;
public native func BwmsAnotarTextoDePacote(chave: String, feminino: String, masculino: String) -> Bool;

public class BwmsLocalization extends ScriptableSystem {

    private let m_providers: array<wref<BwmsLocProvider>>;

    public static func Get(game: GameInstance) -> ref<BwmsLocalization> {
        let container: ref<ScriptableSystemsContainer> = GameInstance.GetScriptableSystemsContainer(game);
        if !IsDefined(container) {
            return null;
        }
        return container.Get(n"BwmsLocalization") as BwmsLocalization;
    }

    public func Register(provider: wref<BwmsLocProvider>) -> Bool {
        if !IsDefined(provider) {
            return false;
        }
        if ArrayContains(this.m_providers, provider) {
            return false;
        }
        ArrayPush(this.m_providers, provider);
        return true;
    }

    public func Unregister(provider: wref<BwmsLocProvider>) -> Bool {
        if !IsDefined(provider) {
            return false;
        }
        let i: Int32 = ArraySize(this.m_providers) - 1;
        while i >= 0 {
            if this.m_providers[i] == provider {
                ArrayErase(this.m_providers, i);
                return true;
            }
            i -= 1;
        }
        return false;
    }

    public func ProviderCount() -> Int32 {
        return ArraySize(this.m_providers);
    }

    public func GetText(key: CName) -> String {
        return this.GetTextForGender(key, this.CurrentGender());
    }

    public func GetTextForGender(key: CName, gender: CName) -> String {
        let i: Int32 = ArraySize(this.m_providers) - 1;
        while i >= 0 {
            let provider: wref<BwmsLocProvider> = this.m_providers[i];
            if IsDefined(provider) {
                let gendered: String = provider.GetTextForGender(key, gender);
                if StrLen(gendered) > 0 {
                    return gendered;
                }
                let neutral: String = provider.GetText(key);
                if StrLen(neutral) > 0 {
                    return neutral;
                }
            }
            i -= 1;
        }
        return NameToString(key);
    }

    public func GetOnScreenEntries(out entries: array<localizationPersistenceOnScreenEntry>) -> Int32 {
        let escritas: Int32 = 0;
        let i: Int32 = 0;
        while i < ArraySize(this.m_providers) {
            let p: wref<BwmsLocProvider> = this.m_providers[i];
            if IsDefined(p) {
                let chaves: array<CName> = p.GetKeys();
                let k: Int32 = 0;
                while k < ArraySize(chaves) {
                    let chave: CName = chaves[k];
                    let e: localizationPersistenceOnScreenEntry;
                    e.primaryKey = 0ul;
                    e.secondaryKey = NameToString(chave);
                    e.femaleVariant = p.GetTextForGender(chave, n"Female");
                    e.maleVariant = p.GetTextForGender(chave, n"Male");
                    ArrayPush(entries, e);
                    escritas += 1;
                    k += 1;
                };
            };
            i += 1;
        };
        return escritas;
    }

    public func HasText(key: CName) -> Bool {
        let gender: CName = this.CurrentGender();
        let i: Int32 = ArraySize(this.m_providers) - 1;
        while i >= 0 {
            let provider: wref<BwmsLocProvider> = this.m_providers[i];
            if IsDefined(provider) {
                if StrLen(provider.GetTextForGender(key, gender)) > 0 {
                    return true;
                }
                if StrLen(provider.GetText(key)) > 0 {
                    return true;
                }
            }
            i -= 1;
        }
        return false;
    }

    public func CurrentGender() -> CName {
        let game: GameInstance = GetGameInstance();
        let player: ref<GameObject> = GameInstance.GetPlayerSystem(game)
            .GetLocalPlayerControlledGameObject();
        let puppet: ref<PlayerPuppet> = player as PlayerPuppet;
        if !IsDefined(puppet) {
            return n"None";
        }
        return puppet.GetResolvedGenderName();
    }
}
