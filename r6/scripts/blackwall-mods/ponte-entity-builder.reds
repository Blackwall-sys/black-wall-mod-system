native func BwmsEntityAddComponent(entity: ref<Entity>, component: ref<IComponent>) -> Bool;

@addMethod(Entity)
public func AddComponent(component: ref<IComponent>) -> Void {
    BwmsEntityAddComponent(this, component);
}

native func BwmsEntityFindComponentByType(entity: ref<Entity>, type: CName) -> ref<IComponent>;

@addMethod(Entity)
public func FindComponentByType(type: CName) -> ref<IComponent> {
    return BwmsEntityFindComponentByType(this, type);
}

native func BwmsEntityGetComponents(entity: ref<Entity>) -> array<ref<IComponent>>;

@addMethod(Entity)
public func GetComponents() -> array<ref<IComponent>> {
    return BwmsEntityGetComponents(this);
}

native func BwmsEntityGetTemplatePath(entity: ref<Entity>) -> ResRef;

@addMethod(Entity)
public func GetTemplatePath() -> ResRef {
    return BwmsEntityGetTemplatePath(this);
}

native func BwmsEntityGetTransformComponent(entity: ref<Entity>) -> ref<IPlacedComponent>;

@addMethod(Entity)
public func SetWorldTransform(transform: WorldTransform) -> Bool {
    let placed: ref<IPlacedComponent> = BwmsEntityGetTransformComponent(this);
    if !IsDefined(placed) {
        return false;
    }
    placed.SetLocalTransform(
        WorldPosition.ToVector4(WorldTransform.GetWorldPosition(transform)),
        WorldTransform.GetOrientation(transform)
    );
    return true;
}

native func BwmsEntityApplyMorphTarget(entity: ref<Entity>, target: CName, region: CName, value: Float) -> Bool;

@addMethod(Entity)
public func ApplyMorphTarget(target: CName, region: CName, value: Float) -> Bool {
    return BwmsEntityApplyMorphTarget(this, target, region, value);
}
