import AppKit

@MainActor
final class OpenTranslateAppDelegate: NSObject, NSApplicationDelegate {
    var closeGate: MainWindowCloseGate?
    var mainFocus: (any MainWindowFocusing)?

    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        handleShouldTerminate()
    }

    func handleShouldTerminate() -> NSApplication.TerminateReply {
        closeGate?.markQuitting()
        return .terminateNow
    }

    func applicationShouldHandleReopen(
        _ sender: NSApplication,
        hasVisibleWindows flag: Bool
    ) -> Bool {
        handleReopen()
    }

    func handleReopen() -> Bool {
        mainFocus?.focusMainWindow()
        return true
    }
}
