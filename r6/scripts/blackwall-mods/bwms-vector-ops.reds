public static func OperatorAdd(a: Vector2, b: Vector2) -> Vector2 {
    let r: Vector2;
    r.X = a.X + b.X;
    r.Y = a.Y + b.Y;
    return r;
}

public static func OperatorSubtract(a: Vector2, b: Vector2) -> Vector2 {
    let r: Vector2;
    r.X = a.X - b.X;
    r.Y = a.Y - b.Y;
    return r;
}

public static func OperatorMultiply(a: Vector2, k: Float) -> Vector2 {
    let r: Vector2;
    r.X = a.X * k;
    r.Y = a.Y * k;
    return r;
}

public static func OperatorDivide(a: Vector2, k: Float) -> Vector2 {
    let r: Vector2;
    if AbsF(k) < 0.00001 {
        return a;
    }
    r.X = a.X / k;
    r.Y = a.Y / k;
    return r;
}

public static func OperatorAdd(a: Vector3, b: Vector3) -> Vector3 {
    let r: Vector3;
    r.X = a.X + b.X;
    r.Y = a.Y + b.Y;
    r.Z = a.Z + b.Z;
    return r;
}

public static func OperatorSubtract(a: Vector3, b: Vector3) -> Vector3 {
    let r: Vector3;
    r.X = a.X - b.X;
    r.Y = a.Y - b.Y;
    r.Z = a.Z - b.Z;
    return r;
}

public static func OperatorMultiply(a: Vector3, k: Float) -> Vector3 {
    let r: Vector3;
    r.X = a.X * k;
    r.Y = a.Y * k;
    r.Z = a.Z * k;
    return r;
}

public static func OperatorDivide(a: Vector3, k: Float) -> Vector3 {
    let r: Vector3;
    if AbsF(k) < 0.00001 {
        return a;
    }
    r.X = a.X / k;
    r.Y = a.Y / k;
    r.Z = a.Z / k;
    return r;
}

public abstract class BwmsVec {

    public static func Make2(x: Float, y: Float) -> Vector2 {
        let r: Vector2;
        r.X = x;
        r.Y = y;
        return r;
    }

    public static func Make3(x: Float, y: Float, z: Float) -> Vector3 {
        let r: Vector3;
        r.X = x;
        r.Y = y;
        r.Z = z;
        return r;
    }

    public static func Dot2(a: Vector2, b: Vector2) -> Float {
        return a.X * b.X + a.Y * b.Y;
    }

    public static func Dot3(a: Vector3, b: Vector3) -> Float {
        return a.X * b.X + a.Y * b.Y + a.Z * b.Z;
    }

    public static func Length2(a: Vector2) -> Float {
        return SqrtF(a.X * a.X + a.Y * a.Y);
    }

    public static func Length3(a: Vector3) -> Float {
        return SqrtF(a.X * a.X + a.Y * a.Y + a.Z * a.Z);
    }

    public static func Lerp2(a: Vector2, b: Vector2, t: Float) -> Vector2 {
        let r: Vector2;
        r.X = a.X + (b.X - a.X) * t;
        r.Y = a.Y + (b.Y - a.Y) * t;
        return r;
    }
}

public static func BwmsQuaternionFromAxisAngle(axis: Vector4, angle: Float) -> Quaternion {
    let result: Quaternion;
    Quaternion.SetAxisAngle(result, axis, angle);
    return result;
}

public struct BwmsRaycastResult {
    public let hit: Bool;
    public let trace: TraceResult;
}

public static func BwmsRaycastByCollisionGroup(queries: ref<SpatialQueriesSystem>, start: Vector4,
    end: Vector4, opt group: CName, opt staticOnly: Bool, opt dynamicOnly: Bool) -> BwmsRaycastResult {
    let result: BwmsRaycastResult;
    let trace: TraceResult;
    result.hit = queries.SyncRaycastByCollisionGroup(start, end, group, trace, staticOnly, dynamicOnly);
    result.trace = trace;
    return result;
}
