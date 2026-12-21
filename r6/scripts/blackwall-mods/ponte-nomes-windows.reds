public func UTF8StrLower(s: String) -> String {
  let minusculo: String = BwmsUTF8StrLower(s);
  return minusculo;
}

public func GameFileExists(path: String) -> Bool {
  let existe: Bool = BwmsGameFileExists(path);
  return existe;
}

public class ResourceDepot extends IScriptable {
  public func ArchiveExists(name: String) -> Bool {
    let carregado: Bool = BwmsArchiveExists(name);
    return carregado;
  }

  public func ResourceExists(path: ResRef) -> Bool {
    let hash: Uint64 = BwmsResRefToHash(path);
    let existe: Bool = BwmsResourceExistsByHash(hash);
    return existe;
  }

  public func LoadResource(path: ResRef) -> ref<ResourceToken> {
    return BwmsDepotLoadResource(path);
  }

  public func RemoveResourceFromCache(path: ResRef) -> Void {
    let hash: Uint64 = BwmsResRefToHash(path);
    BwmsDepotRemoveResourceFromCache(hash);
  }
}

@addMethod(GameInstance)
public static func GetResourceDepot() -> ref<ResourceDepot> {
  return new ResourceDepot();
}

@addMethod(TweakDBInterface)
public static func GetRecords(type: CName) -> array<ref<TweakDBRecord>> {
  let saida: array<ref<TweakDBRecord>>;
  let nome: String = NameToString(type);
  let achados: array<ref<IScriptable>> = BwmsGetRecordsArray(nome, 1000000);
  if ArraySize(achados) == 0 && !StrBeginsWith(nome, "gamedata") {
    let nativo: String = "gamedata" + nome;
    achados = BwmsGetRecordsArray(nativo, 1000000);
  }
  for r in achados {
    let rec: ref<TweakDBRecord> = r as TweakDBRecord;
    if IsDefined(rec) {
      ArrayPush(saida, rec);
    }
  }
  return saida;
}

@addMethod(inkCompoundWidget)
public func GetChildIndex(child: wref<inkWidget>) -> Int32 {
  if !IsDefined(child) {
    return -1;
  }
  let total: Int32 = this.GetNumChildren();
  let i: Int32 = 0;
  while i < total {
    let filho: wref<inkWidget> = this.GetWidgetByIndex(i);
    if filho == child {
      return i;
    }
    i += 1;
  }
  return -1;
}
