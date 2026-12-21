public static func BwmsSessaoEstado() -> Int32 {
    let pregame: Bool = false;
    let handler: wref<inkISystemRequestsHandler> = BwmsGetSystemRequestsHandler();
    if IsDefined(handler) {
        pregame = handler.IsPreGame();
    };
    return pregame ? 1 : 0;
}

@addMethod(PlayerPuppet)
public func BwmsAlwaysRun_player_spawned() -> Void {}
