@addMethod(IPlacedComponent)
public func BwmsGetWorldTransformMatrix() -> Matrix {
    return this.GetLocalToWorld();
}

@addMethod(IPlacedComponent)
public func BwmsGetWorldPosition() -> Vector4 {
    return Matrix.GetTranslation(this.GetLocalToWorld());
}

@addMethod(IPlacedComponent)
public func BwmsGetWorldOrientation() -> EulerAngles {
    return Matrix.GetRotation(this.GetLocalToWorld());
}
