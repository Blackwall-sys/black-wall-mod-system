native func BwmsTweakIsOriginalRecord(id: TweakDBID) -> Bool;
native func BwmsTweakGetOriginalParent(id: TweakDBID) -> TweakDBID;
native func BwmsTweakGetDescendantCount(id: TweakDBID) -> Int32;
native func BwmsTweakGetDescendant(id: TweakDBID, index: Int32) -> TweakDBID;
native func BwmsTweakGetName(id: TweakDBID) -> String;
native func BwmsTweakRegisterName(name: String) -> TweakDBID;
native func BwmsTweakRemoveRecord(id: TweakDBID) -> Bool;
