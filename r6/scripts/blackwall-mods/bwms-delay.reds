public class BwmsDelayedCall extends DelayCallback {

    public let Target: wref<IScriptable>;
    public let FunctionName: CName;

    public func Call() -> Void {
        let target: ref<IScriptable> = this.Target;
        if !IsDefined(target) {
            return;
        }
        BwmsCallMethod(target, this.FunctionName);
    }
}

public abstract class BwmsDelay {

    public static func OneFrame() -> Float = 0.016

    public static func After(game: GameInstance, seconds: Float,
                             target: ref<IScriptable>, functionName: CName) -> Bool {
        if !IsDefined(target) {
            return false;
        }
        let delaySystem: ref<DelaySystem> = GameInstance.GetDelaySystem(game);
        if !IsDefined(delaySystem) {
            return false;
        }
        let call: ref<BwmsDelayedCall> = new BwmsDelayedCall();
        call.Target = target;
        call.FunctionName = functionName;
        delaySystem.DelayCallback(call, seconds, false);
        return true;
    }

    public static func NextFrame(game: GameInstance, target: ref<IScriptable>, functionName: CName) -> Bool {
        return BwmsDelay.After(game, BwmsDelay.OneFrame(), target, functionName);
    }
}
