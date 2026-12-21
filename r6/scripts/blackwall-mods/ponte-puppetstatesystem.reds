public class PuppetStateSystem extends ScriptableSystem {
    public func GetBodyTypeSuffix(itemID: ItemID, owner: wref<GameObject>, suffixRecord: ref<ItemsFactoryAppearanceSuffixBase_Record>) -> String {
        let tipo: CName = ArchiveXL.GetBodyType(owner);
        return Equals(tipo, n"BaseBody") ? "BaseBody" : NameToString(tipo);
    }

    public func GetArmsStateSuffix(itemID: ItemID, owner: wref<GameObject>, suffixRecord: ref<ItemsFactoryAppearanceSuffixBase_Record>) -> String {
        let handler: ref<PuppetStateHandler> = PuppetStateHandler.ForOwner(owner);
        if IsDefined(handler) {
            return PuppetStateHandler.ArmsStateName(handler.GetArmsState());
        };
        let puppet: ref<GameObject> = owner;
        if !IsDefined(puppet) {
            return "BaseArms";
        };
        let ts: ref<TransactionSystem> = GameInstance.GetTransactionSystem(puppet.GetGame());
        return PuppetStateHandler.ArmsStateName(PuppetStateHandler.ResolveArmsInHands(ts, puppet));
    }

    public func GetFeetStateSuffix(itemID: ItemID, owner: wref<GameObject>, suffixRecord: ref<ItemsFactoryAppearanceSuffixBase_Record>) -> String {
        let handler: ref<PuppetStateHandler> = PuppetStateHandler.ForOwner(owner);
        if !IsDefined(handler) {
            return "";
        };
        return PuppetStateHandler.FeetStateName(handler.GetFeetState());
    }

    public static func GetInstance(game: GameInstance) -> ref<PuppetStateSystem> {
        return GameInstance.GetScriptableSystemsContainer(game).Get(n"PuppetStateSystem") as PuppetStateSystem;
    }
}
