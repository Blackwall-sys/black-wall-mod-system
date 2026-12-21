@addField(inkScrollController)
public native let direction: inkEScrollDirection;

@addField(inkScrollController)
public native let position: Float;

@addField(inkScrollController)
public native let scrollDelta: Float;

@addField(inkScrollController)
public native let viewportSize: Vector2;

@addField(inkScrollController)
public native let contentSize: Vector2;

public native struct gameuiPuppetPreviewCameraSetup {
    public native let slotName: CName;
    public native let cameraZoom: Float;
    public native let interpolationTime: Float;
}

public native struct gameuiPuppetPreviewCameraController {
    public native let cameraSetup: array<gameuiPuppetPreviewCameraSetup>;
    public native let transitionDelay: Float;
}

@addField(inkPuppetPreviewGameController)
public native let cameraController: gameuiPuppetPreviewCameraController;

@addMethod(inkImage)
public func SetNineSliceScale(enable: Bool) -> Void {
    this.useNineSliceScale = enable;
}

@addMethod(inkImage)
public func UsesNineSliceScale() -> Bool {
    return this.useNineSliceScale;
}

@addMethod(inkImage)
public func SetNineSliceGrid(grid: inkMargin) -> Void {
    this.nineSliceScale = grid;
}

@addMethod(inkImage)
public func GetNineSliceGrid() -> inkMargin {
    return this.nineSliceScale;
}

@addMethod(inkImage)
public func GetTileHAlign() -> inkEHorizontalAlign {
    return this.tileHAlign;
}

@addMethod(inkImage)
public func SetTileHAlign(align: inkEHorizontalAlign) -> Void {
    this.tileHAlign = align;
}

@addMethod(inkImage)
public func GetTileVAlign() -> inkEVerticalAlign {
    return this.tileVAlign;
}

@addMethod(inkImage)
public func SetTileVAlign(align: inkEVerticalAlign) -> Void {
    this.tileVAlign = align;
}
