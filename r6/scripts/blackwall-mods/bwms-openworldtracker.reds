public func BwmsOpenWorldTrackerAplicar(game: GameInstance, hash: Uint32) -> Int32 {
    let jm: ref<JournalManager> = GameInstance.GetJournalManager(game);
    if !IsDefined(jm) {
        return -1;
    };
    let entrada: wref<JournalEntry> = jm.GetEntry(hash);
    if !IsDefined(entrada) {
        return -2;
    };
    let estadoAntes: gameJournalEntryState = jm.GetEntryState(entrada);
    let antes: Int32 = EnumInt(estadoAntes);
    jm.ChangeEntryStateByHash(hash, gameJournalEntryState.Inactive, JournalNotifyOption.DoNotNotify);
    let estadoMeio: gameJournalEntryState = jm.GetEntryState(entrada);
    let meio: Int32 = EnumInt(estadoMeio);
    jm.ChangeEntryStateByHash(hash, gameJournalEntryState.Active, JournalNotifyOption.DoNotNotify);
    let estadoDepois: gameJournalEntryState = jm.GetEntryState(entrada);
    let depois: Int32 = EnumInt(estadoDepois);
    return antes * 100 + meio * 10 + depois;
}
