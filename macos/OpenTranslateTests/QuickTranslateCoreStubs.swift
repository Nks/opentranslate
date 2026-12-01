import Foundation

struct ShortcutAttempt: Equatable {
    let accelerator: String
    let enabled: Bool
}

final class QuickTranslateFakeRecorder: @unchecked Sendable {
    private let lock = NSLock()

    var setShortcutError: CoreError? {
        get { withLock { setShortcutErrorStorage } }
        set { withLock { setShortcutErrorStorage = newValue } }
    }
    var chordKeyError: CoreError? {
        get { withLock { chordKeyErrorStorage } }
        set { withLock { chordKeyErrorStorage = newValue } }
    }
    var shortcutAttempts: [ShortcutAttempt] {
        withLock { shortcutAttemptsStorage }
    }
    var chordKeyEvents: [KeyEvent] {
        withLock { chordKeyEventsStorage }
    }
    var quickTranslateNowCalls: Int {
        withLock { quickTranslateNowCallsStorage }
    }
    var registeredClipboard: (any Clipboard)? {
        withLock { registeredClipboardStorage }
    }
    var registeredEvents: (any QuickTranslateEvents)? {
        withLock { registeredEventsStorage }
    }

    private var setShortcutErrorStorage: CoreError?
    private var chordKeyErrorStorage: CoreError?
    private var shortcutAttemptsStorage: [ShortcutAttempt] = []
    private var chordKeyEventsStorage: [KeyEvent] = []
    private var quickTranslateNowCallsStorage = 0
    private var registeredClipboardStorage: (any Clipboard)?
    private var registeredEventsStorage: (any QuickTranslateEvents)?

    private func withLock<T>(_ body: () -> T) -> T {
        lock.lock()
        defer {
            lock.unlock()
        }
        return body()
    }

    func recordShortcut(accelerator: String, enabled: Bool) throws {
        withLock {
            shortcutAttemptsStorage.append(
                ShortcutAttempt(accelerator: accelerator, enabled: enabled)
            )
        }
        if let setShortcutError {
            throw setShortcutError
        }
    }

    func recordChordKey(_ event: KeyEvent) throws {
        withLock {
            chordKeyEventsStorage.append(event)
        }
        if let chordKeyError {
            throw chordKeyError
        }
    }

    func recordQuickTranslateNow() {
        withLock {
            quickTranslateNowCallsStorage += 1
        }
    }

    func register(clipboard: any Clipboard) {
        withLock {
            registeredClipboardStorage = clipboard
        }
    }

    func register(events: any QuickTranslateEvents) {
        withLock {
            registeredEventsStorage = events
        }
    }
}

extension FakeCore {
    func setShortcut(accelerator: String, enabled: Bool) throws {
        try quickTranslate.recordShortcut(accelerator: accelerator, enabled: enabled)
    }

    func chordKeyDown(event: KeyEvent) throws {
        try quickTranslate.recordChordKey(event)
    }

    func quickTranslateNow() {
        quickTranslate.recordQuickTranslateNow()
    }

    func setClipboard(clipboard: any Clipboard) {
        quickTranslate.register(clipboard: clipboard)
    }

    func setQuickTranslateEvents(events: any QuickTranslateEvents) {
        quickTranslate.register(events: events)
    }

    func windowCloseDecision(isQuitting: Bool, trayActive: Bool) -> CloseDecision {
        fatalError("windowCloseDecision is unused by this lane")
    }
}
