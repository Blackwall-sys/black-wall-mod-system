module ArchiveXL.DynamicAppearance

public func OverrideDynamicAppearanceCondition(app: String, attr: String, value: String) -> String {
    if StrContains(app, "!") {
        return BwmsAparencia.SetAppearanceCondition(app, attr, value);
    }
    return app;
}

public func ConvertAppearanceNameToFPP(app: String) -> String {
    return BwmsAparencia.SetAppearanceCondition(app, "camera", "fpp");
}

public func ConvertAppearanceNameToTPP(app: String) -> String {
    return BwmsAparencia.SetAppearanceCondition(app, "camera", "tpp");
}

public func ConvertAppearanceNameToFullSleeves(app: String) -> String {
    return BwmsAparencia.SetAppearanceCondition(app, "sleeves", "full");
}

public func ConvertAppearanceNameToPartialSleeves(app: String) -> String {
    return BwmsAparencia.SetAppearanceCondition(app, "sleeves", "part");
}
