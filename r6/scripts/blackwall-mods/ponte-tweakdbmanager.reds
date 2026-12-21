public abstract native class TweakDBManager {
  public final static native func SetFlat(id: TweakDBID, value: Variant) -> Bool;
  public final static native func CreateRecord(id: TweakDBID, type: CName) -> Bool;
  public final static native func CloneRecord(id: TweakDBID, base: TweakDBID) -> Bool;
  public final static native func UpdateRecord(id: TweakDBID) -> Bool;
  public final static native func RegisterEnum(id: TweakDBID) -> Bool;
  public final static native func RegisterName(name: CName) -> Bool;
  public final static native func StartBatch() -> ref<TweakDBBatch>;

  public final static func SetFlat(name: String, value: Variant) -> Bool {
    return TweakDBManager.SetFlat(TDBID.Create(name), value);
  }
  public final static func CreateRecord(name: String, type: CName) -> Bool {
    return TweakDBManager.CreateRecord(TDBID.Create(name), type);
  }
  public final static func CloneRecord(name: String, base: String) -> Bool {
    return TweakDBManager.CloneRecord(TDBID.Create(name), TDBID.Create(base));
  }
  public final static func UpdateRecord(name: String) -> Bool {
    return TweakDBManager.UpdateRecord(TDBID.Create(name));
  }
}
