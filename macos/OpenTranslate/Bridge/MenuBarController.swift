import Foundation

@MainActor
protocol AppTerminating: AnyObject {
    func terminateApplication()
}

@MainActor
final class MenuBarController {
    private let focus: any MainWindowFocusing
    private let core: CoreObjectProtocol
    private let gate: MainWindowCloseGate
    private let terminator: any AppTerminating

    init(
        focus: any MainWindowFocusing,
        core: CoreObjectProtocol,
        gate: MainWindowCloseGate,
        terminator: any AppTerminating
    ) {
        self.focus = focus
        self.core = core
        self.gate = gate
        self.terminator = terminator
    }

    func openMainWindow() {
        focus.focusMainWindow()
    }

    func triggerQuickTranslate() {
        focus.focusMainWindow()
        core.quickTranslateNow()
    }

    func quit() {
        gate.markQuitting()
        terminator.terminateApplication()
    }
}
