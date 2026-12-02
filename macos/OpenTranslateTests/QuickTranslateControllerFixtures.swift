import AppKit
import XCTest

@MainActor
final class StubChordMonitor: ChordKeyMonitoring {
    private var handler: ChordKeyHandler?

    private(set) var beginCount = 0
    private(set) var endCount = 0

    var isMonitoring: Bool {
        handler != nil
    }

    func begin(_ newHandler: @escaping ChordKeyHandler) {
        beginCount += 1
        handler = newHandler
    }

    func end() {
        endCount += 1
        handler = nil
    }

    func press(_ event: KeyEvent) {
        handler?(event)
    }

    func forward(_ event: NSEvent) {
        guard let handler else {
            return
        }
        AppKitChordKeyMonitor.deliver(event: event, to: handler)
    }
}

func makeKeyDownEvent(
    keyCode: UInt16,
    characters: String,
    modifiers: NSEvent.ModifierFlags,
    isRepeat: Bool
) -> NSEvent? {
    NSEvent.keyEvent(
        with: .keyDown,
        location: .zero,
        modifierFlags: modifiers,
        timestamp: 0,
        windowNumber: 0,
        context: nil,
        characters: characters,
        charactersIgnoringModifiers: characters,
        isARepeat: isRepeat,
        keyCode: keyCode
    )
}

@MainActor
final class StubAlertPresenter: QuickTranslateAlertPresenting {
    private(set) var presented: [QuickTranslateAlert] = []

    func present(_ alert: QuickTranslateAlert) {
        presented.append(alert)
    }
}

final class StubTrust: AccessibilityTrustChecking, @unchecked Sendable {
    var trusted = true
    var checkCount = 0
    var promptCount = 0

    func isTrusted() -> Bool {
        checkCount += 1
        return trusted
    }

    func promptAndOpenAccessibilitySettings() {
        promptCount += 1
    }
}

final class StubPromptStore: AccessibilityPromptStoring, @unchecked Sendable {
    var promptShown: Bool

    init(promptShown: Bool = false) {
        self.promptShown = promptShown
    }
}

@MainActor
final class StubTrustRechecker: QuickTranslateTrustRechecking {
    private(set) var recheckCount = 0

    func recheckTrustForQuickTranslate() {
        recheckCount += 1
    }
}
