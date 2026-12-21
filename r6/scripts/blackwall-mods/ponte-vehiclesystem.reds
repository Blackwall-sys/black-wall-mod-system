native func BwmsVehicleSystemToggleGarageVehicle(sys: ref<VehicleSystem>, recordID: TweakDBID, enable: Bool) -> Bool

@addMethod(VehicleSystem)
public func BwmsToggleGarageVehicle(recordID: TweakDBID, enable: Bool) -> Bool {
    return BwmsVehicleSystemToggleGarageVehicle(this, recordID, enable);
}

public importonly class GarageComponent extends GameComponent {
    public native func LoadSummonSetup()
}
