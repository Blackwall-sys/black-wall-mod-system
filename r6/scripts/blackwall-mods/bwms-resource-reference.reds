native func BwmsGetResourceReferencePath(owner: ref<IScriptable>, propName: CName) -> Uint64

native func BwmsIsResourceReferenceLoaded(owner: ref<IScriptable>, propName: CName) -> Bool
native func BwmsGetResourceReferenceResource(owner: ref<IScriptable>, propName: CName) -> ref<IScriptable>

native func BwmsLoadResourceReference(owner: ref<IScriptable>, propName: CName, path: Uint64) -> Bool
