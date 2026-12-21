native func BwmsEngagementOn() -> Bool;
native func BwmsEngagementOff() -> Bool;
native func BwmsSkipIntroOn() -> Bool;
native func BwmsSkipIntroOff() -> Bool;
native func BwmsSkipIntroState() -> Bool;
native func BwmsFireStart() -> Bool;
native func BwmsFireStartState() -> Bool;

@addField(EngagementScreenGameController) let m_bwmsTimerProxy: ref<inkAnimProxy>;

@addMethod(EngagementScreenGameController)
private final func BwmsStartTimer(seconds: Float, callback: CName) -> Void {
  let def: ref<inkAnimDef> = new inkAnimDef();
  let interp: ref<inkAnimTranslation> = new inkAnimTranslation();
  interp.SetDuration(seconds);
  def.AddInterpolator(interp);
  if IsDefined(this.m_bwmsTimerProxy) {
    this.m_bwmsTimerProxy.UnregisterFromAllCallbacks(inkanimEventType.OnFinish);
  };
  this.m_bwmsTimerProxy = this.GetRootWidget().PlayAnimation(def);
  this.m_bwmsTimerProxy.RegisterToCallback(inkanimEventType.OnFinish, this, callback);
}

@addMethod(EngagementScreenGameController)
protected cb func OnBwmsFireStart(e: ref<inkAnimProxy>) -> Bool {
  BwmsFireStart();
  return true;
}

@wrapMethod(EngagementScreenGameController)
protected cb func OnInitialize() -> Bool {
  let r: Bool = wrappedMethod();
  BwmsEngagementOn();
  let lever: Bool = BwmsFireStartState();
  if lever {
    this.BwmsStartTimer(8.0, n"OnBwmsFireStart");
  };
  return r;
}
@wrapMethod(EngagementScreenGameController)
protected cb func OnUninitialize() -> Bool {
  BwmsEngagementOff();
  return wrappedMethod();
}

@wrapMethod(InitializeUserScreenGameController)
protected cb func OnInitialize() -> Bool {
  let r: Bool = wrappedMethod();
  BwmsEngagementOn();
  return r;
}
@wrapMethod(InitializeUserScreenGameController)
protected cb func OnUninitialize() -> Bool {
  BwmsEngagementOff();
  return wrappedMethod();
}
