public abstract native class BwmsAparencia {
  public static native func RegisterLink(path: String, link: String) -> Bool;
  public static native func GetAliasCount(path: String) -> Int32;
  public static native func GetAliasHash(path: String, index: Int32) -> Uint64;
  public static native func IsDynamicValue(value: String) -> Bool;
  public static native func ProcessDynamicString(input: String, attrName: String, attrValue: String) -> String;
  public static native func SetAppearanceCondition(app: String, attr: String, value: String) -> String;
  public static native func ResolveName(entity: wref<Entity>, name: String) -> String;
  public static native func ResolvePath(entity: wref<Entity>, pathStr: String) -> String;
  public static native func HasGarmentOverrides(tag: CName) -> Bool;
  public static native func GetVisualTagOverrideCount(entity: wref<Entity>, tag: String) -> Int32;
  public static native func ApplyVisualTagOverride(entity: wref<Entity>, tag: String) -> Int32;
  public static native func ApplyVisualTagOverrideForMod(entity: wref<Entity>, tag: String, modHash: Uint64) -> Int32;
  public static native func RemoveVisualTagOverrideForMod(entity: wref<Entity>, tag: String, modHash: Uint64) -> Int32;
  public static native func ApplyVisualTagOverrideForModWithRefresh(entity: wref<Entity>, tag: String, modHash: Uint64) -> Int32;
  public static native func RemoveVisualTagOverrideForModWithRefresh(entity: wref<Entity>, tag: String, modHash: Uint64) -> Int32;
  public static native func IsUniqueAppearanceName(name: CName) -> Bool;
  public static native func IsDynamicAppearanceRef(reference: String) -> Bool;
  public static native func AppearanceRefName(reference: String) -> Uint64;
  public static native func AppearanceRefWeight(reference: String) -> Int32;
  public static native func AppearanceRefMatchesVariant(reference: String, variant: String) -> Bool;
  public static native func ExpandResourcePath(pathStr: String, materialName: String) -> String;
  public static native func IsDynamicAppearanceName(name: String) -> Bool;
  public static native func AppearanceNameBase(name: String) -> Uint64;
  public static native func AppearanceNameVariant(name: String) -> Uint64;
  public static native func AppearanceNameContext(name: String) -> Uint64;
  public static native func AppearanceMatchesReference(appearanceName: String, reference: String) -> Bool;
  public static native func GetBaseAppearanceName(name: String) -> String;

  public static native func LinkComponentToPart(entity: wref<Entity>, component: ref<IComponent>, resourcePath: Uint64) -> Bool;
  public static native func LinkPartToAppearanceName(entity: wref<Entity>, resourcePath: Uint64, appearance: String) -> Bool;
  public static native func AddAppearanceOverrideForComponent(entity: wref<Entity>, component: ref<IComponent>, modHash: Uint64, appearance: CName) -> Bool;
  public static native func ApplyAppearanceOverride(entity: wref<Entity>, component: ref<IComponent>) -> Bool;
  public static native func ToggleConditionalComponents(entity: wref<Entity>) -> Int32;

  public static native func AddOffsetOverride(entity: wref<Entity>, modHash: Uint64, resourcePath: Uint64, offset: Int32) -> Bool;
  public static native func RemoveOffsetOverrides(entity: wref<Entity>, modHash: Uint64) -> Uint32;
  public static native func GetOffsetOverride(entity: wref<Entity>, resourcePath: Uint64) -> Int32;
}
