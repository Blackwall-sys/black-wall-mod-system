@addField(inkWidget)
public native let parentWidget: wref<inkWidget>;

public importonly abstract class resStreamedResource extends CResource {}

public importonly class CMesh extends resStreamedResource {}

public importonly abstract class entISkinTargetComponent extends IVisualComponent {}

public importonly class entSkinnedMeshComponent extends entISkinTargetComponent {}

@addField(entSkinnedMeshComponent)
public native let meshResource: ref<CMesh>;

public importonly struct audioDialogLineEventData {
  public native let gender: Int32;
}
