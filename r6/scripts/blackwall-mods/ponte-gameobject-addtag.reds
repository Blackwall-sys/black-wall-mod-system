native func BwmsGameObjectAddTag(obj: ref<IScriptable>, tag: CName) -> Bool

@addMethod(GameObject)
public func AddTag(tag: CName) -> Void {
    BwmsGameObjectAddTag(this, tag);
}
