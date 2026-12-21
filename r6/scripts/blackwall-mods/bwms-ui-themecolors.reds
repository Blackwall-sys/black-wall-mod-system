public abstract class ThemeColors {

    public static func Red()          -> CName = n"MainColors.Red"
    public static func DarkRed()      -> CName = n"MainColors.DarkRed"
    public static func MildRed()      -> CName = n"MainColors.MildRed"
    public static func PanelRed()     -> CName = n"MainColors.PanelRed"
    public static func PanelDarkRed() -> CName = n"MainColors.PanelDarkRed"
    public static func Blue()         -> CName = n"MainColors.Blue"
    public static func SupBlue()      -> CName = n"MainColors.SupBlue"
    public static func ActiveBlue()   -> CName = n"MainColors.ActiveBlue"
    public static func ActiveRed()    -> CName = n"MainColors.ActiveRed"
    public static func ActiveGreen()  -> CName = n"MainColors.ActiveGreen"
    public static func ActiveYellow() -> CName = n"MainColors.ActiveYellow"
    public static func Purple()       -> CName = n"MainColors.Purple"
    public static func Grey()         -> CName = n"MainColors.Grey"

    public static func Apply(widget: ref<inkWidget>, color: CName) -> Bool {
        return ThemeColors.ApplyTo(widget, n"tintColor", color);
    }

    public static func ApplyTo(widget: ref<inkWidget>, property: CName, color: CName) -> Bool {
        if !IsDefined(widget) {
            return false;
        }
        return widget.BindProperty(property, color);
    }

    public static func ResolveFrom(widget: ref<inkWidget>, color: CName) -> HDRColor {
        let fallback: HDRColor;
        fallback.Red = 1.0;
        fallback.Green = 1.0;
        fallback.Blue = 1.0;
        fallback.Alpha = 1.0;
        if !IsDefined(widget) {
            return fallback;
        }
        let original: HDRColor = widget.GetTintColor();
        if !widget.BindProperty(n"tintColor", color) {
            return fallback;
        }
        let resolved: HDRColor = widget.GetTintColor();
        widget.UnbindProperty(n"tintColor");
        widget.SetTintColor(original);
        return resolved;
    }

    public static func Custom(r: Float, g: Float, b: Float, a: Float) -> HDRColor {
        let c: HDRColor;
        c.Red = r;
        c.Green = g;
        c.Blue = b;
        c.Alpha = a;
        return c;
    }
}
