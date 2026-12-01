import Foundation

extension FakeCore {
    func setShortcut(accelerator: String, enabled: Bool) throws {
        fatalError("setShortcut is unused by this lane")
    }

    func chordKeyDown(event: KeyEvent) throws {
        fatalError("chordKeyDown is unused by this lane")
    }

    func quickTranslateNow() {
        fatalError("quickTranslateNow is unused by this lane")
    }

    func setClipboard(clipboard: any Clipboard) {
        fatalError("setClipboard is unused by this lane")
    }

    func setQuickTranslateEvents(events: any QuickTranslateEvents) {
        fatalError("setQuickTranslateEvents is unused by this lane")
    }

    func windowCloseDecision(isQuitting: Bool, trayActive: Bool) -> CloseDecision {
        fatalError("windowCloseDecision is unused by this lane")
    }
}
