public struct BwmsScreenSize {
    public let Width: Int32;
    public let Height: Int32;
    public let IsValid: Bool;
    public let X: Float;
    public let Y: Float;
}

public abstract class ScreenHelper {

    public static func ReferenceWidth() -> Float = 1920.0
    public static func ReferenceHeight() -> Float = 1080.0

    public static func GetResolution(game: GameInstance) -> String {
        let settings: ref<UserSettings> = GameInstance.GetSettingsSystem(game);
        if !IsDefined(settings) {
            return "";
        }
        let raw: ref<ConfigVar> = settings.GetVar(n"/video/display", n"Resolution");
        let asList: ref<ConfigVarListString> = raw as ConfigVarListString;
        if !IsDefined(asList) {
            return "";
        }
        return asList.GetValue();
    }

    public static func ParseResolution(text: String) -> BwmsScreenSize {
        let out: BwmsScreenSize;
        out.Width = 1920;
        out.Height = 1080;
        out.IsValid = false;
        out.X = 1920.0;
        out.Y = 1080.0;

        if StrLen(text) == 0 {
            return out;
        }
        let parts: array<String> = StrSplit(text, "x");
        if ArraySize(parts) != 2 {
            return out;
        }
        let w: Int32 = StringToInt(parts[0], 0);
        let h: Int32 = StringToInt(parts[1], 0);
        if w <= 0 || h <= 0 {
            return out;
        }
        out.Width = w;
        out.Height = h;
        out.X = Cast<Float>(w);
        out.Y = Cast<Float>(h);
        out.IsValid = true;
        return out;
    }

    public static func GetScreenSize(game: GameInstance) -> BwmsScreenSize {
        return ScreenHelper.ParseResolution(ScreenHelper.GetResolution(game));
    }

    public static func GetAvailableResolutions(game: GameInstance) -> array<String> {
        let vazio: array<String>;
        let settings: ref<UserSettings> = GameInstance.GetSettingsSystem(game);
        if !IsDefined(settings) {
            return vazio;
        }
        let asList: ref<ConfigVarListString> = settings.GetVar(n"/video/display", n"Resolution") as ConfigVarListString;
        if !IsDefined(asList) {
            return vazio;
        }
        return asList.GetValues();
    }

    public static func CountParseable(game: GameInstance) -> Int32 {
        let ok: Int32 = 0;
        for entry in ScreenHelper.GetAvailableResolutions(game) {
            if ScreenHelper.ParseResolution(entry).IsValid {
                ok += 1;
            }
        }
        return ok;
    }

    public static func GetScreenWidth(game: GameInstance) -> Int32 {
        return ScreenHelper.GetScreenSize(game).Width;
    }

    public static func GetScreenHeight(game: GameInstance) -> Int32 {
        return ScreenHelper.GetScreenSize(game).Height;
    }

    public static func GetSmartScale(game: GameInstance) -> Float {
        let size: BwmsScreenSize = ScreenHelper.GetScreenSize(game);
        return Cast<Float>(size.Height) / ScreenHelper.ReferenceHeight();
    }

    public static func GetAspectRatio(game: GameInstance) -> Float {
        let size: BwmsScreenSize = ScreenHelper.GetScreenSize(game);
        if size.Height <= 0 {
            return 16.0 / 9.0;
        }
        return Cast<Float>(size.Width) / Cast<Float>(size.Height);
    }
}
