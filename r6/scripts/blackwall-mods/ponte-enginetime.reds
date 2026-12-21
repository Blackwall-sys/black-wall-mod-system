native func BwmsTicksToEngineTime(ticks: Uint64) -> EngineTime
native func BwmsEngineTimeToTicks(value: EngineTime) -> Uint64

@addMethod(EngineTime)
public static func FromTicks(value: Uint64) -> EngineTime = BwmsTicksToEngineTime(value)

@addMethod(EngineTime)
public static func ToTicks(self: EngineTime) -> Uint64 = BwmsEngineTimeToTicks(self)

@addMethod(EngineTime)
public static func GetFrequency() -> Uint64 = 1000000000ul
