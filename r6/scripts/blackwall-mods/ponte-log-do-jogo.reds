public native func Log(const text: script_ref<String>) -> Void
public native func LogWarning(const text: script_ref<String>) -> Void
public native func LogError(const text: script_ref<String>) -> Void
public native func LogChannel(channel: CName, const text: script_ref<String>) -> Void
public native func LogChannelWarning(channel: CName, const text: script_ref<String>) -> Void
public native func LogChannelError(channel: CName, const text: script_ref<String>) -> Void
public native func Trace() -> Void
public native func TraceToString() -> String
