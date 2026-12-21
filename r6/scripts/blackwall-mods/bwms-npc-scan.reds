public abstract class BwmsNPC {

    public static func DefaultRange() -> Float = 40.0

    public static func Around(observer: ref<GameObject>, range: Float) -> array<ref<NPCPuppet>> {
        let vazio: array<ref<NPCPuppet>>;
        if !IsDefined(observer) {
            return vazio;
        }
        return observer.GetNPCsAroundObject(range);
    }

    public static func CountAround(observer: ref<GameObject>, range: Float) -> Int32 {
        let npcs: array<ref<NPCPuppet>> = BwmsNPC.Around(observer, range);
        return ArraySize(npcs);
    }

    public static func GangOf(npc: ref<NPCPuppet>) -> gamedataAffiliation {
        if !IsDefined(npc) {
            return gamedataAffiliation.Unaffiliated;
        }
        let record: ref<Character_Record> = npc.GetRecord();
        if !IsDefined(record) {
            return gamedataAffiliation.Unaffiliated;
        }
        let affiliation: wref<Affiliation_Record> = record.Affiliation();
        if !IsDefined(affiliation) {
            return gamedataAffiliation.Unaffiliated;
        }
        return affiliation.Type();
    }

    public static func GangNameOf(npc: ref<NPCPuppet>) -> String {
        return BwmsNPC.GangName(BwmsNPC.GangOf(npc));
    }

    public static func GangName(gang: gamedataAffiliation) -> String {
        if Equals(gang, gamedataAffiliation.Arasaka) { return "Arasaka"; }
        if Equals(gang, gamedataAffiliation.Militech) { return "Militech"; }
        if Equals(gang, gamedataAffiliation.KangTao) { return "Kang Tao"; }
        if Equals(gang, gamedataAffiliation.NetWatch) { return "NetWatch"; }
        if Equals(gang, gamedataAffiliation.Maelstrom) { return "Maelstrom"; }
        if Equals(gang, gamedataAffiliation.MaelstromAndroid) { return "Maelstrom"; }
        if Equals(gang, gamedataAffiliation.TygerClaws) { return "Tyger Claws"; }
        if Equals(gang, gamedataAffiliation.Scavengers) { return "Scavengers"; }
        if Equals(gang, gamedataAffiliation.ScavengersAndroid) { return "Scavengers"; }
        if Equals(gang, gamedataAffiliation.SixthStreet) { return "6th Street"; }
        if Equals(gang, gamedataAffiliation.SixthStreetAndroid) { return "6th Street"; }
        if Equals(gang, gamedataAffiliation.TheMox) { return "The Mox"; }
        if Equals(gang, gamedataAffiliation.Animals) { return "Animals"; }
        if Equals(gang, gamedataAffiliation.Barghest) { return "Barghest"; }
        if Equals(gang, gamedataAffiliation.Aldecaldos) { return "Aldecaldos"; }
        if Equals(gang, gamedataAffiliation.AfterlifeMercs) { return "Afterlife Mercs"; }
        if Equals(gang, gamedataAffiliation.NCPD) { return "NCPD"; }
        if Equals(gang, gamedataAffiliation.TraumaTeam) { return "Trauma Team"; }
        if Equals(gang, gamedataAffiliation.Civilian) { return "Civilian"; }
        if Equals(gang, gamedataAffiliation.Unaffiliated) { return "Unaffiliated"; }
        return "Other";
    }

    public static func CountGang(observer: ref<GameObject>, range: Float,
                                 gang: gamedataAffiliation) -> Int32 {
        let total: Int32 = 0;
        for npc in BwmsNPC.Around(observer, range) {
            if Equals(BwmsNPC.GangOf(npc), gang) {
                total += 1;
            }
        }
        return total;
    }

    public static func DominantGang(observer: ref<GameObject>, range: Float) -> gamedataAffiliation {
        let melhor: gamedataAffiliation = gamedataAffiliation.Unaffiliated;
        let melhorN: Int32 = 0;
        for npc in BwmsNPC.Around(observer, range) {
            let gang: gamedataAffiliation = BwmsNPC.GangOf(npc);
            if !Equals(gang, gamedataAffiliation.Unaffiliated) && !Equals(gang, gamedataAffiliation.Civilian) {
                let n: Int32 = BwmsNPC.CountGang(observer, range, gang);
                if n > melhorN {
                    melhorN = n;
                    melhor = gang;
                }
            }
        }
        return melhor;
    }

    public static func DistanceTo(observer: ref<GameObject>, npc: ref<NPCPuppet>) -> Float {
        if !IsDefined(observer) || !IsDefined(npc) {
            return -1.0;
        }
        return Vector4.Distance(observer.GetWorldPosition(), npc.GetWorldPosition());
    }

    public static func NearestOfGang(observer: ref<GameObject>, range: Float,
                                     gang: gamedataAffiliation) -> ref<NPCPuppet> {
        let melhor: ref<NPCPuppet>;
        let melhorD: Float = -1.0;
        for npc in BwmsNPC.Around(observer, range) {
            if Equals(BwmsNPC.GangOf(npc), gang) {
                let d: Float = BwmsNPC.DistanceTo(observer, npc);
                if d >= 0.0 && (melhorD < 0.0 || d < melhorD) {
                    melhorD = d;
                    melhor = npc;
                }
            }
        }
        return melhor;
    }

    public static func IsAlive(npc: ref<NPCPuppet>) -> Bool {
        if !IsDefined(npc) {
            return false;
        }
        let obj: ref<GameObject> = npc;
        return ScriptedPuppet.IsAlive(obj) && !ScriptedPuppet.IsDefeated(obj);
    }

    public static func CountAliveAround(observer: ref<GameObject>, range: Float) -> Int32 {
        let total: Int32 = 0;
        for npc in BwmsNPC.Around(observer, range) {
            if BwmsNPC.IsAlive(npc) {
                total += 1;
            }
        }
        return total;
    }
}
