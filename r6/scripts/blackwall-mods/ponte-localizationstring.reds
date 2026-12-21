native func BwmsCreateLocalizationString(value: String) -> LocalizationString
native func BwmsExtractLocalizationString(value: LocalizationString) -> String

public func ToLocalizationString(value: String) -> LocalizationString = BwmsCreateLocalizationString(value)
