public native class StaticEntitySpec extends IScriptable {
    public static native func Create() -> ref<StaticEntitySpec>

    public native func SetAppearanceName(name: CName) -> Bool
    public native func GetAppearanceName() -> CName

    public native func SetTemplatePath(path: ResRef) -> Bool
    public native func GetTemplatePath() -> ResRef

    public native func SetAttached(attached: Bool) -> Bool
    public native func GetAttached() -> Bool

    public native func AddTag(tag: CName) -> Bool
    public native func GetTagCount() -> Int32
    public native func GetTagByIndex(index: Int32) -> CName

    public native func SetPosition(v: Vector4) -> Bool
    public native func GetPosition() -> Vector4

    public native func SetOrientation(q: Quaternion) -> Bool
    public native func GetOrientation() -> Quaternion
}
