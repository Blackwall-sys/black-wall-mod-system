native func BwmsReflGetClass(name: CName) -> Uint64;
native func BwmsReflGetEnum(name: CName) -> Uint64;
native func BwmsReflGetGlobalFunction(name: CName) -> Uint64;
native func BwmsReflClassGetName(cls: Uint64) -> CName;
native func BwmsReflClassGetParent(cls: Uint64) -> Uint64;
native func BwmsReflClassGetProperty(cls: Uint64, name: CName) -> Uint64;
native func BwmsReflClassGetPropertyCount(cls: Uint64) -> Int32;
native func BwmsReflClassGetPropertyByIndex(cls: Uint64, idx: Int32) -> Uint64;
native func BwmsReflClassGetFunction(cls: Uint64, name: CName) -> Uint64;
native func BwmsReflPropGetName(prop: Uint64) -> CName;
native func BwmsReflPropGetValueFloat(obj: ref<IScriptable>, prop: Uint64) -> Float;
native func BwmsReflPropSetValueFloat(obj: ref<IScriptable>, prop: Uint64, value: Float) -> Bool;
native func BwmsReflPropGetValueInt32(obj: ref<IScriptable>, prop: Uint64) -> Int32;
native func BwmsReflPropSetValueInt32(obj: ref<IScriptable>, prop: Uint64, value: Int32) -> Bool;
native func BwmsReflPropGetValueCName(obj: ref<IScriptable>, prop: Uint64) -> Uint64;
native func BwmsReflPropSetValueCName(obj: ref<IScriptable>, prop: Uint64, value: CName) -> Bool;
native func BwmsReflPropIsSet(obj: ref<IScriptable>, prop: Uint64) -> Bool;
native func BwmsReflPropGetValueBool(obj: ref<IScriptable>, prop: Uint64) -> Bool;
native func BwmsReflPropSetValueBool(obj: ref<IScriptable>, prop: Uint64, value: Bool) -> Bool;
native func BwmsReflFuncGetName(func: Uint64) -> CName;
native func BwmsReflFuncCall(func: Uint64, obj: ref<IScriptable>) -> Bool;
native func BwmsReflEnumGetValue(en: Uint64, name: CName) -> Uint64;
native func BwmsReflMakeHandle(cls: Uint64) -> Uint64;
native func BwmsGetInnerTypeName(typeName: CName) -> CName;

public class ReflectionProp {
    private let m_ptr: Uint64;

    public func SetPtr(ptr: Uint64) -> Void {
        this.m_ptr = ptr;
    }
    public func GetPtr() -> Uint64 {
        return this.m_ptr;
    }
    public func IsValid() -> Bool {
        return this.m_ptr != 0ul;
    }

    public func GetName() -> CName {
        return BwmsReflPropGetName(this.m_ptr);
    }

    public func GetValueFloat(obj: ref<IScriptable>) -> Float {
        return BwmsReflPropGetValueFloat(obj, this.m_ptr);
    }
    public func SetValueFloat(obj: ref<IScriptable>, value: Float) -> Bool {
        return BwmsReflPropSetValueFloat(obj, this.m_ptr, value);
    }
    public func GetValueBool(obj: ref<IScriptable>) -> Bool {
        return BwmsReflPropGetValueBool(obj, this.m_ptr);
    }
    public func SetValueBool(obj: ref<IScriptable>, value: Bool) -> Bool {
        return BwmsReflPropSetValueBool(obj, this.m_ptr, value);
    }
}

public class ReflectionFunc {
    private let m_ptr: Uint64;

    public func SetPtr(ptr: Uint64) -> Void {
        this.m_ptr = ptr;
    }
    public func GetPtr() -> Uint64 {
        return this.m_ptr;
    }
    public func IsValid() -> Bool {
        return this.m_ptr != 0ul;
    }

    public func GetName() -> CName {
        return BwmsReflFuncGetName(this.m_ptr);
    }

    public func Call(obj: ref<IScriptable>) -> Bool {
        return BwmsReflFuncCall(this.m_ptr, obj);
    }
}

public class ReflectionEnum {
    private let m_ptr: Uint64;

    public func SetPtr(ptr: Uint64) -> Void {
        this.m_ptr = ptr;
    }
    public func GetPtr() -> Uint64 {
        return this.m_ptr;
    }
    public func IsValid() -> Bool {
        return this.m_ptr != 0ul;
    }

    public func GetValue(name: CName) -> Uint64 {
        return BwmsReflEnumGetValue(this.m_ptr, name);
    }
}

public class ReflectionClass {
    private let m_ptr: Uint64;

    public func SetPtr(ptr: Uint64) -> Void {
        this.m_ptr = ptr;
    }
    public func GetPtr() -> Uint64 {
        return this.m_ptr;
    }
    public func IsValid() -> Bool {
        return this.m_ptr != 0ul;
    }

    public func GetName() -> CName {
        return BwmsReflClassGetName(this.m_ptr);
    }

    public func GetParent() -> ref<ReflectionClass> {
        let parentPtr = BwmsReflClassGetParent(this.m_ptr);
        if parentPtr == 0ul {
            return null;
        }
        let result: ref<ReflectionClass> = new ReflectionClass();
        result.SetPtr(parentPtr);
        return result;
    }

    public func GetProperty(name: CName) -> ref<ReflectionProp> {
        let propPtr = BwmsReflClassGetProperty(this.m_ptr, name);
        if propPtr == 0ul {
            return null;
        }
        let result: ref<ReflectionProp> = new ReflectionProp();
        result.SetPtr(propPtr);
        return result;
    }

    public func GetPropertyCount() -> Int32 {
        return BwmsReflClassGetPropertyCount(this.m_ptr);
    }
    public func GetPropertyByIndex(idx: Int32) -> ref<ReflectionProp> {
        let propPtr = BwmsReflClassGetPropertyByIndex(this.m_ptr, idx);
        if propPtr == 0ul {
            return null;
        }
        let result: ref<ReflectionProp> = new ReflectionProp();
        result.SetPtr(propPtr);
        return result;
    }

    public func GetFunction(name: CName) -> ref<ReflectionFunc> {
        let funcPtr = BwmsReflClassGetFunction(this.m_ptr, name);
        if funcPtr == 0ul {
            return null;
        }
        let result: ref<ReflectionFunc> = new ReflectionFunc();
        result.SetPtr(funcPtr);
        return result;
    }

    public func MakeHandle() -> Uint64 {
        return BwmsReflMakeHandle(this.m_ptr);
    }
}

public class Reflection {
    public static func GetClass(name: CName) -> ref<ReflectionClass> {
        let clsPtr = BwmsReflGetClass(name);
        if clsPtr == 0ul {
            return null;
        }
        let result: ref<ReflectionClass> = new ReflectionClass();
        result.SetPtr(clsPtr);
        return result;
    }

    public static func GetEnum(name: CName) -> ref<ReflectionEnum> {
        let enPtr = BwmsReflGetEnum(name);
        if enPtr == 0ul {
            return null;
        }
        let result: ref<ReflectionEnum> = new ReflectionEnum();
        result.SetPtr(enPtr);
        return result;
    }

    public static func GetGlobalFunction(name: CName) -> ref<ReflectionFunc> {
        let funcPtr = BwmsReflGetGlobalFunction(name);
        if funcPtr == 0ul {
            return null;
        }
        let result: ref<ReflectionFunc> = new ReflectionFunc();
        result.SetPtr(funcPtr);
        return result;
    }
}
