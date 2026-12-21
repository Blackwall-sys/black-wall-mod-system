public abstract class BwmsLookAt {

    public static func Object(observer: ref<GameObject>, withLOS: Bool) -> ref<GameObject> {
        if !IsDefined(observer) {
            return null;
        }
        let targeting: ref<TargetingSystem> = GameInstance.GetTargetingSystem(observer.GetGame());
        if !IsDefined(targeting) {
            return null;
        }
        return targeting.GetLookAtObject(observer, withLOS, true);
    }

    public static func Component(observer: ref<GameObject>, withLOS: Bool) -> wref<IComponent> {
        let vazio: wref<IComponent>;
        if !IsDefined(observer) {
            return vazio;
        }
        let targeting: ref<TargetingSystem> = GameInstance.GetTargetingSystem(observer.GetGame());
        if !IsDefined(targeting) {
            return vazio;
        }
        return targeting.GetLookAtComponent(observer, withLOS, true);
    }

    public static func HasTarget(observer: ref<GameObject>) -> Bool {
        return IsDefined(BwmsLookAt.Object(observer, true));
    }

    public static func Distance(observer: ref<GameObject>) -> Float {
        let alvo: ref<GameObject> = BwmsLookAt.Object(observer, true);
        if !IsDefined(observer) || !IsDefined(alvo) {
            return -1.0;
        }
        return Vector4.Distance(observer.GetWorldPosition(), alvo.GetWorldPosition());
    }

    public static func NPC(observer: ref<GameObject>) -> ref<NPCPuppet> {
        return BwmsLookAt.Object(observer, true) as NPCPuppet;
    }

    public static func Gang(observer: ref<GameObject>) -> gamedataAffiliation {
        let npc: ref<NPCPuppet> = BwmsLookAt.NPC(observer);
        if !IsDefined(npc) {
            return gamedataAffiliation.Unaffiliated;
        }
        return BwmsNPC.GangOf(npc);
    }

    public static func GangName(observer: ref<GameObject>) -> String {
        return BwmsNPC.GangName(BwmsLookAt.Gang(observer));
    }

    public static func RayHitPoint(observer: ref<GameObject>, start: Vector4, end: Vector4, out ponto: Vector4) -> Bool {
        if !IsDefined(observer) {
            return false;
        }
        let spatial: ref<SpatialQueriesSystem> = GameInstance.GetSpatialQueriesSystem(observer.GetGame());
        if !IsDefined(spatial) {
            return false;
        }
        let r: TraceResult;
        if !spatial.SyncRaycastByCollisionPreset(start, end, n"World Static", r) {
            return false;
        }
        if !TraceResult.IsValid(r) {
            return false;
        }
        ponto = Vector4(r.position.X, r.position.Y, r.position.Z, 1.0);
        return true;
    }

    public static func RayHitObject(observer: ref<GameObject>, start: Vector4, end: Vector4) -> ref<GameObject> {
        let ponto: Vector4;
        if !BwmsLookAt.RayHitPoint(observer, start, end, ponto) {
            return null;
        }
        let targeting: ref<TargetingSystem> = GameInstance.GetTargetingSystem(observer.GetGame());
        if !IsDefined(targeting) {
            return null;
        }
        let q: TargetSearchQuery;
        q.testedSet = TargetingSet.Complete;
        q.searchFilter = TSF_Any(IntEnum<TSFMV>(31));
        q.ignoreInstigator = true;
        let partes: array<TS_TargetPartInfo>;
        targeting.GetTargetParts(observer, q, partes);

        let melhor: ref<GameObject>;
        let menorDist: Float = 0.0;
        let i: Int32 = 0;
        while i < ArraySize(partes) {
            let comp: wref<TargetingComponent> = TS_TargetPartInfo.GetComponent(partes[i]);
            if IsDefined(comp) {
                let ent: ref<Entity> = comp.GetEntity();
                let alvo: ref<GameObject> = ent as GameObject;
                if IsDefined(alvo) {
                    let d: Float = Vector4.Distance(ponto, alvo.GetWorldPosition());
                    if !IsDefined(melhor) || d < menorDist {
                        melhor = alvo;
                        menorDist = d;
                    };
                };
            };
            i += 1;
        };
        return melhor;
    }

    public static func RayHitNPC(observer: ref<GameObject>, start: Vector4, end: Vector4) -> ref<NPCPuppet> {
        return BwmsLookAt.RayHitObject(observer, start, end) as NPCPuppet;
    }
}
