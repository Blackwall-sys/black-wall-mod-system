native func BwmsDistantLightCount(resource: ref<IScriptable>) -> Int32;
native func BwmsDistantLightRead(resource: ref<IScriptable>, index: Int32, field: Int32) -> Float;
native func BwmsDistantLightWrite(resource: ref<IScriptable>, index: Int32, field: Int32, value: Float) -> Bool;

public importonly class CDistantLightsResource extends resStreamedResource {}

public class CDistantLightsResourceEntryWrapper extends IScriptable {
    private let resource: ref<BwmsSerializable>;
    private let index: Int32;

    public static func FromResource(resource: ref<BwmsSerializable>, index: Int32) -> ref<CDistantLightsResourceEntryWrapper> {
        if !IsDefined(resource) || index < 0 || index >= resource.GetEntryCount() {
            return null;
        };
        let luz = new CDistantLightsResourceEntryWrapper();
        luz.resource = resource;
        luz.index = index;
        return luz;
    }

    private func Read(field: Int32) -> Float {
        return BwmsDistantLightRead(this.resource, this.index, field);
    }

    private func Write(field: Int32, value: Float) -> Void {
        let ok = BwmsDistantLightWrite(this.resource, this.index, field, value);
    }

    public func GetColor() -> Color {
        let rgb = Cast<Int32>(this.Read(0));
        return new Color(Cast<Uint8>(rgb & 255), Cast<Uint8>((rgb / 256) & 255), Cast<Uint8>(rgb / 65536), Cast<Uint8>(0));
    }

    public func SetColor(value: Color) -> Void {
        let rgb = Cast<Int32>(value.Red) + 256 * Cast<Int32>(value.Green) + 65536 * Cast<Int32>(value.Blue);
        this.Write(0, Cast<Float>(rgb));
    }

    public func GetField03() -> Uint8 {
        return Cast<Uint8>(Cast<Int32>(this.Read(1)));
    }

    public func SetField03(value: Uint8) -> Void {
        this.Write(1, Cast<Float>(Cast<Int32>(value)));
    }

    public func GetIntensity() -> Float {
        return this.Read(2);
    }

    public func SetIntensity(value: Float) -> Void {
        this.Write(2, value);
    }

    public func GetRadius() -> Float {
        return this.Read(3);
    }

    public func SetRadius(value: Float) -> Void {
        this.Write(3, value);
    }

    public func GetFadeDistance() -> Float {
        return this.Read(4);
    }

    public func SetFadeDistance(value: Float) -> Void {
        this.Write(4, value);
    }

    public func GetField0C() -> Uint16 {
        return Cast<Uint16>(Cast<Int32>(this.Read(5)));
    }

    public func SetField0C(value: Uint16) -> Void {
        this.Write(5, Cast<Float>(Cast<Int32>(value)));
    }

    public func GetDirX() -> Float {
        return this.Read(6);
    }

    public func SetDirX(value: Float) -> Void {
        this.Write(6, value);
    }

    public func GetDirY() -> Float {
        return this.Read(7);
    }

    public func SetDirY(value: Float) -> Void {
        this.Write(7, value);
    }

    public func GetPosX() -> Float {
        return this.Read(8);
    }

    public func SetPosX(value: Float) -> Void {
        this.Write(8, value);
    }

    public func GetPosY() -> Float {
        return this.Read(9);
    }

    public func SetPosY(value: Float) -> Void {
        this.Write(9, value);
    }

    public func GetPosZ() -> Float {
        return this.Read(10);
    }

    public func SetPosZ(value: Float) -> Void {
        this.Write(10, value);
    }

    public func HasZFlip() -> Bool {
        return this.Read(11) != 0.0;
    }

    public func SetZFlip(value: Bool) -> Void {
        this.Write(11, value ? 1.0 : 0.0);
    }

    public func HasFlag141() -> Bool {
        return this.Read(12) != 0.0;
    }

    public func SetFlag141(value: Bool) -> Void {
        this.Write(12, value ? 1.0 : 0.0);
    }

    public func HasFlag142() -> Bool {
        return this.Read(13) != 0.0;
    }

    public func SetFlag142(value: Bool) -> Void {
        this.Write(13, value ? 1.0 : 0.0);
    }

    public func HasFlag143() -> Bool {
        return this.Read(14) != 0.0;
    }

    public func SetFlag143(value: Bool) -> Void {
        this.Write(14, value ? 1.0 : 0.0);
    }

    public func GetAngle() -> Float {
        return this.Read(15);
    }

    public func SetAngle(value: Float) -> Void {
        this.Write(15, value);
    }
}
