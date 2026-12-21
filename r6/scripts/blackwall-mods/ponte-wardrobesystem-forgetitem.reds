native func BwmsWardrobeForgetByTDBID(sys: ref<IScriptable>, tdbid: Uint64) -> Int32

@addMethod(WardrobeSystem)
public func ForgetItemID(itemID: ItemID) -> Bool {
    let tdbid: TweakDBID = ItemID.GetTDBID(itemID);
    let n: Int32 = BwmsWardrobeForgetByTDBID(this, TDBID.ToNumber(tdbid));
    return n > 0;
}

@addMethod(WardrobeSystem)
public func BwmsForgetByTDBID(tdbid: TweakDBID) -> Int32 {
    return BwmsWardrobeForgetByTDBID(this, TDBID.ToNumber(tdbid));
}
