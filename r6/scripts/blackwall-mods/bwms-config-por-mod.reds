public static func BwmsModConfigGet(modId: String, key: String) -> String {
  return BwmsConfigGet("mod." + modId + "." + key);
}

public static func BwmsModConfigSet(modId: String, key: String, value: String) -> Bool {
  return BwmsConfigSet("mod." + modId + "." + key, value);
}
