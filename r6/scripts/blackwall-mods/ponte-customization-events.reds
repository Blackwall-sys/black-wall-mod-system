public native class CustomizationEvent extends CallbackSystemEvent {}

public static native func BwmsCustomizationEdge(kind: Int32) -> Void

@wrapMethod(characterCreationBodyMorphMenu)
protected cb func OnAppearanceAppliedEvent(evt: ref<gameuiCharacterCustomizationSystem_OnAppearanceAppliedEvent>) -> Bool {
  let result: Bool = wrappedMethod(evt);
  BwmsCustomizationEdge(0);
  return result;
}

@wrapMethod(characterCreationBodyMorphMenu)
protected cb func OnAppearanceSwitched(evt: ref<gameuiCharacterCustomizationSystem_OnAppearanceSwitchedEvent>) -> Bool {
  let result: Bool = wrappedMethod(evt);
  BwmsCustomizationEdge(1);
  return result;
}

@wrapMethod(characterCreationBodyMorphMenu)
protected cb func OnOptionUpdated(evt: ref<gameuiCharacterCustomizationSystem_OnOptionUpdatedEvent>) -> Bool {
  let result: Bool = wrappedMethod(evt);
  BwmsCustomizationEdge(2);
  return result;
}
