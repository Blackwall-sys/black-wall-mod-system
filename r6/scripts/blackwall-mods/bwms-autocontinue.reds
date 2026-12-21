native func BwmsAutoContinue() -> Bool;
native func BwmsAutoContinueDoBoot() -> Bool;
native func BwmsAcFired() -> Bool;
native func BwmsMenuReadySplashOff() -> Bool;

@addField(SingleplayerMenuGameController) let m_bwmsMenuInitialized: Bool;
@addField(SingleplayerMenuGameController) let m_bwmsContinued: Bool;
@addField(SingleplayerMenuGameController) let m_bwmsMetaReady: Bool;
@addField(SingleplayerMenuGameController) let m_bwmsMetaInvalid: Bool;

native func BwmsAutoContinueSaveIndex() -> Int32;

@addField(SingleplayerMenuGameController) let m_bwmsVerificacaoInicial: Bool;

@addMethod(SingleplayerMenuGameController)
private final func BwmsTelaRapida() -> Void {
  let nextLoadingTypeEvt: ref<inkSetNextLoadingScreenEvent> = new inkSetNextLoadingScreenEvent();
  nextLoadingTypeEvt.SetNextLoadingScreenType(inkLoadingScreenType.FastTravel);
  this.QueueBroadcastEvent(nextLoadingTypeEvt);
}

@addMethod(SingleplayerMenuGameController)
private final func BwmsFimDaVerificacao() -> Void {
  if !this.m_bwmsVerificacaoInicial { return; };
  this.m_bwmsVerificacaoInicial = false;
  this.UnregisterFromGlobalInputCallback(n"OnPostOnPress", this, n"OnBwmsPressaoNoAviso");
  this.UnregisterFromGlobalInputCallback(n"OnPreOnRelease", this, n"OnBwmsSolturaNoAviso");
}

@addMethod(SingleplayerMenuGameController)
private final func BwmsAcaoNoAviso(confirmar: Bool, cancelar: Bool, soltou: Bool) -> Void {
  if !this.m_bwmsVerificacaoInicial || (!confirmar && !cancelar) { return; };
  if confirmar && !cancelar {
    this.BwmsTelaRapida();
  }
  if soltou {
    this.BwmsFimDaVerificacao();
  }
}

@addMethod(SingleplayerMenuGameController)
private final func BwmsObservarAviso(e: ref<inkPointerEvent>, soltou: Bool) -> Void {
  if !IsDefined(e) { return; };
  let confirmar = e.IsAction(n"proceed_popup") || e.IsAction(n"proceed") || e.IsAction(n"click");
  let cancelar = e.IsAction(n"cancel_popup") || e.IsAction(n"cancel") || e.IsAction(n"back");
  this.BwmsAcaoNoAviso(confirmar, cancelar, soltou);
}

@addMethod(SingleplayerMenuGameController)
protected cb func OnBwmsPressaoNoAviso(e: ref<inkPointerEvent>) -> Bool {
  this.BwmsObservarAviso(e, false);
  return false;
}

@addMethod(SingleplayerMenuGameController)
protected cb func OnBwmsSolturaNoAviso(e: ref<inkPointerEvent>) -> Bool {
  this.BwmsObservarAviso(e, true);
  return false;
}

@wrapMethod(SingleplayerMenuGameController)
protected cb func OnUninitialize() -> Bool {
  this.BwmsFimDaVerificacao();
  return wrappedMethod();
}

@addMethod(SingleplayerMenuGameController)
public func BwmsDoContinue() -> Void {
  let iniciou: Bool = BwmsAcFired();
  if !iniciou {
    return;
  };
  this.BwmsTelaRapida();
  let idx: Int32 = BwmsAutoContinueSaveIndex();
  if idx < 0 || idx >= this.m_savesCount {
    idx = 0;
  };
  if idx != 0 || this.m_isModded {
    BwmsMenuReadySplashOff();
    Print("[autocontinue] LoadModdedSave(idx=" + ToString(idx) + ") com a verificação nativa visível");
    this.m_bwmsVerificacaoInicial = true;
    this.RegisterToGlobalInputCallback(n"OnPostOnPress", this, n"OnBwmsPressaoNoAviso");
    this.RegisterToGlobalInputCallback(n"OnPreOnRelease", this, n"OnBwmsSolturaNoAviso");
    this.LoadModdedSave(idx);
  } else {
    this.GetSystemRequestsHandler().LoadLastCheckpoint(false);
  };
}

@addMethod(SingleplayerMenuGameController)
public func BwmsTryContinue() -> Void {
  if !this.m_bwmsMenuInitialized || !BwmsFireStartState() || this.m_bwmsContinued || IsDefined(this.m_bwSettingsPendingSave) { return; };
  if this.m_savesReady && (this.m_savesCount == 0 || this.m_bwmsMetaInvalid) {
    BwmsMenuReadySplashOff();
    return;
  };
  if !(this.m_savesReady && this.m_bwmsMetaReady && this.m_savesCount > 0) { return; };
  let auto: Bool = BwmsAutoContinueDoBoot();
  if auto {
    this.m_bwmsContinued = true;
    this.BwmsDoContinue();
  } else {
    BwmsMenuReadySplashOff();
  };
}

@wrapMethod(SingleplayerMenuGameController)
protected cb func OnInitialize() -> Bool {
  this.m_bwmsMenuInitialized = false;
  let result: Bool = wrappedMethod();
  if BwmsFireStartState() {
    let ui: ref<UISystem> = this.m_uiSystem;
    if !IsDefined(ui) || !ui.GetIsEulaAccepted() || !ui.GetHasTelemetryScreenBeenDisplayed() || !BwmsAutoContinueDoBoot() {
      BwmsMenuReadySplashOff();
    } else {
      this.m_bwmsMenuInitialized = true;
      this.BwmsTryContinue();
    };
  };
  return result;
}

@wrapMethod(SingleplayerMenuGameController)
protected cb func OnSaveMetadataReady(info: ref<SaveMetadataInfo>) -> Bool {
  let r: Bool = wrappedMethod(info);
  if info.saveIndex == 0 {
    this.m_bwmsMetaReady = info.isValid;
    this.m_bwmsMetaInvalid = !info.isValid;
  };
  this.BwmsTryContinue();
  return r;
}

@wrapMethod(SingleplayerMenuGameController)
protected cb func OnSavesForLoadReady(saves: [String]) -> Bool {
  let r: Bool = wrappedMethod(saves);
  this.BwmsTryContinue();
  return r;
}
