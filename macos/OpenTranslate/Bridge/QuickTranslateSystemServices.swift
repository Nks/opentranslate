import AppKit
import ApplicationServices

@MainActor
final class AppKitQuickTranslateAlerts: QuickTranslateAlertPresenting {
    typealias KeyWindowProvider = @MainActor () -> NSWindow?
    typealias Activator = @MainActor () -> Void
    typealias ModalPresenter = @MainActor @Sendable (QuickTranslateAlert) -> Void

    private let keyWindowProvider: KeyWindowProvider
    private let activate: Activator
    private let modalPresenter: ModalPresenter

    init(
        keyWindowProvider: @escaping KeyWindowProvider = AppKitQuickTranslateAlerts.currentKeyWindow,
        activate: @escaping Activator = AppKitQuickTranslateAlerts.activateApplication,
        modalPresenter: @escaping ModalPresenter = AppKitQuickTranslateAlerts.presentModally
    ) {
        self.keyWindowProvider = keyWindowProvider
        self.activate = activate
        self.modalPresenter = modalPresenter
    }

    func present(_ alert: QuickTranslateAlert) {
        if let window = keyWindowProvider() {
            let panel = Self.makePanel(for: alert)
            panel.beginSheetModal(for: window) { response in
                MainActor.assumeIsolated {
                    Self.select(alert: alert, response: response)
                }
            }
            return
        }
        activate()
        let modalPresenter = self.modalPresenter
        Task { @MainActor in
            modalPresenter(alert)
        }
    }

    private static func currentKeyWindow() -> NSWindow? {
        NSApplication.shared.keyWindow ?? NSApplication.shared.mainWindow
    }

    private static func activateApplication() {
        NSApplication.shared.activate(ignoringOtherApps: true)
    }

    private static func presentModally(_ alert: QuickTranslateAlert) {
        let panel = makePanel(for: alert)
        select(alert: alert, response: panel.runModal())
    }

    private static func select(
        alert: QuickTranslateAlert,
        response: NSApplication.ModalResponse
    ) {
        let index = response.rawValue
            - NSApplication.ModalResponse.alertFirstButtonReturn.rawValue
        guard index >= 0, index < alert.buttons.count else {
            return
        }
        alert.onSelect?(index)
    }

    private static func makePanel(for alert: QuickTranslateAlert) -> NSAlert {
        let panel = NSAlert()
        switch alert.style {
        case .warning:
            panel.alertStyle = .warning
        case .informational:
            panel.alertStyle = .informational
        }
        panel.messageText = alert.title
        panel.informativeText = "\(alert.message)\n\n\(alert.detail)"
        for label in alert.buttons {
            panel.addButton(withTitle: label)
        }
        if alert.buttons.count > 1 {
            panel.buttons[1].keyEquivalent = "\u{1B}"
        }
        return panel
    }
}

final class SystemAccessibilityTrust: AccessibilityTrustChecking {
    func isTrusted() -> Bool {
        AXIsProcessTrusted()
    }

    func promptAndOpenAccessibilitySettings() {
        let options = [Self.promptOptionKey: true] as CFDictionary
        _ = AXIsProcessTrustedWithOptions(options)
        if let settingsURL = URL(string: Self.accessibilitySettingsURL) {
            NSWorkspace.shared.open(settingsURL)
        }
    }

    static let promptOptionKey = "AXTrustedCheckOptionPrompt"
    static let accessibilitySettingsURL =
        "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
}

final class UserDefaultsAccessibilityPromptStore: AccessibilityPromptStoring {
    nonisolated(unsafe) private let defaults: UserDefaults

    init(defaults: UserDefaults = UserDefaults.standard) {
        self.defaults = defaults
    }

    var promptShown: Bool {
        get {
            defaults.bool(forKey: Self.promptShownKey)
        }
        set {
            defaults.set(newValue, forKey: Self.promptShownKey)
        }
    }

    static let promptShownKey = "accessibilityPromptShown"
}

protocol PasteboardTextReading: Sendable {
    func readText() -> String?
}

struct SystemPasteboard: PasteboardTextReading {
    func readText() -> String? {
        NSPasteboard.general.string(forType: .string)
    }
}

final class PasteboardQuickTranslateClipboard: Clipboard {
    private let pasteboard: any PasteboardTextReading

    init(pasteboard: any PasteboardTextReading) {
        self.pasteboard = pasteboard
    }

    func readText() -> String {
        pasteboard.readText() ?? ""
    }
}
