@addField(PauseMenuGameController) let m_bwInModsPage: Bool;
@addField(PauseMenuGameController) let m_bwCheatsRootIndex: Int32;
@addField(gameuiMenuItemListGameController) protected let m_bwSettingsOpen: Bool;
@addField(gameuiMenuItemListGameController) let m_bwSettingsOffset: Int32;
@addField(gameuiMenuItemListGameController) let m_bwSettingsRootIndex: Int32;
@addField(gameuiMenuItemListGameController) let m_bwSettingsEditing: Int32;
@addField(gameuiMenuItemListGameController) let m_bwSettingsChoiceOffset: Int32;
@addField(gameuiMenuItemListGameController) let m_bwSettingsPopup: ref<inkGameNotificationToken>;
@addField(SingleplayerMenuGameController) let m_bwSettingsPendingSave: ref<SaveMetadataInfo>;

public func BwmsGodModeDesligar(sys: ref<GodModeSystem>, id: EntityID) -> Void {
  let fontes: array<CName> = [n"BWMS", n"BlackwallMods", n"Console"];
  for fonte in fontes {
    let voltas: Int32 = 0;
    while voltas < 8 && sys.RemoveGodMode(id, gameGodModeType.Invulnerable, fonte) {
      voltas += 1;
    };
  };
  BwmsConfigSet("godmode", "0");
}

public func BwmsAoEntrarNoJogo(game: GameInstance) -> Void {
  let pp: ref<PlayerPuppet> = GameInstance.GetPlayerSystem(game).GetLocalPlayerControlledGameObject() as PlayerPuppet;
  if !IsDefined(pp) {
    return;
  };
  pp.BwmsAlwaysRun_estado_do_boneco();
  let cfgGod: String = BwmsConfigGet("godmode");
  if Equals(cfgGod, "1") {
    let gms: ref<GodModeSystem> = GameInstance.GetGodModeSystem(game);
    if !gms.HasGodMode(pp.GetEntityID(), gameGodModeType.Invulnerable) {
      gms.AddGodMode(pp.GetEntityID(), gameGodModeType.Invulnerable, n"BWMS");
    };
  };
}

@addMethod(gameuiMenuItemListGameController)
protected final func BWMSLang() -> Int32 {
  let handler = this.GetSystemRequestsHandler();
  if !IsDefined(handler) { return BwmsIdiomaDoMenu(null); };
  return BwmsIdiomaDoMenu(handler.GetUserSettings());
}
@addMethod(gameuiMenuItemListGameController)
protected final func BWMSMenuLabel(en: String, pt: String, zh: String) -> String {
  switch this.BWMSLang() {
    case 1: return pt;
    case 2: return zh;
  };
  return en;
}

@wrapMethod(PauseMenuGameController)
private func PopulateMenuItemList() -> Void {
  wrappedMethod();
  this.m_bwInModsPage = false;
  this.m_bwCheatsRootIndex = this.m_menuListController.Size();
  this.AddMenuItem(BwmsRotuloDosCheats(this.BWMSLang()), n"BWModsRoot");
  this.BWAddSettingsMenuItem();
  this.m_menuListController.Refresh();
}

@addMethod(PauseMenuGameController)
private final func BWHasGodMode() -> Bool {
  let owner: ref<GameObject> = this.GetPlayerControlledObject();
  if !IsDefined(owner) { return false; };
  return GameInstance.GetGodModeSystem(owner.GetGame())
    .HasGodMode(owner.GetEntityID(), gameGodModeType.Invulnerable);
}

@addMethod(PauseMenuGameController)
private final func BWCloseCheatsPage() -> Void {
  this.PlaySound(n"Button", n"OnPress");
  this.m_bwInModsPage = false;
  this.ShowActionsList();
  this.SetCursorOverWidget(inkCompoundRef.GetWidgetByIndex(this.m_menuList, this.m_bwCheatsRootIndex), 0.00, true);
}

@addMethod(PauseMenuGameController)
private final func BWShowModsPage() -> Void {
  this.Clear();
  let g: String = this.BWHasGodMode() ? this.BWMSMenuLabel("God Mode: ON", "Modo Imortal: LIGADO", "上帝模式：开") : this.BWMSMenuLabel("God Mode: OFF", "Modo Imortal: DESLIGADO", "上帝模式：关");
  this.AddMenuItem(g, n"BWModsGod");
  this.AddMenuItem(this.BWMSMenuLabel("Heal", "Curar", "治疗"), n"BWModsHeal");
  this.AddMenuItem(this.BWMSMenuLabel("+10,000 Eddies", "+10.000 Eddies", "+10,000 欧元币"), n"BWModsMoney");
  this.AddMenuItem(this.BWMSMenuLabel("Back", "Voltar", "返回"), n"BWModsBack");
  this.m_menuListController.Refresh();
  this.SetCursorOverWidget(inkCompoundRef.GetWidgetByIndex(this.m_menuList, 0), 0.00, true);
}

@addMethod(gameuiMenuItemListGameController)
private final func BWLocalizeSettingsLabel(label: String) -> String {
  if StrLen(label) == 0 {
    return label;
  };
  let localized: String = GetLocalizedText(label);
  if StrLen(localized) == 0 || Equals(localized, label) {
    localized = GetLocalizedTextByKey(StringToName(label));
  };
  return StrLen(localized) > 0 ? localized : label;
}

@addMethod(gameuiMenuItemListGameController)
private final func BWSettingsValueLabel(value: String) -> String {
  if Equals(value, "true") {
    return this.BWMSMenuLabel("On", "Ligado", "开启");
  };
  if Equals(value, "false") {
    return this.BWMSMenuLabel("Off", "Desligado", "关闭");
  };
  return value;
}

@addMethod(gameuiMenuItemListGameController)
private final func BWSettingsLabel(option: Int32) -> String {
  let label: String = BwmsModSettingText(option, 1);
  let category: String = BwmsModSettingText(option, 6);
  let modName: String = BwmsModSettingText(option, 0);
  label = this.BWLocalizeSettingsLabel(label);
  category = this.BWLocalizeSettingsLabel(category);
  let prefix: String = modName + " · ";
  return StrLen(category) > 0 ? prefix + category + " · " + label : prefix + label;
}

@addMethod(gameuiMenuItemListGameController)
private final func BWSettingsChoiceMember(option: Int32, choice: Int32) -> String {
  let member: String = BwmsModSettingText(option, 11 + choice * 2);
  return member;
}

@addMethod(gameuiMenuItemListGameController)
private final func BWCurrentSettingChoice(option: Int32) -> String {
  let value: String = BwmsModSettingText(option, 2);
  let parts: array<String> = StrSplit(value, ".");
  return ArraySize(parts) > 0 ? parts[ArraySize(parts) - 1] : value;
}

@addMethod(gameuiMenuItemListGameController)
private final func BWShowSettingChoices(offset: Int32) -> Void {
  this.m_bwSettingsChoiceOffset = offset;
  let option: Int32 = this.m_bwSettingsEditing;
  let current: String = this.BWCurrentSettingChoice(option);
  let selected: Int32 = 0;
  let choice: Int32 = offset;
  let member: String = this.BWSettingsChoiceMember(option, choice);
  this.Clear();
  while choice < offset + 6 && StrLen(member) > 0 {
    let label: String = BwmsModSettingText(option, 12 + choice * 2);
    label = this.BWLocalizeSettingsLabel(label);
    if StrLen(label) == 0 { label = member; };
    if Equals(member, current) {
      label = "✓ " + label;
      selected = choice - offset;
    };
    this.AddMenuItem(label, n"BWMSSettingsChoice");
    choice += 1;
    member = this.BWSettingsChoiceMember(option, choice);
  };
  if offset > 0 {
    this.AddMenuItem(this.BWMSMenuLabel("Previous page", "Página anterior", "上一页"), n"BWMSSettingsChoicePrevious");
  };
  if StrLen(member) > 0 {
    this.AddMenuItem(this.BWMSMenuLabel("Next page", "Próxima página", "下一页"), n"BWMSSettingsChoiceNext");
  };
  this.AddMenuItem(this.BWMSMenuLabel("Enter value", "Digitar valor", "输入值"), n"BWMSSettingsChoiceInput");
  this.AddMenuItem(this.BWMSMenuLabel("Back", "Voltar", "返回"), n"BWMSSettingsBack");
  this.m_menuListController.Refresh();
  this.SetCursorOverWidget(inkCompoundRef.GetWidgetByIndex(this.m_menuList, selected), 0.00, true);
}

@addMethod(gameuiMenuItemListGameController)
private final func BWShowSettingsPage(opt selected: Int32) -> Void {
  this.BWMSLang();
  this.m_bwSettingsChoiceOffset = -1;
  this.Clear();
  let count: Int32 = BwmsModSettingCount();
  let option: Int32 = this.m_bwSettingsOffset;
  while option < count && option < this.m_bwSettingsOffset + 6 {
    let value: String = BwmsModSettingText(option, 2);
    let settingType: String = BwmsModSettingText(option, 3);
    if Equals(settingType, "Bool") {
      value = this.BWSettingsValueLabel(value);
    } else {
      let enumLabel: String = BwmsModSettingText(option, 10);
      enumLabel = this.BWLocalizeSettingsLabel(enumLabel);
      if StrLen(enumLabel) > 0 {
        value = enumLabel;
      };
    };
    let label: String = this.BWSettingsLabel(option) + " [" + value + "]";
    let requirement: String = BwmsModSettingText(option, 5);
    if StrLen(requirement) > 0 {
      label += this.BWMSMenuLabel(" · Locked", " · Bloqueado", " · 已锁定");
    };
    this.AddMenuItem(label, n"BWMSSettingsOption");
    option += 1;
  };
  if count < 0 {
    this.AddMenuItem(this.BWMSMenuLabel("Couldn't load mod settings. Retry", "Falha ao ler as opções. Tentar de novo", "无法读取模组设置。重试"), n"BWMSSettingsRetry");
  } else if count == 0 {
    this.AddMenuItem(this.BWMSMenuLabel("No configurable mods", "Nenhum mod com opções", "没有可配置的模组"), n"BWMSSettingsEmpty");
  };
  if this.m_bwSettingsOffset > 0 {
    this.AddMenuItem(this.BWMSMenuLabel("Previous page", "Página anterior", "上一页"), n"BWMSSettingsPrevious");
  };
  if option < count {
    this.AddMenuItem(this.BWMSMenuLabel("Next page", "Próxima página", "下一页"), n"BWMSSettingsNext");
  };
  this.AddMenuItem(this.BWMSMenuLabel("Back", "Voltar", "返回"), n"BWMSSettingsBack");
  this.m_menuListController.Refresh();
  this.SetCursorOverWidget(inkCompoundRef.GetWidgetByIndex(this.m_menuList, selected), 0.00, true);
}

@addMethod(gameuiMenuItemListGameController)
private final func BWSettingsRequirementLabel(requirement: String) -> String {
  let parts: array<String> = StrSplit(requirement, " = ");
  if ArraySize(parts) == 2 {
    return this.BWLocalizeSettingsLabel(parts[0]) + " = " + this.BWSettingsValueLabel(parts[1]);
  };
  return requirement;
}

@addMethod(gameuiMenuItemListGameController)
private final func BWShowSettingRequirement(option: Int32) -> Bool {
  let requirement: String = BwmsModSettingText(option, 5);
  if StrLen(requirement) == 0 {
    return false;
  };
  GenericMessageNotification.Show(this, this.BWSettingsLabel(option),
    this.BWMSMenuLabel("Requires ", "Requer ", "需要 ") + this.BWSettingsRequirementLabel(requirement), GenericMessageNotificationType.OK);
  return true;
}

@addMethod(gameuiMenuItemListGameController)
private final func BWSaveSetting(option: Int32, value: String) -> Bool {
  if BwmsSaveMenuModSetting(option, value) {
    if this.m_bwSettingsOpen {
      this.BWShowSettingsPage(option - this.m_bwSettingsOffset);
    };
    return true;
  };
  if !this.BWShowSettingRequirement(option) {
    GenericMessageNotification.Show(this, this.BWSettingsLabel(option),
      this.BWMSMenuLabel("Invalid value or could not save.", "Valor inválido ou não foi possível salvar.", "值无效或无法保存。"), GenericMessageNotificationType.OK);
  };
  return false;
}

@addMethod(gameuiMenuItemListGameController)
private final func BWKeyRestartMessage() -> String {
  return this.BWMSMenuLabel("XML bindings update after restarting the game.", "Atalhos XML mudam ao reiniciar o jogo.", "重启游戏后更新 XML 按键绑定。");
}

@addMethod(gameuiMenuItemListGameController)
private final func BWOpenSettingInput(option: Int32, settingType: String, value: String) -> Void {
  let description: String = BwmsModSettingText(option, 7);
  description = this.BWLocalizeSettingsLabel(description);
  let range: String = BwmsModSettingText(option, 8);
  let step: String = BwmsModSettingText(option, 9);
  let message: String = this.BWMSMenuLabel("Value", "Valor", "值") + " (" + settingType + ")";
  if StrLen(description) > 0 {
    message += "\n" + description;
  };
  if StrLen(range) > 0 {
    message += "\n" + this.BWMSMenuLabel("Allowed range: ", "Faixa permitida: ", "允许范围：") + range;
  };
  if StrLen(step) > 0 {
    message += "\n" + this.BWMSMenuLabel("Step: ", "Passo: ", "步长：") + step;
  };
  if Equals(settingType, "EInputKey") {
    message += "\n" + this.BWKeyRestartMessage();
  };
  this.m_bwSettingsEditing = option;
  this.m_bwSettingsPopup = GenericMessageNotification.BwmsShowInput(this, this.BWSettingsLabel(option), message, value);
  if IsDefined(this.m_bwSettingsPopup) {
    this.m_bwSettingsPopup.RegisterListener(this, n"BWOnSettingEdited");
  };
}

@addMethod(gameuiMenuItemListGameController)
private final func BWHandleSettingChoices(eventName: CName, index: Int32) -> Void {
  if IsDefined(this.m_bwSettingsPopup) { return; };
  let option: Int32 = this.m_bwSettingsEditing;
  let offset: Int32 = this.m_bwSettingsChoiceOffset;
  switch eventName {
    case n"BWMSSettingsChoice":
      if index < 0 || index >= 6 { return; };
      let member: String = this.BWSettingsChoiceMember(option, offset + index);
      if StrLen(member) == 0 { return; };
      let current: String = this.BWCurrentSettingChoice(option);
      let settingType: String = BwmsModSettingText(option, 3);
      if this.BWSaveSetting(option, member) && Equals(settingType, "EInputKey") && NotEquals(member, current) {
        GenericMessageNotification.Show(this, this.BWSettingsLabel(option), this.BWKeyRestartMessage(), GenericMessageNotificationType.OK);
      };
      break;
    case n"BWMSSettingsChoicePrevious":
      if offset > 0 { this.BWShowSettingChoices(offset - 6); };
      break;
    case n"BWMSSettingsChoiceNext":
      let next: String = this.BWSettingsChoiceMember(option, offset + 6);
      if StrLen(next) > 0 { this.BWShowSettingChoices(offset + 6); };
      break;
    case n"BWMSSettingsChoiceInput":
      let value: String = BwmsModSettingText(option, 2);
      let inputType: String = BwmsModSettingText(option, 3);
      this.BWOpenSettingInput(option, inputType, value);
      break;
    case n"BWMSSettingsBack":
      this.BWBackFromSettings();
      break;
  };
}

@addMethod(gameuiMenuItemListGameController)
protected cb func BWOnSettingEdited(data: ref<inkGameNotificationData>) -> Bool {
  let result: ref<GenericMessageNotificationCloseData> = data as GenericMessageNotificationCloseData;
  this.m_bwSettingsPopup = null;
  if this.m_bwSettingsOpen && IsDefined(result) && Equals(result.result, GenericMessageNotificationResult.Confirm) {
    this.BWSaveSetting(this.m_bwSettingsEditing, result.input);
  };
  return true;
}

@addMethod(gameuiMenuItemListGameController)
protected final func BWHandleSettingsItem(eventName: CName, index: Int32) -> Bool {
  if !this.m_bwSettingsOpen && NotEquals(eventName, n"BWMSSettingsRoot") { return false; };
  if this.m_bwSettingsOpen && this.m_bwSettingsChoiceOffset >= 0 {
    this.BWHandleSettingChoices(eventName, index);
    return true;
  };
  switch eventName {
    case n"BWMSSettingsRoot":
      this.m_bwSettingsOpen = true;
      this.m_bwSettingsOffset = 0;
      this.BWShowSettingsPage();
      return true;
    case n"BWMSSettingsBack":
      this.BWBackFromSettings();
      return true;
    case n"BWMSSettingsPrevious":
      this.m_bwSettingsOffset -= 6;
      this.BWShowSettingsPage();
      return true;
    case n"BWMSSettingsNext":
      this.m_bwSettingsOffset += 6;
      this.BWShowSettingsPage();
      return true;
    case n"BWMSSettingsRetry":
      this.m_bwSettingsOffset = 0;
      this.BWShowSettingsPage();
      return true;
    case n"BWMSSettingsEmpty":
      return true;
    case n"BWMSSettingsOption":
      if IsDefined(this.m_bwSettingsPopup) || index < 0 || index >= 6 {
        return true;
      };
      let option: Int32 = this.m_bwSettingsOffset + index;
      if this.BWShowSettingRequirement(option) {
        return true;
      };
      let value: String = BwmsModSettingText(option, 2);
      let settingType: String = BwmsModSettingText(option, 3);
      if Equals(settingType, "Bool") {
        this.BWSaveSetting(option, Equals(value, "true") ? "false" : "true");
      } else {
        let first: String = this.BWSettingsChoiceMember(option, 0);
        if StrLen(first) > 0 {
          this.m_bwSettingsEditing = option;
          this.BWShowSettingChoices(0);
        } else {
          this.BWOpenSettingInput(option, settingType, value);
        };
      };
      return true;
  };
  return false;
}

@addMethod(gameuiMenuItemListGameController)
protected final func BWAddSettingsMenuItem() -> Void {
  this.m_bwSettingsOpen = false;
  this.m_bwSettingsRootIndex = this.m_menuListController.Size();
  this.AddMenuItem(this.BWMSMenuLabel("Mod Settings", "Configurações de mods", "模组设置"), n"BWMSSettingsRoot");
}

@addMethod(gameuiMenuItemListGameController)
private final func BWBackFromSettings() -> Void {
  if this.m_bwSettingsChoiceOffset >= 0 {
    this.BWShowSettingsPage(this.m_bwSettingsEditing - this.m_bwSettingsOffset);
    return;
  };
  this.m_bwSettingsOpen = false;
  this.ShowActionsList();
  this.SetCursorOverWidget(inkCompoundRef.GetWidgetByIndex(this.m_menuList, this.m_bwSettingsRootIndex), 0.00, true);
}

@addMethod(gameuiMenuItemListGameController)
protected final func BWLeaveSettingsOnBack(e: ref<inkPointerEvent>) -> Bool {
  if !this.m_bwSettingsOpen || IsDefined(this.m_bwSettingsPopup) || e.IsHandled() || !e.IsAction(n"back") {
    return false;
  };
  e.Handle();
  this.BWBackFromSettings();
  return true;
}

@wrapMethod(SingleplayerMenuGameController)
private func PopulateMenuItemList() -> Void {
  wrappedMethod();
  this.BWAddSettingsMenuItem();
}

@wrapMethod(gameuiMenuItemListGameController)
protected cb func OnMenuItemActivated(index: Int32, target: ref<ListItemController>) -> Bool {
  let data: ref<PauseMenuListItemData> = target.GetData() as PauseMenuListItemData;
  if IsDefined(data) && this.BWHandleSettingsItem(data.eventName, index) {
    return true;
  };
  return wrappedMethod(index, target);
}

@wrapMethod(SingleplayerMenuGameController)
protected func ShowActionsList() -> Void {
  if this.m_bwSettingsOpen { return; };
  wrappedMethod();
  let pending: ref<SaveMetadataInfo> = this.m_bwSettingsPendingSave;
  if IsDefined(pending) {
    this.m_bwSettingsPendingSave = null;
    this.OnSaveMetadataReady(pending);
  };
}

@wrapMethod(SingleplayerMenuGameController)
protected cb func OnSaveMetadataReady(info: ref<SaveMetadataInfo>) -> Bool {
  if this.m_bwSettingsOpen && IsDefined(info) && info.saveIndex == 0 {
    this.m_bwSettingsPendingSave = info;
    return true;
  };
  return wrappedMethod(info);
}

@wrapMethod(SingleplayerMenuGameController)
protected cb func OnGlobalRelease(e: ref<inkPointerEvent>) -> Bool {
  if this.BWLeaveSettingsOnBack(e) { return true; };
  return wrappedMethod(e);
}

@wrapMethod(PauseMenuGameController)
protected cb func OnRedrawRequested() -> Bool {
  if this.m_bwSettingsOpen || this.m_bwInModsPage { return true; };
  return wrappedMethod();
}

@wrapMethod(PauseMenuGameController)
protected cb func OnGlobalRelease(e: ref<inkPointerEvent>) -> Bool {
  if this.BWLeaveSettingsOnBack(e) { return true; };
  if this.m_bwInModsPage && !e.IsHandled() && e.IsAction(n"back") {
    e.Handle();
    this.BWCloseCheatsPage();
    return true;
  };
  return wrappedMethod(e);
}

@wrapMethod(PauseMenuGameController)
protected cb func OnMenuItemActivated(index: Int32, target: ref<ListItemController>) -> Bool {
  let data: ref<PauseMenuListItemData> = target.GetData() as PauseMenuListItemData;
  if !IsDefined(data) { return wrappedMethod(index, target); };
  if this.BWHandleSettingsItem(data.eventName, index) { return true; };
  let owner: ref<GameObject> = this.GetPlayerControlledObject();

  if Equals(data.eventName, n"BWModsRoot") {
    this.PlaySound(n"Button", n"OnPress");
    this.m_bwInModsPage = true; this.BWShowModsPage(); return true;
  };
  if Equals(data.eventName, n"BWModsBack") {
    this.BWCloseCheatsPage();
    return true;
  };
  if Equals(data.eventName, n"BWModsGod") {
    this.PlaySound(n"Button", n"OnPress");
    if IsDefined(owner) {
      let sys: ref<GodModeSystem> = GameInstance.GetGodModeSystem(owner.GetGame());
      if sys.HasGodMode(owner.GetEntityID(), gameGodModeType.Invulnerable) {
        BwmsGodModeDesligar(sys, owner.GetEntityID());
      } else {
        sys.AddGodMode(owner.GetEntityID(), gameGodModeType.Invulnerable, n"BWMS");
        BwmsConfigSet("godmode", "1");
      };
    };
    this.BWShowModsPage(); return true;
  };
  if Equals(data.eventName, n"BWModsHeal") {
    this.PlaySound(n"Button", n"OnPress");
    if IsDefined(owner) {
      GameInstance.GetStatPoolsSystem(owner.GetGame())
        .RequestSettingStatPoolValue(Cast<StatsObjectID>(owner.GetEntityID()),
                                     gamedataStatPoolType.Health, 100.00, owner, true);
    };
    return true;
  };
  if Equals(data.eventName, n"BWModsMoney") {
    this.PlaySound(n"Button", n"OnPress");
    if IsDefined(owner) {
      GameInstance.GetTransactionSystem(owner.GetGame())
        .GiveItem(owner, ItemID.FromTDBID(t"Items.money"), 10000);
    };
    return true;
  };

  return wrappedMethod(index, target);
}
