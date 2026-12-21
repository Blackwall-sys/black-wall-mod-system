native func BwmsWorldStateIsReady() -> Bool
native func BwmsWorldStateStreamingWorld() -> ref<IScriptable>
native func BwmsWorldStateToggleNode(node: NodeRef, state: Bool) -> Int32
native func BwmsWorldStateToggleVariant(prefab: NodeRef, name: CName, state: Bool) -> Int32
native func BwmsWorldStateCommunity(op: Int32, community: NodeRef, entry: CName, phase: CName) -> Bool
native func BwmsWorldStateSpawner(op: Int32, spawner: NodeRef) -> Bool
native func BwmsWorldStateGetCommunity(community: NodeRef) -> ref<CommunityWrapper>
native func BwmsWorldStateSpawnerId(spawner: NodeRef) -> Uint64
native func BwmsSessionGame() -> GameInstance

public class WorldStateSystem extends IScriptable {
    public func IsReady() -> Bool {
        let pronto: Bool = BwmsWorldStateIsReady();
        return pronto;
    }

    public func GetStreamingWorld() -> ref<IScriptable> {
        let mundo: ref<IScriptable> = BwmsWorldStateStreamingWorld();
        return mundo;
    }

    public func GetCommunity(community: NodeRef) -> ref<CommunityWrapper> {
        let wrapper: ref<CommunityWrapper> = BwmsWorldStateGetCommunity(community);
        return wrapper;
    }

    public func ActivateCommunity(community: NodeRef, opt entry: CName) {
        let ok: Bool = BwmsWorldStateCommunity(0, community, entry, n"None");
    }

    public func DeactivateCommunity(community: NodeRef, opt entry: CName) {
        let ok: Bool = BwmsWorldStateCommunity(1, community, entry, n"None");
    }

    public func ResetCommunity(community: NodeRef) {
        let ok: Bool = BwmsWorldStateCommunity(3, community, n"None", n"None");
    }

    public func SetCommunityPhase(community: NodeRef, entry: CName, phase: CName) {
        let ok: Bool = BwmsWorldStateCommunity(2, community, entry, phase);
    }

    public func GetPopulationSpawner(spawner: NodeRef) -> ref<PopulationSpawnerWrapper> {
        let id: Uint64 = BwmsWorldStateSpawnerId(spawner);
        if id == 0ul {
            return null;
        }
        let game: GameInstance = BwmsSessionGame();
        let wrapper: ref<BwmsPopulationSpawner> = BwmsPopulationSpawner.Get(game, id);
        return wrapper as PopulationSpawnerWrapper;
    }

    public func ActivatePopulationSpawner(spawner: NodeRef) {
        let ok: Bool = BwmsWorldStateSpawner(0, spawner);
    }

    public func DeactivatePopulationSpawner(spawner: NodeRef) {
        let ok: Bool = BwmsWorldStateSpawner(1, spawner);
    }

    public func ResetPopulationSpawner(spawner: NodeRef) {
        let ok: Bool = BwmsWorldStateSpawner(2, spawner);
    }

    public func ToggleNode(node: NodeRef, state: Bool) {
        let r: Int32 = BwmsWorldStateToggleNode(node, state);
    }

    public func ToggleVariant(prefab: NodeRef, name: CName, state: Bool) {
        let r: Int32 = BwmsWorldStateToggleVariant(prefab, name, state);
    }

    public func TogglePrefab(node: NodeRef, state: Bool) {
        this.ToggleNode(node, state);
    }

    public func TogglePrefabVariant(prefab: NodeRef, name: CName, state: Bool) {
        this.ToggleVariant(prefab, name, state);
    }
}

@addMethod(GameInstance)
public static func GetWorldStateSystem() -> ref<WorldStateSystem> {
    return new WorldStateSystem();
}
