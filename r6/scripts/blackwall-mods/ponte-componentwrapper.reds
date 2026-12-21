native func BwmsComponentGetChunkMask(component: ref<IComponent>) -> Uint64
native func BwmsComponentSetChunkMask(component: ref<IComponent>, mask: Uint64) -> Bool
native func BwmsComponentRefreshAppearance(component: ref<IComponent>) -> Bool

@addMethod(IComponent)
public func GetChunkMask() -> Uint64 {
    return BwmsComponentGetChunkMask(this);
}

@addMethod(IComponent)
public func SetChunkMask(mask: Uint64) -> Bool {
    return BwmsComponentSetChunkMask(this, mask);
}

@addMethod(IComponent)
public func RefreshAppearance() -> Bool {
    return BwmsComponentRefreshAppearance(this);
}

native func BwmsComponentGetResourcePath(component: ref<IComponent>) -> ResRef
native func BwmsComponentSetResourcePath(component: ref<IComponent>, path: ResRef) -> Bool
native func BwmsComponentGetMeshAppearanceName(component: ref<IComponent>) -> CName
native func BwmsComponentSetAppearanceName(component: ref<IComponent>, appearance: CName) -> Bool
native func BwmsComponentIsMeshComponent(component: ref<IComponent>) -> Bool
native func BwmsComponentLoadResource(component: ref<IComponent>) -> Bool
native func BwmsComponentLoadResourceToken(component: ref<IComponent>) -> Uint64
native func BwmsComponentResetMaterialCache(component: ref<IComponent>) -> Bool

@addMethod(IComponent)
public func LoadResource() -> Bool {
    return BwmsComponentLoadResource(this);
}

@addMethod(IComponent)
public func LoadResourceToken() -> ref<ResourceToken> {
    let id: Uint64 = BwmsComponentLoadResourceToken(this);
    if id == 0ul {
        return null;
    }
    return ResourceToken.FromId(id);
}

@addMethod(IComponent)
public func ResetMaterialCache() -> Bool {
    return BwmsComponentResetMaterialCache(this);
}

@addMethod(IComponent)
public func GetResourcePath() -> ResRef {
    return BwmsComponentGetResourcePath(this);
}

@addMethod(IComponent)
public func SetResourcePath(path: ResRef) -> Bool {
    return BwmsComponentSetResourcePath(this, path);
}

@addMethod(IComponent)
public func GetMeshAppearanceName() -> CName {
    return BwmsComponentGetMeshAppearanceName(this);
}

@addMethod(IComponent)
public func SetAppearanceName(appearance: CName) -> Bool {
    return BwmsComponentSetAppearanceName(this, appearance);
}

@addMethod(IComponent)
public func IsMeshComponent() -> Bool {
    return BwmsComponentIsMeshComponent(this);
}
