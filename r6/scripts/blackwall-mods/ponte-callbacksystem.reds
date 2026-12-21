public enum CallbackRunMode {
    Default = 0,
    Once = 1,
    OncePerTarget = 2,
}
public enum CallbackLifetime {
    Session = 0,
    Forever = 1,
}

@addMethod(CallbackSystemHandler)
public final func SetRunMode(runMode: CallbackRunMode) -> ref<CallbackSystemHandler> {
    if Equals(runMode, CallbackRunMode.Once) {
        this.SetRunMode(gameCallbackRunMode.Once);
    } else {
        if Equals(runMode, CallbackRunMode.OncePerTarget) {
            this.SetRunMode(gameCallbackRunMode.OncePerTarget);
        } else {
            this.SetRunMode(gameCallbackRunMode.Default);
        };
    };
    return this;
}

@addMethod(CallbackSystemHandler)
public final func SetLifetime(lifetime: CallbackLifetime) -> ref<CallbackSystemHandler> {
    if Equals(lifetime, CallbackLifetime.Forever) {
        this.SetLifetime(gameCallbackLifetime.Forever);
    } else {
        this.SetLifetime(gameCallbackLifetime.Session);
    };
    return this;
}

@addMethod(CallbackSystemHandler)
public native func HasTarget(target: ref<CallbackSystemTarget>) -> Bool

@addMethod(CallbackSystemEvent)
public native func GetEventName() -> CName

@addMethod(IGameSystem)
public final func RegisterStaticCallback(evento: CName, classe: CName, metodo: CName, opt persistente: Bool) -> ref<CallbackSystemHandler> {
    if !IsDefined(this as CallbackSystem) { return null; };
    return BwmsRegisterStaticCallback(evento, classe, metodo, persistente);
}

public static native func BwmsRegisterStaticCallback(eventName: CName, target: CName, function: CName, sticky: Bool) -> ref<CallbackSystemHandler>

@addMethod(InputTarget)
public static func Key(key: EInputKey, action: EInputAction) -> ref<InputTarget> {
    let alvo: ref<InputTarget> = BwmsInputTargetKey(key, action);
    return alvo;
}

public static native func BwmsInputTargetKey(key: EInputKey, action: EInputAction) -> ref<InputTarget>

public native class ComponentTarget extends CallbackSystemTarget {
    public static native func ID(id: CRUID) -> ref<ComponentTarget>
    public static native func Name(name: CName) -> ref<ComponentTarget>
}

public native class inkWidgetTarget extends CallbackSystemTarget {
    public static native func Controller(type: CName) -> ref<inkWidgetTarget>
    public static native func Library(library: ResRef, opt item: CName) -> ref<inkWidgetTarget>
}

public native class DynamicEntityTarget extends CallbackSystemTarget {
    public static native func Tag(tag: CName) -> ref<DynamicEntityTarget>
    public static native func Tags(tags: array<CName>) -> ref<DynamicEntityTarget>
}

public native class StaticEntityTarget extends CallbackSystemTarget {
    public static native func Tag(tag: CName) -> ref<StaticEntityTarget>
    public static native func Tags(tags: array<CName>) -> ref<StaticEntityTarget>
}

public native class EntityTarget extends CallbackSystemTarget {
    public static native func ID(entityID: EntityID) -> ref<EntityTarget>
    public static native func Type(entityType: CName) -> ref<EntityTarget>
    public static native func RecordID(recordID: TweakDBID) -> ref<EntityTarget>
    public static native func Template(templatePath: ResRef) -> ref<EntityTarget>
    public static native func Appearance(appearanceName: CName) -> ref<EntityTarget>
    public static native func Definition(appearancePath: ResRef, opt definitionName: CName) -> ref<EntityTarget>
}

public native class KeyInputEvent extends CallbackSystemEvent {
    public native func GetAction() -> EInputAction
    public native func GetKey() -> EInputKey
    public native func IsShiftDown() -> Bool
    public native func IsControlDown() -> Bool
    public native func IsAltDown() -> Bool
}

public native class AxisInputEvent extends KeyInputEvent {
    public native func GetValue() -> Float
    public native func GetMouseX() -> Uint32
    public native func GetMouseY() -> Uint32
}

public native class VehicleLightControlEvent extends EntityLifecycleEvent {
    public native func IsEnabled() -> Bool
    public native func IsLightType(lightType: vehicleELightType) -> Bool
}

public native class EntityComponentEvent extends EntityLifecycleEvent {
    public native func GetComponent() -> wref<IComponent>
}

public native class inkWidgetSpawnEvent extends CallbackSystemEvent {
    public native func GetLibraryPath() -> Uint64
    public native func GetItemName() -> CName
    public native func GetItemInstance() -> ref<IScriptable>
}

public static native func BwmsToggleWidgetSpawnEvent(state: Bool) -> Bool

public native class EntityLifecycleEvent extends CallbackSystemEvent {
    public native func GetEntity() -> wref<Entity>
}

public static native func BwmsGetCallbackSystem() -> ref<CallbackSystem>
