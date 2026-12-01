import AppKit

struct ShortcutKeyEvent: Equatable, Sendable {
    let key: String
    let meta: Bool
    let ctrl: Bool
    let alt: Bool
    let shift: Bool
    let inTargetWindow: Bool
}

typealias ShortcutKeyHandler = @Sendable @MainActor (ShortcutKeyEvent) -> Bool

@MainActor
protocol ShortcutKeyMonitoring: AnyObject {
    func begin(_ handler: @escaping ShortcutKeyHandler)
    func end()
}

enum ShortcutKeyName {
    static let escapeCode: UInt16 = 0x35
    static let tabCode: UInt16 = 0x30
    static let returnCode: UInt16 = 0x24
    static let keypadEnterCode: UInt16 = 0x4C
    static let backspaceCode: UInt16 = 0x33
    static let forwardDeleteCode: UInt16 = 0x75

    private static let functionKeyHead: UInt32 = 0xF704
    private static let functionKeyCount: UInt32 = 24
    private static let controlLetterHead: UInt32 = 0x01
    private static let controlLetterTail: UInt32 = 0x1A
    private static let controlLetterOffset: UInt32 = 0x60

    static func name(keyCode: UInt16, characters: String?) -> String {
        switch keyCode {
        case escapeCode:
            return "Escape"
        case tabCode:
            return "Tab"
        case returnCode:
            return "Return"
        case keypadEnterCode:
            return "Enter"
        case backspaceCode:
            return "Delete"
        case forwardDeleteCode:
            return "ForwardDelete"
        default:
            break
        }
        guard let scalar = characters?.unicodeScalars.first else {
            return ""
        }
        let value = scalar.value
        if value >= functionKeyHead, value < functionKeyHead + functionKeyCount {
            return "F\(Int(value - functionKeyHead) + 1)"
        }
        if value >= controlLetterHead, value <= controlLetterTail {
            return UnicodeScalar(value + controlLetterOffset).map(String.init) ?? ""
        }
        return String(scalar)
    }
}

final class AppKitShortcutKeyMonitor: ShortcutKeyMonitoring {
    private var monitor: Any?

    func begin(_ handler: @escaping ShortcutKeyHandler) {
        end()
        let targetWindow = NSApp.keyWindow
        monitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { event in
            guard let targetWindow, event.window === targetWindow else {
                return event
            }
            let keyEvent = ShortcutKeyEvent(
                key: ShortcutKeyName.name(
                    keyCode: event.keyCode,
                    characters: event.charactersIgnoringModifiers
                ),
                meta: event.modifierFlags.contains(.command),
                ctrl: event.modifierFlags.contains(.control),
                alt: event.modifierFlags.contains(.option),
                shift: event.modifierFlags.contains(.shift),
                inTargetWindow: true
            )
            return handler(keyEvent) ? nil : event
        }
    }

    func end() {
        guard let monitor else {
            return
        }
        NSEvent.removeMonitor(monitor)
        self.monitor = nil
    }
}
