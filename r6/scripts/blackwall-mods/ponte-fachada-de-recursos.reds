public abstract native class ArchiveXL {
  public static native func Require(version: String) -> Bool;
  public static native func Version() -> String;
  public static native func RegisterArchive(path: String) -> Bool;
  public static native func RegisterDir(path: String) -> Bool;
  public static native func Reload() -> Void;
  public static native func EnableGarmentOffsets() -> Void;
  public static native func DisableGarmentOffsets() -> Void;
  public static native func GetBodyType(puppet: wref<GameObject>) -> CName;
}
