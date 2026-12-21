native func BwmsTextEditOpen() -> Int32;
native func BwmsTextEditSet(id: Int32, texto: String) -> Int32;
native func BwmsTextEditInsert(id: Int32, texto: String) -> Int32;
native func BwmsTextEditSetLimit(id: Int32, maximo: Int32) -> Int32;
native func BwmsTextEditMove(id: Int32, movimento: Int32, estender: Bool) -> Int32;
native func BwmsTextEditSetCaret(id: Int32, posicao: Int32) -> Int32;
native func BwmsTextEditErase(id: Int32, depois: Bool) -> Int32;
native func BwmsTextEditSelect(id: Int32, tudo: Bool) -> Int32;
native func BwmsTextEditCut(id: Int32) -> String;
native func BwmsTextEditText(id: Int32, selecionado: Bool) -> String;
native func BwmsTextEditNum(id: Int32, qual: Int32) -> Int32;
native func BwmsTextEditDrop(id: Int32) -> Bool;
native func BwmsTextEditScroll(conteudo: Float, janela: Float, caret: Float, largCaret: Float, atual: Float) -> Float;

public class BwmsTextEditMov {
    public static func Esquerda() -> Int32 { return 0; }
    public static func Direita() -> Int32 { return 1; }
    public static func PalavraEsquerda() -> Int32 { return 2; }
    public static func PalavraDireita() -> Int32 { return 3; }
    public static func Inicio() -> Int32 { return 4; }
    public static func Fim() -> Int32 { return 5; }
}

public class BwmsTextEditMudou {
    public static func Texto() -> Int32 { return 1; }
    public static func Caret() -> Int32 { return 2; }
}

public class BwmsTextEdit {
    private let m_id: Int32;

    public static func Abrir() -> ref<BwmsTextEdit> {
        let e: ref<BwmsTextEdit> = new BwmsTextEdit();
        e.m_id = BwmsTextEditOpen();
        return e;
    }

    public func Fechar() -> Bool { return BwmsTextEditDrop(this.m_id); }

    public func DefinirTexto(t: String) -> Int32 { return BwmsTextEditSet(this.m_id, t); }
    public func Inserir(t: String) -> Int32 { return BwmsTextEditInsert(this.m_id, t); }
    public func DefinirLimite(maximo: Int32) -> Int32 { return BwmsTextEditSetLimit(this.m_id, maximo); }
    public func Backspace() -> Int32 { return BwmsTextEditErase(this.m_id, false); }
    public func Delete() -> Int32 { return BwmsTextEditErase(this.m_id, true); }
    public func SelecionarTudo() -> Int32 { return BwmsTextEditSelect(this.m_id, true); }
    public func LimparSelecao() -> Int32 { return BwmsTextEditSelect(this.m_id, false); }
    public func Recortar() -> String { return BwmsTextEditCut(this.m_id); }

    public func Mover(mov: Int32, estender: Bool) -> Int32 {
        return BwmsTextEditMove(this.m_id, mov, estender);
    }

    public func DefinirCursor(posicao: Int32) -> Int32 {
        return BwmsTextEditSetCaret(this.m_id, posicao);
    }

    public func Texto() -> String { return BwmsTextEditText(this.m_id, false); }
    public func TextoSelecionado() -> String { return BwmsTextEditText(this.m_id, true); }

    public func Cursor() -> Int32 { return BwmsTextEditNum(this.m_id, 0); }
    public func Comprimento() -> Int32 { return BwmsTextEditNum(this.m_id, 1); }
    public func SelecaoInicio() -> Int32 { return BwmsTextEditNum(this.m_id, 2); }
    public func SelecaoFim() -> Int32 { return BwmsTextEditNum(this.m_id, 3); }
    public func TemSelecao() -> Bool { return this.SelecaoFim() > this.SelecaoInicio(); }
}
