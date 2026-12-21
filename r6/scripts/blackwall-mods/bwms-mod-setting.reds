native func BwmsApplyModSetting(target: ref<IScriptable>, className: String, fieldName: String, value: String) -> Bool;
native func BwmsSaveModSetting(target: ref<IScriptable>, className: String, fieldName: String, value: String) -> Bool;
native func BwmsRestoreModSettings(target: ref<IScriptable>) -> Int32;
native func BwmsListenModSettings(target: ref<IScriptable>, modifications: Bool, register: Bool) -> Void;
native func BwmsModSettingCount() -> Int32;
native func BwmsModSettingCatalogName(modName: String, index: Int32, listMods: Bool) -> String;
native func BwmsModSettingText(index: Int32, column: Int32) -> String;
native func BwmsSaveMenuModSetting(index: Int32, value: String) -> Bool;

public class ModSettings extends IScriptable {
    public static func GetMods() -> array<CName> {
        return ModSettings.BwmsCatalog("", true);
    }

    public static func GetCategories(modName: CName) -> array<CName> {
        return ModSettings.BwmsCatalog(NameToString(modName), false);
    }

    private static func BwmsCatalog(modName: String, listMods: Bool) -> array<CName> {
        let names: array<CName>;
        let index: Int32 = 0;
        let name: String = BwmsModSettingCatalogName(modName, index, listMods);
        while NotEquals(name, "") {
            ArrayPush(names, StringToName(name));
            index += 1;
            name = BwmsModSettingCatalogName(modName, index, listMods);
        };
        return names;
    }

    public static func RegisterListenerToClass(listener: ref<IScriptable>) -> Void {
        BwmsListenModSettings(listener, false, true);
    }

    public static func UnregisterListenerToClass(listener: ref<IScriptable>) -> Void {
        BwmsListenModSettings(listener, false, false);
    }

    public static func RegisterListenerToModifications(listener: ref<IScriptable>) -> Void {
        BwmsListenModSettings(listener, true, true);
    }

    public static func UnregisterListenerToModifications(listener: ref<IScriptable>) -> Void {
        BwmsListenModSettings(listener, true, false);
    }
}
