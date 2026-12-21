native func BwmsGameObjectRemoveTag(obj: ref<IScriptable>, tag: CName) -> Bool
native func BwmsGameObjectTagCount(obj: ref<IScriptable>) -> Int32
native func BwmsGameObjectClearTags(obj: ref<IScriptable>) -> Bool

@addMethod(GameObject)
public func RemoveTag(tag: CName) -> Void {
    BwmsGameObjectRemoveTag(this, tag);
}

@addMethod(GameObject)
public func TagCount() -> Int32 {
    return BwmsGameObjectTagCount(this);
}

@addMethod(GameObject)
public func IsEmptyOfTags() -> Bool {
    return this.TagCount() == 0;
}

@addMethod(GameObject)
public func ClearTags() -> Void {
    BwmsGameObjectClearTags(this);
}

@addMethod(GameObject)
public func HasTags(tags: array<CName>) -> Bool {
    let i: Int32 = 0;
    while i < ArraySize(tags) {
        if !this.HasTag(tags[i]) {
            return false;
        }
        i += 1;
    }
    return true;
}

@addMethod(GameObject)
public func AddTags(tags: array<CName>) -> Void {
    let i: Int32 = 0;
    while i < ArraySize(tags) {
        this.AddTag(tags[i]);
        i += 1;
    }
}

@addMethod(GameObject)
public func RemoveTags(tags: array<CName>) -> Void {
    let i: Int32 = 0;
    while i < ArraySize(tags) {
        this.RemoveTag(tags[i]);
        i += 1;
    }
}
