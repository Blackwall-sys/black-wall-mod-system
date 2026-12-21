native func BwmsResourcePathPart(hash: Uint64, part: Int32) -> String

public func ResRefFromHash(hash: Uint64) -> ResRef {
    let r: ResRef = BwmsHashToResRef(hash);
    return r;
}

public func ResRefToString(self: ResRef) -> String {
    let h: Uint64 = BwmsResRefToHash(self);
    let texto: String = "";
    let parte: Int32 = 0;
    while parte < 16 {
        let pedaco: String = BwmsResourcePathPart(h, parte);
        if StrLen(pedaco) == 0 {
            return texto;
        };
        texto = texto + pedaco;
        parte += 1;
    };
    return texto;
}

public class BwmsResourceRef {
    private let m_hash: Uint64;
    private let m_token: Uint64;

    public static func FromPath(path: ResRef) -> ref<BwmsResourceRef> {
        let r: ref<BwmsResourceRef> = new BwmsResourceRef();
        r.LoadPath(path);
        return r;
    }

    public static func FromVariant(value: Variant) -> ref<BwmsResourceRef> {
        let path: ResRef = FromVariant<ResRef>(value);
        return BwmsResourceRef.FromPath(path);
    }

    public static func FromTypedVariant(value: Variant) -> ref<BwmsResourceRef> {
        let carga = new BwmsResourceRef();
        carga.m_hash = BwmsResourceFromVariant(false, value);
        carga.m_token = BwmsResourceFromVariant(true, value);
        return carga;
    }

    public func LoadPath(path: ResRef) -> Void {
        this.m_hash = BwmsResRefToHash(path);
        this.m_token = 0ul;
        if this.m_hash != 0ul {
            this.m_token = BwmsDepotLoadResourceToken(this.m_hash);
        };
    }

    public func GetPath() -> ResRef {
        let r: ResRef = BwmsHashToResRef(this.m_hash);
        return r;
    }

    public func GetHash() -> Uint64 {
        return this.m_hash;
    }

    public func GetToken() -> Uint64 {
        return this.m_token;
    }

    public func Wait() -> Bool {
        if this.m_token == 0ul {
            return false;
        };
        let terminou: Bool = BwmsResourceTokenIdWait(this.m_token);
        return terminou;
    }

    private func Status() -> Int32 {
        if this.m_token == 0ul {
            return -1;
        };
        let st: Int32 = BwmsResourceTokenIdStatus(this.m_token);
        return st;
    }

    public func GetResource() -> ref<IScriptable> {
        if this.Status() != 1 {
            return null;
        };
        let r: ref<IScriptable> = BwmsResourceTokenIdResource(this.m_token);
        return r;
    }

    public func IsEmpty() -> Bool {
        return this.m_hash == 0ul;
    }

    public func IsLoaded() -> Bool {
        return this.Status() == 1;
    }

    public func IsFailed() -> Bool {
        return this.Status() == 2;
    }

    public func ToVariant() -> Variant {
        let path: ResRef = this.GetPath();
        return ToVariant(path);
    }
}

public class BwmsResourceAsyncRef {
    private let valor: ResourceAsyncRef;

    public func SetPath(path: ResRef) -> Void {
        this.valor = ResourceAsyncRef.FromPath(path);
    }

    public func GetPath() -> ResRef = ResourceAsyncRef.GetPath(this.valor)
    public func GetHash() -> Uint64 = ResourceAsyncRef.GetHash(this.valor)
    public func IsEmpty() -> Bool = ResourceAsyncRef.IsEmpty(this.valor)
}

public func OperatorAssignMultiply(out res: ref<BwmsResourceRef>, path: ResRef) -> Void {
    if !IsDefined(res) {
        res = new BwmsResourceRef();
    };
    res.LoadPath(path);
}

public func OperatorAssignMultiply(out res: ref<BwmsResourceAsyncRef>, path: ResRef) -> Void {
    if !IsDefined(res) {
        res = new BwmsResourceAsyncRef();
    };
    res.SetPath(path);
}

public struct ResourceAsyncRef {
    private let caminho: ResRef;

    public static func FromPath(path: ResRef) -> ResourceAsyncRef {
        let resultado: ResourceAsyncRef;
        resultado.caminho = path;
        return resultado;
    }

    public static func SetPath(out self: ResourceAsyncRef, path: ResRef) -> Void {
        self.caminho = path;
    }

    public static func GetPath(self: ResourceAsyncRef) -> ResRef {
        return self.caminho;
    }

    public static func GetHash(self: ResourceAsyncRef) -> Uint64 {
        return ResRefGetHash(self.caminho);
    }

    public static func IsEmpty(self: ResourceAsyncRef) -> Bool {
        let id = ResRefGetHash(self.caminho);
        return id == 0ul;
    }
}

public func OperatorAssignMultiply(out destino: ResourceAsyncRef, caminho: ResRef) -> Void {
    destino = ResourceAsyncRef.FromPath(caminho);
}

public func OperatorEqual(refA: ResourceAsyncRef, refB: ResRef) -> Bool {
    return ResourceAsyncRef.GetPath(refA) == refB;
}

public func OperatorNotEqual(refA: ResourceAsyncRef, refB: ResRef) -> Bool {
    return !(refA == refB);
}

public func Cast(value: ResourceAsyncRef) -> ResRef {
    return ResourceAsyncRef.GetPath(value);
}

public func Cast(value: ResRef) -> ResourceAsyncRef {
    return ResourceAsyncRef.FromPath(value);
}

public struct ResourceRef {
    private let carga: ref<BwmsResourceRef>;

    public static func FromPath(path: ResRef) -> ResourceRef {
        let resultado: ResourceRef;
        ResourceRef.LoadPath(resultado, path);
        return resultado;
    }

    public static func LoadPath(out self: ResourceRef, path: ResRef) -> Void {
        self.carga = BwmsResourceRef.FromPath(path);
    }

    public static func GetHash(self: ResourceRef) -> Uint64 {
        return IsDefined(self.carga) ? self.carga.GetHash() : 0ul;
    }

    public static func GetPath(self: ResourceRef) -> ResRef {
        return BwmsHashToResRef(ResourceRef.GetHash(self));
    }

    public static func GetToken(self: ResourceRef) -> ref<ResourceToken> {
        if IsDefined(self.carga) {
            let id = self.carga.GetToken();
            if id != 0ul { return ResourceToken.FromId(id); };
        };
        return null;
    }

    public static func GetResource(self: ResourceRef) -> ref<IScriptable> {
        if IsDefined(self.carga) { return self.carga.GetResource(); };
        return null;
    }

    public static func IsEmpty(self: ResourceRef) -> Bool {
        return !IsDefined(self.carga) || self.carga.IsEmpty();
    }

    public static func IsLoaded(self: ResourceRef) -> Bool {
        return IsDefined(self.carga) && self.carga.IsLoaded();
    }

    public static func IsFailed(self: ResourceRef) -> Bool {
        return IsDefined(self.carga) && self.carga.IsFailed();
    }

    public static func ToVariant(self: ResourceRef, type: CName) -> Variant {
        let id = IsDefined(self.carga) ? self.carga.GetToken() : 0ul;
        return BwmsResourceToVariant(ResourceRef.GetHash(self), id, NameToString(type));
    }

    public static func FromVariant(variant: Variant) -> ResourceRef {
        let resultado: ResourceRef;
        resultado.carga = BwmsResourceRef.FromTypedVariant(variant);
        return resultado;
    }
}

public func OperatorAssignMultiply(out destino: ResourceRef, caminho: ResRef) -> Void {
    ResourceRef.LoadPath(destino, caminho);
}

native func BwmsResourceToVariant(path: Uint64, id: Uint64, type: String) -> Variant
native func BwmsResourceFromVariant(token: Bool, value: Variant) -> Uint64
