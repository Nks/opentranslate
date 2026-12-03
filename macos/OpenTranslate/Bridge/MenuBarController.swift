import AppKit

@MainActor
protocol AppTerminating: AnyObject {
    func terminateApplication()
}

@MainActor
final class MenuBarController {
    private let focus: any MainWindowFocusing
    private let core: CoreObjectProtocol
    private let request: MainWindowRequestPresenter
    private let terminator: any AppTerminating

    init(
        focus: any MainWindowFocusing,
        core: CoreObjectProtocol,
        request: MainWindowRequestPresenter,
        terminator: any AppTerminating
    ) {
        self.focus = focus
        self.core = core
        self.request = request
        self.terminator = terminator
    }

    func openMainWindow() {
        request.requestOpen()
        focus.focusMainWindow()
    }

    func triggerQuickTranslate() {
        request.requestOpen()
        focus.focusMainWindow()
        core.quickTranslateNow()
    }

    func quit() {
        terminator.terminateApplication()
    }
}

@MainActor
final class AppKitTerminator: AppTerminating {
    func terminateApplication() {
        NSApplication.shared.terminate(nil)
    }
}
