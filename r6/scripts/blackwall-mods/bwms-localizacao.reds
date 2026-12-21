native func BwmsIdiomaDaInterface() -> Int32
native func BwmsRegistrarIdiomaDaInterface(codigo: CName) -> Void;

@addMethod(PlayerPuppet)
public func BwmsIdiomaDosTextos() -> CName {
  return BwmsIdiomaDosTextosDoJogo(this.GetGame());
}

public func BwmsIdiomaDosTextosDoJogo(jogo: GameInstance) -> CName {
  return BwmsIdiomaDosTextosDasOpcoes(GameInstance.GetSettingsSystem(jogo));
}

public func BwmsIdiomaDosTextosDasOpcoes(config: ref<UserSettings>) -> CName {
  if IsDefined(config) {
    let bruto: ref<ConfigVar> = config.GetVar(n"/language", n"OnScreen");
    let variavel: ref<ConfigVarListName> = bruto as ConfigVarListName;
    if IsDefined(variavel) {
      let valor: CName = variavel.GetValue();
      if NotEquals(valor, n"") && NotEquals(valor, n"None") {
        BwmsRegistrarIdiomaDaInterface(valor);
        return valor;
      }
    }
  }
  switch BwmsIdiomaDaInterface() {
    case 1: return n"pt-br";
    case 2: return n"zh-cn";
  };
  return n"en-us";
}

public func BwmsIdiomaDoMenu(config: ref<UserSettings>) -> Int32 {
  let idioma: CName = BwmsIdiomaDosTextosDasOpcoes(config);
  let codigo: String = UTF8StrLower(NameToString(idioma));
  let normalizado: String = StrReplaceAll(codigo, "_", "-");
  switch normalizado {
    case "pt":
    case "pt-br":
      return 1;
    case "zh-cn":
    case "zh-hans":
    case "zh-hans-cn":
      return 2;
  };
  return 0;
}

public func BwmsRotuloDosCheats(idioma: Int32) -> String {
  switch idioma {
    case 1: return "Cheats BWMS";
    case 2: return "BWMS 作弊";
  };
  return "BWMS Cheats";
}

public func BwmsRotuloDaAjuda(idioma: Int32) -> String {
  switch idioma {
    case 1: return "BWMS Ajuda";
    case 2: return "BWMS 帮助";
  };
  return "BWMS Help";
}
