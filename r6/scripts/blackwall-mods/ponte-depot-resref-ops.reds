public func OperatorEqual(lhs: ResRef, rhs: ResRef) -> Bool {
    return Equals(lhs, rhs);
}

public func OperatorNotEqual(lhs: ResRef, rhs: ResRef) -> Bool {
    return NotEquals(lhs, rhs);
}

public func ResRefGetHash(self: ResRef) -> Uint64 {
    return BwmsResRefToHash(self);
}
