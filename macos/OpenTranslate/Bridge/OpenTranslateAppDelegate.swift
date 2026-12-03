import AppKit

@MainActor
final class OpenTranslateAppDelegate: NSObject, NSApplicationDelegate {
    var closeBehavior: CloseBehavior = .ask
    var mainFocus: (any MainWindowFocusing)?
    var mainRequest: MainWindowRequestPresenter?
    private(set) var startupTask: Task<Void, Never>?

    func startOnce(_ start: @escaping @MainActor () async -> Void) {
        guard startupTask == nil else {
            return
        }
        startupTask = Task { @MainActor in
            await start()
        }
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        handleShouldTerminateAfterLastWindowClosed()
    }

    func handleShouldTerminateAfterLastWindowClosed() -> Bool {
        closeBehavior == .quit
    }

    func applicationShouldHandleReopen(
        _ sender: NSApplication,
        hasVisibleWindows flag: Bool
    ) -> Bool {
        handleReopen()
    }

    func handleReopen() -> Bool {
        mainRequest?.requestOpen()
        mainFocus?.focusMainWindow()
        return true
    }
}

extension CloseBehavior {
    init(wireText text: String) {
        switch text {
        case "quit":
            self = .quit
        case "hide":
            self = .hide
        default:
            self = .ask
        }
    }
}
