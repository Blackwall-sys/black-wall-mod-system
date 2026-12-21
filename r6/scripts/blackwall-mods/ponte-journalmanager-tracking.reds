@addMethod(JournalManager)
public func GetEntryByHash(hash: Uint32) -> wref<JournalEntry> {
    return this.GetEntry(hash);
}

@addMethod(JournalManager)
public func GetTrackedQuest() -> wref<JournalQuest> {
    let atual: wref<JournalEntry> = this.GetTrackedEntry();
    let passos: Int32 = 0;
    while IsDefined(atual) && passos < 8 {
        let quest: wref<JournalQuest> = atual as JournalQuest;
        if IsDefined(quest) {
            return quest;
        };
        atual = this.GetParentEntry(atual);
        passos += 1;
    };
    return null;
}

@addMethod(JournalManager)
public func GetTrackedPointOfInterest() -> wref<JournalQuestMapPinBase> {
    return this.GetTrackedEntry() as JournalQuestMapPinBase;
}

@addMethod(JournalManager)
public func TrackQuestByPath(uniquePath: String) -> Bool {
    let entry: wref<JournalEntry> = this.GetEntryByString(uniquePath, "gameJournalQuest");
    if !IsDefined(entry) {
        return false;
    };
    this.TrackEntry(entry);
    return true;
}

@addMethod(JournalManager)
public func TrackPointOfInterest(uniquePath: String) -> Bool {
    let entry: wref<JournalEntry> = this.GetEntryByString(uniquePath, "gameJournalQuestMapPin");
    if !IsDefined(entry) {
        return false;
    };
    this.TrackEntry(entry);
    return true;
}
