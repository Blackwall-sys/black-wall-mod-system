public native class TweakDBBatch {
  public native func SetFlat(id: TweakDBID, value: Variant) -> Bool;
  public native func CreateRecord(id: TweakDBID, type: CName) -> Bool;
  public native func CloneRecord(id: TweakDBID, base: TweakDBID) -> Bool;
  public native func UpdateRecord(id: TweakDBID) -> Bool;
  public native func RegisterEnum(id: TweakDBID) -> Bool;
  public native func RegisterName(name: CName) -> Bool;
  public native func Commit() -> Void;

  public native func ReinheritFlat(flatId: TweakDBID, sourceId: TweakDBID, appendix: String) -> Bool;

  public native func AddFlat(flatId: TweakDBID, donorTypeFlat: TweakDBID, value: Variant) -> Bool;
}
