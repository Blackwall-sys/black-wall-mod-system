native func BwmsWidgetParent(widget: ref<IScriptable>) -> ref<IScriptable>;
native func BwmsReflGetClass(name: CName) -> Uint64;
native func BwmsReflClassGetProperty(cls: Uint64, name: CName) -> Uint64;
native func BwmsReflPropIsSet(obj: ref<IScriptable>, prop: Uint64) -> Bool;

public func BwmsWidgetIsAttached(w: ref<IScriptable>) -> Bool {
  if !IsDefined(w) { return false; };
  let pai: ref<IScriptable> = BwmsWidgetParent(w);
  return IsDefined(pai);
}

public func BwmsWidgetReparent(w: ref<IScriptable>, novoPai: wref<inkCompoundWidget>) -> Bool {
  let alvo: ref<inkWidget> = w as inkWidget;
  if !IsDefined(alvo) || !IsDefined(novoPai) { return false; };
  alvo.Reparent(novoPai);
  return true;
}

public func BwmsWidgetReparentAt(w: ref<IScriptable>, novoPai: wref<inkCompoundWidget>, indice: Int32) -> Bool {
  let alvo: ref<inkWidget> = w as inkWidget;
  if !IsDefined(alvo) || !IsDefined(novoPai) { return false; };
  alvo.Reparent(novoPai, indice);
  return true;
}
