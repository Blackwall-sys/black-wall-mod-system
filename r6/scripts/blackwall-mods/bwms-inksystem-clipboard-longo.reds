native func BwmsClipboardTextPart(part: Int32) -> String

public func BwmsInkSystemGetClipboardTextFull() -> String {
    let texto: String = "";
    let parte: Int32 = 0;
    while parte < 4096 {
        let pedaco: String = BwmsClipboardTextPart(parte);
        if StrLen(pedaco) == 0 {
            return texto;
        };
        texto = texto + pedaco;
        parte += 1;
    };
    return texto;
}
