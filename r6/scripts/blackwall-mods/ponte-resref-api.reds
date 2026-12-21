native func BwmsResRefToHash(value: ResRef) -> Uint64;
native func BwmsResRefIsEmpty(hash: Uint64) -> Bool;
native func BwmsResRefIsLoaded(hash: Uint64) -> Bool;
native func BwmsResRefResourceClass(hash: Uint64) -> String;
native func BwmsResRefFromPath(path: String) -> Uint64;

public func ResRefGetPathHash(self: ResRef) -> Uint64 {
    return BwmsResRefToHash(self);
}

public func ResRefIsEmpty(self: ResRef) -> Bool {
    let h: Uint64 = BwmsResRefToHash(self);
    return BwmsResRefIsEmpty(h);
}

public func ResRefIsLoaded(self: ResRef) -> Bool {
    let h: Uint64 = BwmsResRefToHash(self);
    return BwmsResRefIsLoaded(h);
}

public func ResRefResourceClass(self: ResRef) -> String {
    let h: Uint64 = BwmsResRefToHash(self);
    return BwmsResRefResourceClass(h);
}

public func ResRefHashFromPath(path: String) -> Uint64 {
    return BwmsResRefFromPath(path);
}
