native func BwmsVehicleObjectGetIsOnGround(veh: ref<VehicleObject>) -> Bool
native func BwmsVehicleObjectGetAcceleration(veh: ref<VehicleObject>) -> Float
native func BwmsVehicleObjectGetDeceleration(veh: ref<VehicleObject>) -> Float
native func BwmsVehicleObjectGetIsReversing(veh: ref<VehicleObject>) -> Bool
native func BwmsVehicleObjectGetBurnout(veh: ref<VehicleObject>) -> Float

@addMethod(VehicleObject)
public func GetIsOnGround() -> Bool {
    return BwmsVehicleObjectGetIsOnGround(this);
}

@addMethod(VehicleObject)
public func GetAcceleration() -> Float {
    return BwmsVehicleObjectGetAcceleration(this);
}

@addMethod(VehicleObject)
public func GetDeceleration() -> Float {
    return BwmsVehicleObjectGetDeceleration(this);
}

@addMethod(VehicleObject)
public func GetIsReversing() -> Bool {
    return BwmsVehicleObjectGetIsReversing(this);
}

@addMethod(VehicleObject)
public func GetBurnout() -> Float {
    return BwmsVehicleObjectGetBurnout(this);
}
