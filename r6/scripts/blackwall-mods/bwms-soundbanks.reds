public native func BwmsSoundBankCount() -> Int32;

public native func BwmsSoundBankName(index: Int32) -> CName;

public native func BwmsSoundBankIsResident(index: Int32) -> Bool;

public native func BwmsSoundBankPath(index: Int32) -> Uint64;

public native func BwmsSoundBankSetResident(index: Int32, value: Bool) -> Bool;

public native func BwmsSoundBankSetPath(index: Int32, path: String) -> Bool;

public native func BwmsSoundBankAdd(name: CName, isResident: Bool, path: String) -> Int32;

public class BwmsSoundBanks extends IScriptable {
    public func GetCount() -> Int32 {
        let n: Int32 = BwmsSoundBankCount();
        return n;
    }

    public func GetName(index: Int32) -> CName {
        let nome: CName = BwmsSoundBankName(index);
        return nome;
    }

    public func IsResident(index: Int32) -> Bool {
        let residente: Bool = BwmsSoundBankIsResident(index);
        return residente;
    }

    public func GetPathHash(index: Int32) -> Uint64 {
        let caminho: Uint64 = BwmsSoundBankPath(index);
        return caminho;
    }

    public func SetResident(index: Int32, value: Bool) -> Bool {
        let ok: Bool = BwmsSoundBankSetResident(index, value);
        return ok;
    }

    public func SetPath(index: Int32, path: String) -> Bool {
        let ok: Bool = BwmsSoundBankSetPath(index, path);
        return ok;
    }

    public func Add(name: CName, isResident: Bool, path: String) -> Int32 {
        let indice: Int32 = BwmsSoundBankAdd(name, isResident, path);
        return indice;
    }
}
