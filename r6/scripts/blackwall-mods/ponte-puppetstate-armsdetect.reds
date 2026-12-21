public enum PuppetArmsState {
  BaseArms = 0,
  MantisBlades = 1,
  Monowire = 2,
  ProjectileLauncher = 3
}

public enum PuppetFeetState {
  None = 0,
  Flat = 1,
  Lifted = 2,
  HighHeels = 3,
  FlatShoes = 4
}

public class BwmsAplicarMascarasDeRoupa extends DelayCallback {
  public let estado: wref<PuppetStateHandler>;

  public func Call() -> Void {
    let atual: ref<PuppetStateHandler> = this.estado;
    if IsDefined(atual) {
      atual.AplicarMascarasDeRoupa();
    };
  }
}

public class PuppetStateHandler extends AttachmentSlotsScriptCallback {

  private let m_owner: wref<GameObject>;

  private let m_arms: PuppetArmsState;

  private let m_feet: PuppetFeetState;
  private let m_feetSlots: array<TweakDBID>;
  private let m_extraTorsoSlots: array<TweakDBID>;
  private let m_extraSleevesOverride: Bool;
  private let m_feetDependents: array<TweakDBID>;
  private let m_torsoDependents: array<TweakDBID>;
  private let m_headDependents: array<TweakDBID>;
  private let m_handDependents: array<TweakDBID>;

  private let m_gender: CName;

  private let m_pendingSlots: array<TweakDBID>;
  private let m_bwmsSlotsDeRoupa: array<TweakDBID>;
  private let m_bwmsTagsDeRoupa: array<CName>;
  private let m_bwmsMascarasPendentes: wref<BwmsAplicarMascarasDeRoupa>;

  public static func Create(puppet: ref<GameObject>) -> ref<PuppetStateHandler> {
    return PuppetStateHandler.CreateWithGender(puppet, n"");
  }

  public static func CreateWithGender(puppet: ref<GameObject>, gender: CName) -> ref<PuppetStateHandler> {
    let handler: ref<PuppetStateHandler> = new PuppetStateHandler();
    handler.m_owner = puppet;
    handler.m_gender = gender;
    handler.LoadSlotRelationships(puppet as gamePuppetBase);
    let ts: ref<TransactionSystem> = GameInstance.GetTransactionSystem(puppet.GetGame());
    handler.m_arms = PuppetStateHandler.ResolveArmsInHands(ts, puppet);
    if IsDefined(ts) && ArraySize(handler.m_extraTorsoSlots) > 0 {
      handler.m_extraSleevesOverride = handler.ResolveExtraSleevesOverride(ts, puppet);
    };
    handler.m_feet = handler.ResolveFeetState(puppet);
    return handler;
  }

  public static func ForOwner(owner: wref<GameObject>) -> ref<PuppetStateHandler> {
    let obj: ref<GameObject> = owner;
    let player: ref<PlayerPuppet> = obj as PlayerPuppet;
    if IsDefined(player) && IsDefined(player.m_puppetStateHandler) {
      return player.m_puppetStateHandler;
    };
    let puppet: ref<gamePuppet> = obj as gamePuppet;
    if IsDefined(puppet) {
      player = GetPlayer(puppet.GetGame());
      if IsDefined(player) {
        let preview: ref<PuppetStateHandler> = player.m_bwmsEstadoPreviewInventario;
        if IsDefined(preview) && Equals(preview.GetPuppetOwner(), obj) {
          return preview;
        };
      };
    };
    return null;
  }

  public final func GetPuppetOwner() -> ref<GameObject> {
    let owner: ref<GameObject> = this.m_owner;
    return owner;
  }

  public final func GetArmsState() -> PuppetArmsState {
    return this.m_arms;
  }

  public final func GetFeetState() -> PuppetFeetState {
    return this.m_feet;
  }

  public static func ArmsStateName(state: PuppetArmsState) -> String {
    switch state {
      case PuppetArmsState.BaseArms:
        return "BaseArms";
      case PuppetArmsState.MantisBlades:
        return "MantisBlades";
      case PuppetArmsState.Monowire:
        return "Monowire";
      case PuppetArmsState.ProjectileLauncher:
        return "ProjectileLauncher";
    };
    return "";
  }

  public static func FeetStateName(state: PuppetFeetState) -> String {
    switch state {
      case PuppetFeetState.Flat:
        return "Flat";
      case PuppetFeetState.Lifted:
        return "Lifted";
      case PuppetFeetState.HighHeels:
        return "HighHeels";
      case PuppetFeetState.FlatShoes:
        return "FlatShoes";
    };
    return "";
  }

  public func OnItemEquippedComplete(slot: TweakDBID, item: ItemID) -> Void {
    this.ProcessSlotEvent(slot, item, true);
  }

  public func OnItemUnequippedComplete(slot: TweakDBID, item: ItemID) -> Void {
    this.ProcessSlotEvent(slot, item, false);
  }

  public static func ResolveArmsState(item: ItemID, equipped: Bool) -> PuppetArmsState {
    if !equipped {
      return PuppetArmsState.BaseArms;
    };
    let flat: TweakDBID = ItemID.GetTDBID(item);
    TDBID.Append(flat, t".cyberwareType");
    switch TweakDBInterface.GetCName(flat, n"None") {
      case n"MantisBlades":
        return PuppetArmsState.MantisBlades;
      case n"NanoWires":
        return PuppetArmsState.Monowire;
      case n"ProjectileLauncher":
        return PuppetArmsState.ProjectileLauncher;
    };
    return PuppetArmsState.BaseArms;
  }

  private static func ResolveArmsInSlot(ts: ref<TransactionSystem>, owner: ref<GameObject>, slot: TweakDBID) -> PuppetArmsState {
    let item: ref<ItemObject> = ts.GetItemInSlot(owner, slot);
    return IsDefined(item) ? PuppetStateHandler.ResolveArmsState(item.GetItemID(), true) : PuppetArmsState.BaseArms;
  }

  public static func ResolveArmsInHands(
    ts: ref<TransactionSystem>, owner: ref<GameObject>, opt changedSlot: TweakDBID, opt changedState: PuppetArmsState
  ) -> PuppetArmsState {
    if !IsDefined(ts) || !IsDefined(owner) {
      return PuppetArmsState.BaseArms;
    };
    let right: PuppetArmsState = changedSlot == t"AttachmentSlots.WeaponRight"
      ? changedState : PuppetStateHandler.ResolveArmsInSlot(ts, owner, t"AttachmentSlots.WeaponRight");
    if NotEquals(right, PuppetArmsState.BaseArms) {
      return right;
    };
    return changedSlot == t"AttachmentSlots.WeaponLeft"
      ? changedState : PuppetStateHandler.ResolveArmsInSlot(ts, owner, t"AttachmentSlots.WeaponLeft");
  }

  public final func UpdateFeetState(puppet: ref<GameObject>) -> Bool {
    let novo: PuppetFeetState = this.ResolveFeetState(puppet);
    if Equals(novo, this.m_feet) {
      return false;
    };
    this.m_feet = novo;
    return true;
  }

  public static func IsMaleEntity(entity: ref<Entity>) -> Bool {
    if !IsDefined(entity) {
      return false;
    };
    let componentes: array<ref<IComponent>> = BwmsEntityGetComponents(entity);
    let i: Int32 = ArraySize(componentes) - 1;
    while i >= 0 {
      if IsDefined(componentes[i]) {
        let nome: CName = componentes[i].GetName();
        if Equals(nome, n"t0_000_pma_base__full") {
          return true;
        };
        if Equals(nome, n"t0_000_pwa_base__full") || Equals(nome, n"t0_000_pwa_fpp__torso") {
          return false;
        };
      };
      i -= 1;
    };
    return false;
  }

  public static func AppearanceSuffixes(item: ItemID) -> array<TweakDBID> {
    let flat: TweakDBID = ItemID.GetTDBID(item);
    TDBID.Append(flat, t".appearanceSuffixes");
    return TweakDBInterface.GetForeignKeyArray(flat);
  }

  private final func LoadSlotRelationships(puppet: ref<gamePuppetBase>) -> Void {
    let slots: array<TweakDBID>;
    if IsDefined(puppet) {
      let recordID: TweakDBID = puppet.GetRecordID();
      if TDBID.IsValid(recordID) {
        slots = TweakDBInterface.GetForeignKeyArray(recordID + t".attachmentSlots");
      };
    };
    this.RebuildSlotRelationships(slots);
    if BwmsAparencia.HasGarmentOverrides(n"") {
      let base: array<TweakDBID> = [t"AttachmentSlots.Head", t"AttachmentSlots.Face", t"AttachmentSlots.Torso",
        t"AttachmentSlots.Chest", t"AttachmentSlots.Legs", t"AttachmentSlots.Feet", t"AttachmentSlots.Outfit"];
      for fixo in base {
        if !ArrayContains(slots, fixo) {
          ArrayPush(slots, fixo);
        };
      };
      this.m_bwmsSlotsDeRoupa = slots;
      this.AgendarMascarasDeRoupa();
    };
  }

  private final func RebuildSlotRelationships(slots: array<TweakDBID>) -> Void {
    ArrayClear(this.m_extraTorsoSlots);
    ArrayClear(this.m_headDependents);
    this.m_feetSlots = [t"AttachmentSlots.Feet"];
    this.m_feetDependents = [t"AttachmentSlots.Legs"];
    this.m_torsoDependents = [t"AttachmentSlots.Chest"];
    this.m_handDependents = [t"AttachmentSlots.Chest", t"AttachmentSlots.Torso"];

    for slot in slots {
      let parent: TweakDBID = TweakDBInterface.GetForeignKey(slot + t".parentSlot", TDBID.None());
      if parent == t"AttachmentSlots.Feet" && !ArrayContains(this.m_feetSlots, slot) {
        ArrayPush(this.m_feetSlots, slot);
      };
      if parent == t"AttachmentSlots.Torso" && slot != parent && !ArrayContains(this.m_extraTorsoSlots, slot) {
        ArrayPush(this.m_extraTorsoSlots, slot);
      };
      let dependencies: array<TweakDBID> = TweakDBInterface.GetForeignKeyArray(slot + t".dependencySlots");
      if ArrayContains(dependencies, t"AttachmentSlots.Feet") && !ArrayContains(this.m_feetDependents, slot) {
        ArrayPush(this.m_feetDependents, slot);
      };
      if ArrayContains(dependencies, t"AttachmentSlots.Torso") && !ArrayContains(this.m_torsoDependents, slot) {
        ArrayPush(this.m_torsoDependents, slot);
      };
      if ArrayContains(dependencies, t"AttachmentSlots.Head") && !ArrayContains(this.m_headDependents, slot) {
        ArrayPush(this.m_headDependents, slot);
      };
      if ArrayContains(dependencies, t"AttachmentSlots.Hands") && !ArrayContains(this.m_handDependents, slot) {
        ArrayPush(this.m_handDependents, slot);
      };
    };
  }

  private static func SameSlotGroup(antes: array<TweakDBID>, agora: array<TweakDBID>) -> Bool {
    let count: Int32 = ArraySize(antes);
    if count != ArraySize(agora) {
      return false;
    };
    let i: Int32 = 0;
    while i < count {
      if antes[i] != agora[i] {
        return false;
      };
      i += 1;
    };
    return true;
  }

  private final func IsMale() -> Bool {
    if !IsNameValid(this.m_gender) {
      let dono: ref<GameObject> = this.m_owner;
      if !IsDefined(dono) {
        return false;
      };
      this.m_gender = PuppetStateHandler.IsMaleEntity(dono) ? n"Male" : n"Female";
    };
    return Equals(this.m_gender, n"Male");
  }

  private final func ResolveFeetState(puppet: ref<GameObject>) -> PuppetFeetState {
    if this.IsMale() {
      return PuppetFeetState.None;
    };
    if !IsDefined(puppet) {
      return PuppetFeetState.Flat;
    };
    let ts: ref<TransactionSystem> = GameInstance.GetTransactionSystem(puppet.GetGame());
    if !IsDefined(ts) {
      return PuppetFeetState.Flat;
    };
    for slot in this.m_feetSlots {
      let calcado: ref<ItemObject> = ts.GetItemInSlot(puppet, slot);
      if IsDefined(calcado) && PuppetStateHandler.IsVisible(ts, puppet, calcado.GetItemID()) {
        if ts.MatchVisualTag(calcado, n"HighHeels", false) {
          return PuppetFeetState.HighHeels;
        };
        if ts.MatchVisualTag(calcado, n"FlatShoes", false) || ts.MatchVisualTag(calcado, n"force_FlatFeet", false) {
          return PuppetFeetState.FlatShoes;
        };
        return PuppetFeetState.Lifted;
      };
    };
    return PuppetFeetState.Flat;
  }

  private static func IsVisible(ts: ref<TransactionSystem>, owner: ref<GameObject>, item: ItemID) -> Bool {
    let aparencia: CName = ts.GetItemAppearance(owner, item);
    return IsNameValid(aparencia) && !Equals(aparencia, n"empty_appearance_default");
  }

  public final func HasExtraSleevesOverride() -> Bool {
    return this.m_extraSleevesOverride;
  }

  private final func ResolveExtraSleevesOverride(ts: ref<TransactionSystem>, owner: ref<GameObject>) -> Bool {
    for slot in this.m_extraTorsoSlots {
      let coat: ref<ItemObject> = ts.GetItemInSlot(owner, slot);
      if IsDefined(coat) && PuppetStateHandler.IsVisible(ts, owner, coat.GetItemID()) && ts.MatchVisualTag(coat, n"hide_T1part", false) {
        return true;
      };
    };
    return false;
  }

  private static func ReactsToSuffix(ts: ref<TransactionSystem>, owner: ref<GameObject>, item: ItemID, sufixos: array<TweakDBID>) -> Bool {
    let appearance: CName = ts.GetItemAppearance(owner, item);
    if !IsNameValid(appearance) || Equals(appearance, n"empty_appearance_default") {
      return false;
    };
    let name: String = NameToString(appearance);
    if StrContains(name, "!") || StrContains(name, "%") {
      return true;
    };
    let doItem: array<TweakDBID> = PuppetStateHandler.AppearanceSuffixes(item);
    for sufixo in sufixos {
      if ArrayContains(doItem, sufixo) {
        return true;
      };
    };
    return false;
  }

  private final func Refresh(ts: ref<TransactionSystem>, owner: ref<GameObject>, item: ItemID) -> Void {
    ts.ResetItemAppearance(owner, item);
  }

  private final func RefreshDependents(ts: ref<TransactionSystem>, owner: ref<GameObject>, dependentes: array<TweakDBID>, sufixos: array<TweakDBID>) -> Void {
    for slot in dependentes {
      let peca: ref<ItemObject> = ts.GetItemInSlot(owner, slot);
      if IsDefined(peca) {
        if PuppetStateHandler.ReactsToSuffix(ts, owner, peca.GetItemID(), sufixos) {
          this.Refresh(ts, owner, peca.GetItemID());
        };
      } else {
        if ts.IsSlotSpawningAnyItem(owner, slot) && !ArrayContains(this.m_pendingSlots, slot) {
          ArrayPush(this.m_pendingSlots, slot);
        };
      };
    };
  }

  private final func AgendarMascarasDeRoupa() -> Void {
    if ArraySize(this.m_bwmsSlotsDeRoupa) == 0 || IsDefined(this.m_bwmsMascarasPendentes) || !IsDefined(this.m_owner) {
      return;
    };
    let fila = GameInstance.GetDelaySystem(this.m_owner.GetGame());
    if IsDefined(fila) {
      let pedido = new BwmsAplicarMascarasDeRoupa();
      pedido.estado = this;
      this.m_bwmsMascarasPendentes = pedido;
      fila.DelayCallback(pedido, 0.25, false);
    };
  }

  public final func AplicarMascarasDeRoupa() -> Void {
    this.m_bwmsMascarasPendentes = null;
    let dono: ref<GameObject> = this.m_owner;
    if !IsDefined(dono) || NotEquals(PuppetStateHandler.ForOwner(dono), this) {
      return;
    };
    let ts = GameInstance.GetTransactionSystem(dono.GetGame());
    if !IsDefined(ts) {
      return;
    };
    let ativas: array<CName>;
    for slot in this.m_bwmsSlotsDeRoupa {
      let item = ts.GetItemInSlot(dono, slot);
      if IsDefined(item) && PuppetStateHandler.IsVisible(ts, dono, item.GetItemID()) {
        let tags = ts.GetVisualTags(item);
        for tag in tags {
          if IsNameValid(tag) && !ArrayContains(ativas, tag) && BwmsAparencia.HasGarmentOverrides(tag) {
            ArrayPush(ativas, tag);
          };
        };
      };
    };
    let fonte: Uint64 = 72942726895692ul;
    for anterior in this.m_bwmsTagsDeRoupa {
      if !ArrayContains(ativas, anterior) {
        BwmsAparencia.RemoveVisualTagOverrideForModWithRefresh(dono, NameToString(anterior), fonte);
      };
    };
    for presente in ativas {
      BwmsAparencia.ApplyVisualTagOverrideForModWithRefresh(dono, NameToString(presente), fonte);
    };
    this.m_bwmsTagsDeRoupa = ativas;
  }

  private final func ProcessSlotEvent(slot: TweakDBID, item: ItemID, equipado: Bool) -> Void {
    let owner: ref<GameObject> = this.m_owner;
    if !IsDefined(owner) || owner.IsDead() {
      return;
    };
    let ts: ref<TransactionSystem> = GameInstance.GetTransactionSystem(owner.GetGame());
    if !IsDefined(ts) {
      return;
    };
    let feetSlotsBefore: array<TweakDBID> = this.m_feetSlots;
    let torsoSlotsBefore: array<TweakDBID> = this.m_extraTorsoSlots;
    this.LoadSlotRelationships(owner as gamePuppetBase);
    let feetSlotsChanged: Bool = !PuppetStateHandler.SameSlotGroup(feetSlotsBefore, this.m_feetSlots);
    let torsoSlotsChanged: Bool = !PuppetStateHandler.SameSlotGroup(torsoSlotsBefore, this.m_extraTorsoSlots);

    let refreshArms: Bool = false;
    if slot == t"AttachmentSlots.WeaponRight" || slot == t"AttachmentSlots.WeaponLeft" {
      let estadoDoSlot: PuppetArmsState = PuppetStateHandler.ResolveArmsState(item, equipado);
      let bracos: PuppetArmsState = PuppetStateHandler.ResolveArmsInHands(ts, owner, slot, estadoDoSlot);
      refreshArms = !Equals(bracos, this.m_arms);
      this.m_arms = bracos;
    };
    let refreshFeet: Bool = false;
    if feetSlotsChanged || ArrayContains(this.m_feetSlots, slot) || ts.MatchVisualTagByItemID(item, owner, n"hide_S1") {
      refreshFeet = this.UpdateFeetState(owner);
    };
    let extraSleevesChanged: Bool = false;
    if torsoSlotsChanged || ArrayContains(this.m_extraTorsoSlots, slot) {
      let rollUp: Bool = this.ResolveExtraSleevesOverride(ts, owner);
      extraSleevesChanged = !Equals(rollUp, this.m_extraSleevesOverride);
      this.m_extraSleevesOverride = rollUp;
    };
    let refreshTorso: Bool = extraSleevesChanged || (slot == t"AttachmentSlots.Torso" && ts.MatchVisualTagByItemID(item, owner, n"hide_T1part"));

    if ArrayContains(this.m_pendingSlots, slot) {
      ArrayRemove(this.m_pendingSlots, slot);
      let chegou: ref<ItemObject> = ts.GetItemInSlot(owner, slot);
      if IsDefined(chegou) && PuppetStateHandler.IsVisible(ts, owner, chegou.GetItemID()) {
        this.Refresh(ts, owner, chegou.GetItemID());
      };
    };
    if refreshArms {
      this.RefreshDependents(ts, owner, this.m_handDependents, [t"itemsFactoryAppearanceSuffix.ArmsState"]);
    };
    if refreshFeet {
      this.RefreshDependents(ts, owner, this.m_feetDependents, [t"itemsFactoryAppearanceSuffix.FeetState", t"itemsFactoryAppearanceSuffix.LegsState"]);
    };
    if refreshTorso {
      this.RefreshDependents(ts, owner, this.m_torsoDependents, [t"itemsFactoryAppearanceSuffix.Partial"]);
    };
    if slot == t"AttachmentSlots.TppHead" {
      this.RefreshDependents(ts, owner, this.m_headDependents, [t"itemsFactoryAppearanceSuffix.Camera"]);
    };
  }
}

@addField(PlayerPuppet)
public let m_puppetStateHandler: ref<PuppetStateHandler>;

@addField(PlayerPuppet)
public let m_puppetStateListener: ref<AttachmentSlotsScriptListener>;

@addField(PlayerPuppet)
public let m_bwmsEstadoPreviewInventario: wref<PuppetStateHandler>;

@addField(gameuiInGameMenuGameController)
private let m_bwmsEstadoPreviewInventario: ref<PuppetStateHandler>;

@addField(gameuiInGameMenuGameController)
private let m_bwmsListenerPreviewInventario: ref<AttachmentSlotsScriptListener>;

@addField(gameuiInGameMenuGameController)
private let m_bwmsJogadorPreviewInventario: wref<PlayerPuppet>;

@wrapMethod(gameuiInGameMenuGameController)
private final func RegisterInventoryListener() -> Void {
  wrappedMethod();
  let puppet: ref<gamePuppet> = this.GetPuppet(n"inventory");
  if !IsDefined(puppet) {
    return;
  };
  let jogador: ref<PlayerPuppet> = GetPlayer(puppet.GetGame());
  if !IsDefined(jogador) || Equals(puppet, jogador) {
    return;
  };
  let anterior: ref<PuppetStateHandler> = this.m_bwmsEstadoPreviewInventario;
  let jogadorAnterior: ref<PlayerPuppet> = this.m_bwmsJogadorPreviewInventario;
  if IsDefined(anterior) && Equals(anterior.GetPuppetOwner(), puppet) && Equals(jogadorAnterior, jogador) {
    return;
  };
  this.BwmsSoltarEstadoPreviewInventario();
  let ts: ref<TransactionSystem> = GameInstance.GetTransactionSystem(puppet.GetGame());
  if !IsDefined(ts) {
    return;
  };
  let estado: ref<PuppetStateHandler> = PuppetStateHandler.CreateWithGender(puppet, puppet.GetResolvedGenderName());
  let listener: ref<AttachmentSlotsScriptListener> = ts.RegisterAttachmentSlotListener(puppet, estado);
  if IsDefined(listener) {
    this.m_bwmsEstadoPreviewInventario = estado;
    this.m_bwmsListenerPreviewInventario = listener;
    this.m_bwmsJogadorPreviewInventario = jogador;
    jogador.m_bwmsEstadoPreviewInventario = estado;
  };
}

@wrapMethod(gameuiInGameMenuGameController)
private final func UnregisterInventoryListener() -> Void {
  this.BwmsSoltarEstadoPreviewInventario();
  wrappedMethod();
}

@wrapMethod(gameuiInGameMenuGameController)
protected cb func OnUninitialize() -> Bool {
  this.BwmsSoltarEstadoPreviewInventario();
  return wrappedMethod();
}

@addMethod(gameuiInGameMenuGameController)
private func BwmsSoltarEstadoPreviewInventario() -> Void {
  let estado: ref<PuppetStateHandler> = this.m_bwmsEstadoPreviewInventario;
  if !IsDefined(estado) {
    return;
  };
  let jogador: ref<PlayerPuppet> = this.m_bwmsJogadorPreviewInventario;
  if IsDefined(jogador) {
    let doJogador: ref<PuppetStateHandler> = jogador.m_bwmsEstadoPreviewInventario;
    if Equals(doJogador, estado) {
      jogador.m_bwmsEstadoPreviewInventario = null;
    };
  };
  let listener: ref<AttachmentSlotsScriptListener> = this.m_bwmsListenerPreviewInventario;
  this.m_bwmsEstadoPreviewInventario = null;
  this.m_bwmsJogadorPreviewInventario = null;
  this.m_bwmsListenerPreviewInventario = null;
  let puppet: ref<GameObject> = estado.GetPuppetOwner();
  if IsDefined(puppet) && IsDefined(listener) {
    let ts: ref<TransactionSystem> = GameInstance.GetTransactionSystem(puppet.GetGame());
    if IsDefined(ts) {
      ts.UnregisterAttachmentSlotListener(puppet, listener);
    };
  };
}

@addMethod(PlayerPuppet)
public func BwmsHasExtraSleevesOverride() -> Bool {
  return IsDefined(this.m_puppetStateHandler) && this.m_puppetStateHandler.HasExtraSleevesOverride();
}

@addMethod(PlayerPuppet)
public func BwmsAlwaysRun_estado_do_boneco() -> Void {
  if IsDefined(this.m_puppetStateHandler) {
    return;
  };
  let ts: ref<TransactionSystem> = GameInstance.GetTransactionSystem(this.GetGame());
  if !IsDefined(ts) {
    return;
  };
  let handler: ref<PuppetStateHandler> = PuppetStateHandler.Create(this);
  this.m_puppetStateHandler = handler;
  this.m_puppetStateListener = ts.RegisterAttachmentSlotListener(this, handler);
}

@wrapMethod(PlayerPuppet)
protected cb func OnDetach() -> Bool {
  if IsDefined(this.m_puppetStateListener) {
    let ts: ref<TransactionSystem> = GameInstance.GetTransactionSystem(this.GetGame());
    if IsDefined(ts) {
      ts.UnregisterAttachmentSlotListener(this, this.m_puppetStateListener);
    };
  };
  this.m_puppetStateListener = null;
  this.m_puppetStateHandler = null;
  return wrappedMethod();
}
