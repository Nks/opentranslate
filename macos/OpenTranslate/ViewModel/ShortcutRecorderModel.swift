import Foundation
import Observation

@MainActor
@Observable
final class ShortcutRecorderModel {
    static let recordingPrompt = "Type the shortcut… (Esc to cancel)"
    static let unsetPlaceholder = "Click to record"
    static let missingModifierMessage =
        "Shortcut must include at least one modifier (⌘, ⌃, ⌥, or ⇧)."
    static let escapeKeyName = "Escape"
    static let cancelButtonLabel = "Cancel"
    static let cancelButtonName = "Cancel recording"
    static let clearButtonLabel = "Clear"
    static let clearButtonName = "Clear shortcut"

    private let monitor: any ShortcutKeyMonitoring
    let platform: String

    @ObservationIgnored var onCommit: ((String) -> Void)?
    @ObservationIgnored var onError: ((String) -> Void)?

    var accelerator = "" {
        didSet {
            if accelerator != oldValue {
                cancelRecording()
            }
        }
    }

    private(set) var recording = false

    init(monitor: any ShortcutKeyMonitoring, platform: String) {
        self.monitor = monitor
        self.platform = platform
    }

    var displayValue: String {
        formatShortcutForDisplay(accelerator: accelerator, platform: platform)
    }

    var hasValue: Bool {
        !displayValue.isEmpty
    }

    var buttonTitle: String {
        if recording {
            return Self.recordingPrompt
        }
        return hasValue ? displayValue : Self.unsetPlaceholder
    }

    var showsClearButton: Bool {
        !recording && hasValue
    }

    func toggleRecording() {
        if recording {
            cancelRecording()
        } else {
            beginRecording()
        }
    }

    func beginRecording() {
        recording = true
        monitor.begin { [weak self] event in
            self?.handle(event) ?? false
        }
    }

    func cancelRecording() {
        guard recording else {
            return
        }
        recording = false
        monitor.end()
    }

    func clearShortcut() {
        cancelRecording()
        onCommit?("")
    }

    @discardableResult
    func handle(_ event: ShortcutKeyEvent) -> Bool {
        guard recording, event.inTargetWindow else {
            return false
        }
        if event.key == Self.escapeKeyName {
            cancelRecording()
            return true
        }
        guard let key = Self.normalizedTriggerKey(event.key) else {
            return true
        }
        let modifiers = Self.modifierTokens(event)
        if modifiers.isEmpty {
            onError?(Self.missingModifierMessage)
            return true
        }
        let accelerator = (modifiers + [key, key]).joined(separator: "+")
        if let rejection = validateQuickTranslateShortcut(
            accelerator: accelerator,
            platform: platform
        ).first {
            onError?(rejection)
            return true
        }
        cancelRecording()
        onCommit?(accelerator)
        return true
    }

    private static func modifierTokens(_ event: ShortcutKeyEvent) -> [String] {
        var tokens: [String] = []
        if event.meta {
            tokens.append("Meta")
        }
        if event.ctrl {
            tokens.append("Ctrl")
        }
        if event.alt {
            tokens.append("Alt")
        }
        if event.shift {
            tokens.append("Shift")
        }
        return tokens
    }

    private static func normalizedTriggerKey(_ key: String) -> String? {
        if let functionName = normalizedFunctionName(key) {
            return functionName
        }
        guard key.count == 1, let character = key.first else {
            return nil
        }
        guard isASCIIAlphanumeric(character) else {
            return nil
        }
        return key.uppercased()
    }

    private static func normalizedFunctionName(_ key: String) -> String? {
        guard key.hasPrefix("F") else {
            return nil
        }
        let digits = Array(key.dropFirst())
        guard !digits.isEmpty, digits.count <= 2, digits.first != "0" else {
            return nil
        }
        guard digits.allSatisfy({ digit in
            ("0"..."9").contains(digit)
        }) else {
            return nil
        }
        guard let number = Int(String(digits)), (1...24).contains(number) else {
            return nil
        }
        return "F\(number)"
    }

    private static func isASCIIAlphanumeric(_ character: Character) -> Bool {
        isASCIILetter(character) || isASCIIDigit(character)
    }

    private static func isASCIILetter(_ character: Character) -> Bool {
        ("a"..."z").contains(character) || ("A"..."Z").contains(character)
    }

    private static func isASCIIDigit(_ character: Character) -> Bool {
        ("0"..."9").contains(character)
    }
}
