native func BwmsSectorCount(path: String, qual: Int32) -> Int32;
native func BwmsSectorSetup(path: String, i: Int32, offset: Int32) -> Int32;
native func BwmsSectorSetupF32(path: String, i: Int32, offset: Int32) -> Float;
native func BwmsSectorSetupU64(path: String, i: Int32, offset: Int32) -> Uint64;
native func BwmsSectorSetupSetF32(path: String, i: Int32, offset: Int32, value: Float) -> Bool;
native func BwmsSectorSetupSetU64(path: String, i: Int32, offset: Int32, value: Uint64) -> Bool;
native func BwmsSectorSetupSetNodeIndex(path: String, i: Int32, index: Int32) -> Bool;
native func BwmsHashToNodeRef(hash: Uint64) -> NodeRef;
native func BwmsNodeRefToHash(value: NodeRef) -> Uint64;

native func BwmsNodeSetupCount(sector: ref<IScriptable>) -> Int32;
native func BwmsNodeSetupRead(sector: ref<IScriptable>, index: Int32, field: Int32) -> Uint64;
native func BwmsNodeSetupWrite(sector: ref<IScriptable>, index: Int32, field: Int32, value: Uint64, operation: Int32) -> Bool;
native func BwmsNodeSetupPreboost(sector: ref<IScriptable>, index: Int32) -> Vector3;
native func BwmsNodeSetupSetPreboost(sector: ref<IScriptable>, index: Int32, x: Float, y: Float, z: Float) -> Bool;
native func BwmsNodeSetupSetIndex(sector: ref<IScriptable>, index: Int32, value: Uint16) -> Bool;
native func BwmsNodeSetupVector(sector: ref<IScriptable>, index: Int32, field: Int32) -> Vector4;
native func BwmsNodeSetupTransform(sector: ref<IScriptable>, index: Int32) -> Transform;
native func BwmsNodeSetupSetGeometry(sector: ref<IScriptable>, index: Int32, field: Int32, first: Vector4, second: Vector4) -> Bool;
native func BwmsNodeSetupGlobalIdFromHash(hash: Uint64) -> GlobalNodeID;
native func BwmsNodeSetupGlobalIdToHash(id: GlobalNodeID) -> Uint64;

public enum worldNodeFlag {
    BoostedToPrefabDistance = 1,
    AllowForceStreamIn = 2,
    Interior = 4,
    NoCollision = 8,
    Quest = 16,
    PrefabProxyMesh = 32,
    Building = 64,
    Decoration = 128,
    Road = 256,
    Terrain = 512,
    VisualFluff = 1024,
    ExludedOnConsole = 2048,
    Is2DCheck = 4096,
    IsCullable = 8192,
    ForceCulledAlways = 16384,
    ForceCulledNearPeripheral = 32768,
    AdvertisementBillboardEntity = 65536,
    GlobalIllumination = 131072,
    FallbackDrop = 262144,
    AllowDistanceBoosting = 524288,
    ExludedOnNextGenConsoles = 1048576,
}

public enum worldStreamingDataGroup {
    Base = 0,
    EP1 = 1,
}

public class WorldNodeSetupWrapper extends IScriptable {
    private let m_sector: ref<BwmsSerializable>;
    private let m_index: Int32;

    public static func FromSector(sector: ref<BwmsSerializable>, index: Int32) -> ref<WorldNodeSetupWrapper> {
        if !IsDefined(sector) || index < 0 || index >= BwmsNodeSetupCount(sector) {
            return null;
        };
        let result: ref<WorldNodeSetupWrapper> = new WorldNodeSetupWrapper();
        result.m_sector = sector;
        result.m_index = index;
        return result;
    }

    public func GetFlags() -> Uint32 {
        return Cast<Uint32>(this.Read(0));
    }

    public func SetFlags(value: Uint32) -> Void {
        this.Write(0, Cast<Uint64>(value));
    }

    public func HasFlag(flag: worldNodeFlag) -> Bool {
        let mask: Uint32 = Cast<Uint32>(EnumInt(flag));
        return (this.GetFlags() & mask) == mask;
    }

    public func SetFlag(flag: worldNodeFlag) -> Void {
        BwmsNodeSetupWrite(this.m_sector, this.m_index, 0, Cast<Uint64>(EnumInt(flag)), 1);
    }

    public func ClearFlag(flag: worldNodeFlag) -> Void {
        BwmsNodeSetupWrite(this.m_sector, this.m_index, 0, Cast<Uint64>(EnumInt(flag)), 2);
    }

    public func GetStreamingPriority() -> Uint8 {
        return Cast<Uint8>(this.Read(1));
    }

    public func SetStreamingPriority(value: Uint8) -> Void {
        this.Write(1, Cast<Uint64>(value));
    }

    public func GetTimeOfDayVisibilityMask() -> Uint16 {
        return Cast<Uint16>(this.Read(2));
    }

    public func SetTimeOfDayVisibilityMask(value: Uint16) -> Void {
        this.Write(2, Cast<Uint64>(value));
    }

    public func GetInnerNodeIndex() -> Uint32 {
        return Cast<Uint32>(this.Read(3));
    }

    public func SetInnerNodeIndex(value: Uint32) -> Void {
        this.Write(3, Cast<Uint64>(value));
    }

    public func GetInstanceIndex() -> Uint32 {
        return this.GetInnerNodeIndex();
    }

    public func SetInstanceIndex(value: Uint32) -> Void {
        this.SetInnerNodeIndex(value);
    }

    public func GetDataGroup() -> worldStreamingDataGroup {
        return IntEnum<worldStreamingDataGroup>(Cast<Int32>(this.Read(4)));
    }

    public func SetDataGroup(value: worldStreamingDataGroup) -> Void {
        this.Write(4, Cast<Uint64>(EnumInt(value)));
    }

    public func GetNodeIndex() -> Uint16 {
        return Cast<Uint16>(this.Read(5));
    }

    public func SetNodeIndex(value: Uint16) -> Void {
        BwmsNodeSetupSetIndex(this.m_sector, this.m_index, value);
    }

    public func GetTransform() -> Transform {
        return BwmsNodeSetupTransform(this.m_sector, this.m_index);
    }

    public func SetTransform(value: Transform) -> Void {
        let q: Quaternion = value.orientation;
        let orientacao: Vector4 = Vector4(q.i, q.j, q.k, q.r);
        BwmsNodeSetupSetGeometry(this.m_sector, this.m_index, 7, value.position, orientacao);
    }

    public func GetPosition() -> Vector4 {
        return this.ReadVector(0);
    }

    public func SetPosition(value: Vector4) -> Void {
        this.WriteVector(0, value);
    }

    public func GetOrientation() -> Quaternion {
        let v: Vector4 = this.ReadVector(1);
        return Quaternion(v.X, v.Y, v.Z, v.W);
    }

    public func SetOrientation(value: Quaternion) -> Void {
        this.WriteVector(1, Vector4(value.i, value.j, value.k, value.r));
    }

    public func GetScale() -> Vector3 {
        return this.ReadVector3(2);
    }

    public func SetScale(value: Vector3) -> Void {
        this.WriteVector3(2, value);
    }

    public func GetNodeRef() -> NodeRef {
        let hash: Uint64 = this.Read(6);
        return BwmsHashToNodeRef(hash);
    }

    public func SetNodeRef(value: NodeRef) -> Void {
        let hash: Uint64 = BwmsNodeRefToHash(value);
        this.Write(6, hash);
    }

    public func GetGlobalNodeID() -> GlobalNodeID {
        let hash: Uint64 = this.Read(6);
        return BwmsNodeSetupGlobalIdFromHash(hash);
    }

    public func SetGlobalNodeID(value: GlobalNodeID) -> Void {
        let hash: Uint64 = BwmsNodeSetupGlobalIdToHash(value);
        this.Write(6, hash);
    }

    public func GetProxyNodeID() -> GlobalNodeID {
        let hash: Uint64 = this.Read(7);
        return BwmsNodeSetupGlobalIdFromHash(hash);
    }

    public func SetProxyNodeID(value: GlobalNodeID) -> Void {
        let hash: Uint64 = BwmsNodeSetupGlobalIdToHash(value);
        this.Write(7, hash);
    }

    public func GetStreamingPosition() -> Vector3 {
        return this.ReadVector3(3);
    }

    public func SetStreamingPosition(value: Vector3) -> Void {
        this.WriteVector3(3, value);
    }

    public func GetStreamingDistance() -> Float {
        let v: Vector4 = this.ReadVector(4);
        return v.X;
    }

    public func SetStreamingDistance(value: Float) -> Void {
        this.WriteVector(4, Vector4(value, 0.0, 0.0, 0.0));
    }

    public func GetSecondaryRefPointPosition() -> Vector3 {
        return this.ReadVector3(5);
    }

    public func SetSecondaryRefPointPosition(value: Vector3) -> Void {
        this.WriteVector3(5, value);
    }

    public func GetSecondaryRefPointDistance() -> Float {
        let v: Vector4 = this.ReadVector(6);
        return v.X;
    }

    public func SetSecondaryRefPointDistance(value: Float) -> Void {
        this.WriteVector(6, Vector4(value, 0.0, 0.0, 0.0));
    }

    public func GetPreboostStreamingRefPointPosition() -> Vector3 {
        return BwmsNodeSetupPreboost(this.m_sector, this.m_index);
    }

    public func SetPreboostStreamingRefPointPosition(value: Vector3) -> Void {
        BwmsNodeSetupSetPreboost(this.m_sector, this.m_index, value.X, value.Y, value.Z);
    }

    private func Read(field: Int32) -> Uint64 {
        return BwmsNodeSetupRead(this.m_sector, this.m_index, field);
    }

    private func Write(field: Int32, value: Uint64) -> Void {
        BwmsNodeSetupWrite(this.m_sector, this.m_index, field, value, 0);
    }

    private func ReadVector(field: Int32) -> Vector4 {
        return BwmsNodeSetupVector(this.m_sector, this.m_index, field);
    }

    private func ReadVector3(field: Int32) -> Vector3 {
        let v: Vector4 = this.ReadVector(field);
        return Vector3(v.X, v.Y, v.Z);
    }

    private func WriteVector(field: Int32, value: Vector4) -> Void {
        let vazio: Vector4;
        BwmsNodeSetupSetGeometry(this.m_sector, this.m_index, field, value, vazio);
    }

    private func WriteVector3(field: Int32, value: Vector3) -> Void {
        this.WriteVector(field, Vector4(value.X, value.Y, value.Z, 0.0));
    }
}

public class BwmsWorldNodeSetup extends IScriptable {
    private let m_path: String;
    private let m_index: Int32;

    public static func Create(path: String, index: Int32) -> ref<BwmsWorldNodeSetup> {
        let setup: ref<BwmsWorldNodeSetup> = new BwmsWorldNodeSetup();
        setup.m_path = path;
        setup.m_index = index;
        return setup;
    }

    public func GetSectorPath() -> String {
        return this.m_path;
    }

    public func GetIndex() -> Int32 {
        return this.m_index;
    }

    public func IsValid() -> Bool {
        let total: Int32 = BwmsSectorCount(this.m_path, 2);
        return this.m_index >= 0 && this.m_index < total;
    }

    public func GetNodeIndex() -> Int32 {
        let bruto: Int32 = BwmsSectorSetup(this.m_path, this.m_index, 112);
        return bruto & 524287;
    }

    public func GetTransform() -> Transform {
        let transform: Transform;
        transform.position = this.GetPosition();
        transform.orientation = this.GetOrientation();
        return transform;
    }

    public func GetPosition() -> Vector4 {
        return new Vector4(this.F(0), this.F(4), this.F(8), this.F(12));
    }

    public func GetOrientation() -> Quaternion {
        let q: Quaternion;
        q.i = this.F(16);
        q.j = this.F(20);
        q.k = this.F(24);
        q.r = this.F(28);
        return q;
    }

    public func GetScale() -> Vector3 {
        return new Vector3(this.F(32), this.F(36), this.F(40));
    }

    public func GetNodeRef() -> NodeRef {
        let ref: NodeRef = BwmsHashToNodeRef(this.U(88));
        return ref;
    }

    public func GetGlobalNodeID() -> Uint64 {
        return this.U(88);
    }

    public func GetProxyNodeID() -> Uint64 {
        return this.U(96);
    }

    public func GetStreamingPosition() -> Vector3 {
        return new Vector3(this.F(56), this.F(60), this.F(64));
    }

    public func GetStreamingDistance() -> Float {
        return this.F(124);
    }

    public func GetSecondaryRefPointPosition() -> Vector3 {
        return new Vector3(this.F(44), this.F(48), this.F(52));
    }

    public func GetSecondaryRefPointDistance() -> Float {
        return this.F(120);
    }

    public func SetNodeIndex(index: Int32) -> Bool {
        let ok: Bool = BwmsSectorSetupSetNodeIndex(this.m_path, this.m_index, index);
        return ok;
    }

    public func SetTransform(transform: Transform) -> Bool {
        let posicao: Bool = this.SetPosition(transform.position);
        let orientacao: Bool = this.SetOrientation(transform.orientation);
        return posicao && orientacao;
    }

    public func SetPosition(position: Vector4) -> Bool {
        return this.SetF(0, position.X) && this.SetF(4, position.Y) && this.SetF(8, position.Z) && this.SetF(12, position.W);
    }

    public func SetOrientation(orientation: Quaternion) -> Bool {
        return this.SetF(16, orientation.i) && this.SetF(20, orientation.j) && this.SetF(24, orientation.k) && this.SetF(28, orientation.r);
    }

    public func SetScale(scale: Vector3) -> Bool {
        return this.SetF(32, scale.X) && this.SetF(36, scale.Y) && this.SetF(40, scale.Z);
    }

    public func SetNodeRef(ref: NodeRef) -> Bool {
        let hash: Uint64 = BwmsNodeRefToHash(ref);
        return this.SetU(88, hash);
    }

    public func SetGlobalNodeID(id: Uint64) -> Bool {
        return this.SetU(88, id);
    }

    public func SetProxyNodeID(id: Uint64) -> Bool {
        return this.SetU(96, id);
    }

    public func SetStreamingPosition(position: Vector3) -> Bool {
        return this.SetF(56, position.X) && this.SetF(60, position.Y) && this.SetF(64, position.Z);
    }

    public func SetStreamingDistance(distance: Float) -> Bool {
        return this.SetF(124, distance);
    }

    public func SetSecondaryRefPointPosition(position: Vector3) -> Bool {
        return this.SetF(44, position.X) && this.SetF(48, position.Y) && this.SetF(52, position.Z);
    }

    public func SetSecondaryRefPointDistance(distance: Float) -> Bool {
        return this.SetF(120, distance);
    }

    private func F(offset: Int32) -> Float {
        let valor: Float = BwmsSectorSetupF32(this.m_path, this.m_index, offset);
        return valor;
    }

    private func U(offset: Int32) -> Uint64 {
        let valor: Uint64 = BwmsSectorSetupU64(this.m_path, this.m_index, offset);
        return valor;
    }

    private func SetF(offset: Int32, value: Float) -> Bool {
        let ok: Bool = BwmsSectorSetupSetF32(this.m_path, this.m_index, offset, value);
        return ok;
    }

    private func SetU(offset: Int32, value: Uint64) -> Bool {
        let ok: Bool = BwmsSectorSetupSetU64(this.m_path, this.m_index, offset, value);
        return ok;
    }
}
