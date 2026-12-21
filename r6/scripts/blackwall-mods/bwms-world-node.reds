native func BwmsNodeInstanceF32(id: Uint64, target: Int32, offset: Int32) -> Float
native func BwmsNodeInstanceU64(id: Uint64, target: Int32, offset: Int32) -> Uint64
native func BwmsNodeInstanceNodeClass(id: Uint64) -> CName
native func BwmsSectorNodeField(path: String, index: Int32, name: String, inner: Int32, width: Int32) -> Uint64
native func BwmsSectorNodeArraySize(path: String, index: Int32, offset: Int32) -> Int32
native func BwmsSectorNodeArrayF32(path: String, index: Int32, offset: Int32, element: Int32, stride: Int32, inner: Int32) -> Float
native func BwmsSectorNodeArrayU32(path: String, index: Int32, offset: Int32, element: Int32, stride: Int32, inner: Int32) -> Uint32

native func BwmsSectorNodeClassHash(path: String, i: Int32) -> Uint64;

native func BwmsSectorCookedTransformCount(path: String, node: Int32) -> Int32;

public class BwmsWorldNodeInstance {
    private let m_id: Uint64;

    public static func FromID(id: Uint64) -> ref<BwmsWorldNodeInstance> {
        let classe: CName = BwmsNodeInstanceNodeClass(id);
        if !IsNameValid(classe) {
            return null;
        }
        let i: ref<BwmsWorldNodeInstance> = new BwmsWorldNodeInstance();
        i.m_id = id;
        return i;
    }

    public static func FromSectorSetup(sector: String, index: Int32) -> ref<BwmsWorldNodeInstance> {
        let id: Uint64 = BwmsSectorSetupU64(sector, index, 88);
        if id == 0ul {
            return null;
        }
        let i: ref<BwmsWorldNodeInstance> = BwmsWorldNodeInstance.FromID(id);
        return i;
    }

    public func GetID() -> Uint64 {
        return this.m_id;
    }

    public func GetNodeClass() -> CName {
        let classe: CName = BwmsNodeInstanceNodeClass(this.m_id);
        return classe;
    }

    public func GetPosition() -> Vector4 {
        let x: Float = BwmsNodeInstanceF32(this.m_id, 0, 48);
        let y: Float = BwmsNodeInstanceF32(this.m_id, 0, 52);
        let z: Float = BwmsNodeInstanceF32(this.m_id, 0, 56);
        let w: Float = BwmsNodeInstanceF32(this.m_id, 0, 60);
        return Vector4(x, y, z, w);
    }

    public func GetOrientation() -> Quaternion {
        let i: Float = BwmsNodeInstanceF32(this.m_id, 0, 64);
        let j: Float = BwmsNodeInstanceF32(this.m_id, 0, 68);
        let k: Float = BwmsNodeInstanceF32(this.m_id, 0, 72);
        let r: Float = BwmsNodeInstanceF32(this.m_id, 0, 76);
        return Quaternion(i, j, k, r);
    }

    public func GetTransform() -> Transform {
        let t: Transform;
        t.position = this.GetPosition();
        t.orientation = this.GetOrientation();
        return t;
    }

    public func GetScale() -> Vector3 {
        let x: Float = BwmsNodeInstanceF32(this.m_id, 0, 80);
        let y: Float = BwmsNodeInstanceF32(this.m_id, 0, 84);
        let z: Float = BwmsNodeInstanceF32(this.m_id, 0, 88);
        return Vector3(x, y, z);
    }

    public func GetGlobalNodeID() -> Uint64 {
        let v: Uint64 = BwmsNodeInstanceU64(this.m_id, 0, 128);
        return v;
    }

    public func GetProxyNodeID() -> Uint64 {
        let v: Uint64 = BwmsNodeInstanceU64(this.m_id, 1, 96);
        return v;
    }

    public func GetStreamingDistance() -> Float {
        let v: Float = BwmsNodeInstanceF32(this.m_id, 1, 124);
        return v;
    }

    public func GetInstanceClass() -> CName {
        let h: Uint64 = BwmsNodeInstanceInfo(this.m_id, 0);
        let classe: CName = BwmsHashToName(h);
        return classe;
    }

    public func GetState() -> Int32 {
        let v: Uint64 = BwmsNodeInstanceInfo(this.m_id, 1);
        return Cast<Int32>(v);
    }

    public func IsInitialized() -> Bool {
        return (this.GetState() / 2) % 2 == 1;
    }

    public func IsAttached() -> Bool {
        return (this.GetState() / 32) % 2 == 1;
    }

    public func IsVisible() -> Bool {
        return (this.GetState() / 512) % 2 == 1;
    }

    public func GetLoadedObjectClass() -> CName {
        let h: Uint64 = BwmsNodeInstanceInfo(this.m_id, 2);
        let classe: CName = BwmsHashToName(h);
        return classe;
    }
}

native func BwmsNodeInstanceInfo(id: Uint64, what: Int32) -> Uint64

public class BwmsInstancedMeshNode {
    private let m_sector: String;
    private let m_index: Int32;

    public static func FromSector(sector: String, index: Int32) -> ref<BwmsInstancedMeshNode> {
        let h: Uint64 = BwmsSectorNodeClassHash(sector, index);
        let classe: CName = BwmsHashToName(h);
        if !Equals(classe, n"worldInstancedMeshNode") {
            return null;
        }
        let n: ref<BwmsInstancedMeshNode> = new BwmsInstancedMeshNode();
        n.m_sector = sector;
        n.m_index = index;
        return n;
    }

    private func Field(name: String, inner: Int32, width: Int32) -> Uint64 {
        let v: Uint64 = BwmsSectorNodeField(this.m_sector, this.m_index, name, inner, width);
        return v;
    }

    public func GetMesh() -> ResRef {
        let h: Uint64 = this.Field("mesh", 0, 8);
        let r: ResRef = BwmsHashToResRef(h);
        return r;
    }

    public func GetMeshHash() -> Uint64 {
        let h: Uint64 = this.Field("mesh", 0, 8);
        return h;
    }

    public func GetMeshAppearance() -> CName {
        let h: Uint64 = this.Field("meshAppearance", 0, 8);
        let n: CName = BwmsHashToName(h);
        return n;
    }

    public func GetCastShadows() -> Int32 {
        let v: Uint64 = this.Field("castShadows", 0, 1);
        return Cast<Int32>(v);
    }

    public func GetCastLocalShadows() -> Int32 {
        let v: Uint64 = this.Field("castLocalShadows", 0, 1);
        return Cast<Int32>(v);
    }

    public func GetOccluderType() -> Int32 {
        let v: Uint64 = this.Field("occluderType", 0, 1);
        return Cast<Int32>(v);
    }

    public func GetMeshLODScales() -> Uint32 {
        let v: Uint64 = this.Field("meshLODScales", 0, 4);
        return Cast<Uint32>(v);
    }

    public func GetOccluderAutohideDistanceScale() -> Uint8 {
        let v: Uint64 = this.Field("occluderAutohideDistanceScale", 0, 1);
        return Cast<Uint8>(v);
    }

    public func GetVersion() -> Uint8 {
        let v: Uint64 = this.Field("version", 0, 1);
        return Cast<Uint8>(v);
    }

    private func IsCooked() -> Bool {
        let version: Uint8 = this.GetVersion();
        return Cast<Int32>(version) == 2;
    }

    public func GetTransformsStartIndex() -> Uint32 {
        if this.IsCooked() { return Cast<Uint32>(0); };
        let v: Uint64 = this.Field("worldTransformsBuffer", 16, 4);
        return Cast<Uint32>(v);
    }

    public func GetTransformsCount() -> Uint32 {
        if this.IsCooked() {
            let count: Int32 = BwmsSectorCookedTransformCount(this.m_sector, this.m_index);
            return Cast<Uint32>(count);
        };
        let v: Uint64 = this.Field("worldTransformsBuffer", 20, 4);
        return Cast<Uint32>(v);
    }

    public func GetBoundingBoxCount() -> Int32 {
        let offset: Int32 = this.IsCooked() ? 112 : 80;
        let n: Int32 = BwmsSectorNodeArraySize(this.m_sector, this.m_index, offset);
        return n;
    }

    public func GetStreamingDistanceCount() -> Int32 {
        if this.IsCooked() { return 0; };
        let n: Int32 = BwmsSectorNodeArraySize(this.m_sector, this.m_index, 96);
        return n;
    }

    public func GetInstanceBatchCount() -> Int32 {
        if this.IsCooked() { return 0; };
        let n: Int32 = BwmsSectorNodeArraySize(this.m_sector, this.m_index, 112);
        return n;
    }

    private func BoxValue(i: Int32, inner: Int32) -> Float {
        let cooked: Bool = this.IsCooked();
        let v: Float = BwmsSectorNodeArrayF32(this.m_sector, this.m_index, cooked ? 112 : 80, i, cooked ? 64 : 32, inner);
        return v;
    }

    public func GetBoundingBox(i: Int32) -> Box {
        let b: Box;
        let minX: Float = this.BoxValue(i, 0);
        let minY: Float = this.BoxValue(i, 4);
        let minZ: Float = this.BoxValue(i, 8);
        let minW: Float = this.BoxValue(i, 12);
        let maxX: Float = this.BoxValue(i, 16);
        let maxY: Float = this.BoxValue(i, 20);
        let maxZ: Float = this.BoxValue(i, 24);
        let maxW: Float = this.BoxValue(i, 28);
        b.Min = Vector4(minX, minY, minZ, minW);
        b.Max = Vector4(maxX, maxY, maxZ, maxW);
        return b;
    }

    public func GetStreamingDistance(i: Int32) -> Float {
        let v: Float = BwmsSectorNodeArrayF32(this.m_sector, this.m_index, 96, i, 4, 0);
        return v;
    }

    public func GetInstanceBatch(i: Int32) -> Uint32 {
        let v: Uint32 = BwmsSectorNodeArrayU32(this.m_sector, this.m_index, 112, i, 4, 0);
        return v;
    }
}
