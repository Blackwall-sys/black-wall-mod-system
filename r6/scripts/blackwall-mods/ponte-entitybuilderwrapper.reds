public native class EntityBuilderWrapper extends IScriptable {
    public native func GetRecordID() -> TweakDBID
    public native func GetEntityID() -> EntityID
    public native func GetAppearanceName() -> CName
    public native func HasEntity() -> Bool
    public native func HasAppearance() -> Bool
    public native func HasCustomAppearances() -> Bool
    public native func GetTemplatePath() -> ResRef
    public native func GetEntityType() -> CName
    public native func HasEntityParams() -> Bool
    public native func GetTemplate() -> ref<EntityBuilderTemplateWrapper>
    public native func GetAppearance() -> ref<EntityBuilderAppearanceWrapper>
    public native func GetCustomAppearances() -> array<ref<EntityBuilderAppearanceWrapper>>
}

public native class EntityBuilderTemplateWrapper extends IScriptable {
    public native func GetResourcePath() -> ResRef
    public native func GetAppearanceName() -> CName
    public native func GetEntity() -> ref<Entity>
    public native func GetComponents() -> array<ref<IComponent>>
    public native func AddComponent(component: ref<IComponent>) -> Void
}

public native class EntityBuilderAppearanceWrapper extends IScriptable {
    public native func GetResourcePath() -> ResRef
    public native func GetDefinitionName() -> CName
    public native func GetComponents() -> array<ref<IComponent>>
    public native func AddComponent(component: ref<IComponent>) -> Void
}

public native class EntityBuilderEvent extends CallbackSystemEvent {
    public native func GetEntityBuilder() -> ref<EntityBuilderWrapper>
}
