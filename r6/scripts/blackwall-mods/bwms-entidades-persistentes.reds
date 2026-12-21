native func BwmsSaveCarregado(nome: String) -> Bool;

@addMethod(LoadListItem)
public func BwmsNomeInternoDoSave() -> String {
  if IsDefined(this.m_metadata) {
    return this.m_metadata.internalName;
  }
  return "";
}

@wrapMethod(LoadGameMenuGameController)
private final func LoadGame(controller: ref<LoadListItem>) -> Void {
  let nome: String = controller.BwmsNomeInternoDoSave();
  BwmsSaveCarregado(nome);
  wrappedMethod(controller);
}

native func BwmsEntidadesPersistentes() -> Int32;
native func BwmsGravarEntidadesDoSave(save: String) -> Bool;
native func BwmsRecriarEntidades() -> Int32;
