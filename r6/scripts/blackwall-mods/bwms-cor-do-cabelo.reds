public class BwmsCharacterCustomizationHelper {
    public static func GetHairColor(options: array<ref<CharacterCustomizationOption>>) -> Color {
        let empty: Color = new Color(Cast<Uint8>(0), Cast<Uint8>(0), Cast<Uint8>(0), Cast<Uint8>(0));
        let i: Int32 = 0;
        while i < ArraySize(options) {
            let opt: ref<CharacterCustomizationOption> = options[i];
            if IsDefined(opt) && Equals(opt.bodyPart, gameuiCharacterCustomizationPart.Head)
                && Equals(opt.info.uiSlot, n"hair_color") {
                let appearance: ref<gameuiAppearanceInfo> = opt.info as gameuiAppearanceInfo;
                if IsDefined(appearance) && Cast<Int32>(opt.currIndex) < ArraySize(appearance.definitions) {
                    return appearance.definitions[Cast<Int32>(opt.currIndex)].color;
                };
                return empty;
            };
            i += 1;
        };
        return empty;
    }

    public static func GetPlayerHairColor(game: GameInstance) -> Color {
        let sys: ref<gameuiICharacterCustomizationSystem> = GameInstance.GetCharacterCustomizationSystem(game);
        if !IsDefined(sys) {
            return new Color(Cast<Uint8>(0), Cast<Uint8>(0), Cast<Uint8>(0), Cast<Uint8>(0));
        };
        return BwmsCharacterCustomizationHelper.GetHairColor(sys.GetHeadOptions());
    }
}
