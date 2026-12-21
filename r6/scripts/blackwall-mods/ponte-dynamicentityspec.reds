public native class DynamicEntitySpec extends IScriptable {
    public static native func Create() -> ref<DynamicEntitySpec>

    public native func SetRecordID(id: TweakDBID) -> Bool
    public native func GetRecordID() -> TweakDBID

    public native func SetTemplatePath(path: ResRef) -> Bool
    public native func GetTemplatePath() -> ResRef

    public native func SetTemplateHash(hash: Uint64) -> Bool
    public native func GetTemplateHash() -> Uint64

    public native func SetAppearanceName(name: CName) -> Bool
    public native func GetAppearanceName() -> CName

    public native func SetPosition(v: Vector4) -> Bool
    public native func GetPosition() -> Vector4

    public native func SetOrientation(q: Quaternion) -> Bool
    public native func GetOrientation() -> Quaternion

    public native func SetPersistState(v: Bool) -> Bool
    public native func GetPersistState() -> Bool

    public native func SetPersistSpawn(v: Bool) -> Bool
    public native func GetPersistSpawn() -> Bool

    public native func SetAlwaysSpawned(v: Bool) -> Bool
    public native func GetAlwaysSpawned() -> Bool

    public native func SetSpawnInView(v: Bool) -> Bool
    public native func GetSpawnInView() -> Bool

    public native func SetActive(v: Bool) -> Bool
    public native func GetActive() -> Bool

    public native func AddTag(tag: CName) -> Bool
    public native func GetTagCount() -> Int32
    public native func GetTagByIndex(index: Int32) -> CName
}
