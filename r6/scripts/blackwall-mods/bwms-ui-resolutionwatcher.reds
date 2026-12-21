public abstract class BwmsResolutionListener extends IScriptable {
    public func OnResolutionChanged(size: BwmsScreenSize, first: Bool) -> Void {}
}

public class BwmsResolutionWatcher extends ScriptableSystem {

    private let m_listeners: array<wref<BwmsResolutionListener>>;
    private let m_lastW: Int32;
    private let m_lastH: Int32;
    private let m_seen: Bool;

    public static func Get(game: GameInstance) -> ref<BwmsResolutionWatcher> {
        let container: ref<ScriptableSystemsContainer> = GameInstance.GetScriptableSystemsContainer(game);
        if !IsDefined(container) {
            return null;
        }
        return container.Get(n"BwmsResolutionWatcher") as BwmsResolutionWatcher;
    }

    public func Register(listener: wref<BwmsResolutionListener>) -> Bool {
        if !IsDefined(listener) || ArrayContains(this.m_listeners, listener) {
            return false;
        }
        ArrayPush(this.m_listeners, listener);
        return true;
    }

    public func Unregister(listener: wref<BwmsResolutionListener>) -> Bool {
        let i: Int32 = ArraySize(this.m_listeners) - 1;
        while i >= 0 {
            if this.m_listeners[i] == listener {
                ArrayErase(this.m_listeners, i);
                return true;
            }
            i -= 1;
        }
        return false;
    }

    public func GetLastWidth() -> Int32 {
        return this.m_lastW;
    }

    public func GetLastHeight() -> Int32 {
        return this.m_lastH;
    }

    public func HasReading() -> Bool {
        return this.m_seen;
    }

    public func Poll() -> Bool {
        let game: GameInstance = GetGameInstance();
        let now: BwmsScreenSize = ScreenHelper.GetScreenSize(game);
        if !now.IsValid {
            return false;
        }
        let first: Bool = !this.m_seen;
        let changed: Bool = first || now.Width != this.m_lastW || now.Height != this.m_lastH;
        if !changed {
            return false;
        }
        this.m_lastW = now.Width;
        this.m_lastH = now.Height;
        this.m_seen = true;
        for listener in this.m_listeners {
            if IsDefined(listener) {
                listener.OnResolutionChanged(now, first);
            }
        }
        return true;
    }
}
