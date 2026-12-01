import AppKit

@MainActor
final class AppKitTerminator: AppTerminating {
    func terminateApplication() {
        NSApplication.shared.terminate(nil)
    }
}

@MainActor
final class AppKitMainWindowHide: MainWindowHiding {
    private let mainWindowFinder: @MainActor () -> NSWindow?

    init(mainWindowFinder: @escaping @MainActor () -> NSWindow? = AppKitMainWindowHide.mainWindow) {
        self.mainWindowFinder = mainWindowFinder
    }

    func hideMainWindow() {
        mainWindowFinder()?.orderOut(nil)
    }

    private static func mainWindow() -> NSWindow? {
        NSApp.windows.first { window in
            window.identifier?.rawValue == AppKitMainWindowFocus.mainWindowIdentifier
        }
    }
}

@MainActor
final class AppKitCloseChoiceAlerts: CloseChoicePresenting {
    static let title = "Hide to menu bar or quit?"
    static let message =
        "OpenTranslate keeps a menu bar icon for quick access. "
        + "Closing the window can either keep the app running in "
        + "the menu bar or quit entirely."
    static let rememberLabel = "Remember this choice"
    static let hideLabel = "Hide to Menu Bar"
    static let quitLabel = "Quit"
    static let cancelLabel = "Cancel"

    private let keyWindowProvider: @MainActor () -> NSWindow?

    init(
        keyWindowProvider: @escaping @MainActor () -> NSWindow? =
            AppKitCloseChoiceAlerts.targetWindow
    ) {
        self.keyWindowProvider = keyWindowProvider
    }

    func presentChoices(onResponse: @escaping @MainActor (MainWindowCloseChoice, Bool) -> Void) {
        let alert = Self.makeAlert()
        let handle: @MainActor (NSApplication.ModalResponse) -> Void = { response in
            onResponse(
                Self.choice(for: response),
                Self.rememberSelected(alert)
            )
        }
        if let window = keyWindowProvider() {
            alert.beginSheetModal(for: window) { response in
                MainActor.assumeIsolated {
                    handle(response)
                }
            }
            return
        }
        NSApplication.shared.activate(ignoringOtherApps: true)
        Task { @MainActor in
            handle(alert.runModal())
        }
    }

    private static func targetWindow() -> NSWindow? {
        NSApp.keyWindow
            ?? NSApp.mainWindow
            ?? NSApp.windows.first { window in
                window.identifier?.rawValue == AppKitMainWindowFocus.mainWindowIdentifier
            }
    }

    private static func makeAlert() -> NSAlert {
        let alert = NSAlert()
        alert.messageText = title
        alert.informativeText = message
        alert.addButton(withTitle: hideLabel)
        alert.addButton(withTitle: quitLabel)
        alert.addButton(withTitle: cancelLabel)
        alert.accessoryView = makeRememberCheckbox()
        return alert
    }

    private static func makeRememberCheckbox() -> NSView {
        let checkbox = NSButton(checkboxWithTitle: rememberLabel, target: nil, action: nil)
        checkbox.allowsMixedState = false
        return checkbox
    }

    private static func rememberSelected(_ alert: NSAlert) -> Bool {
        guard let checkbox = alert.accessoryView as? NSButton else {
            return false
        }
        return checkbox.state == .on
    }

    private static func choice(
        for response: NSApplication.ModalResponse
    ) -> MainWindowCloseChoice {
        switch response.rawValue - NSApplication.ModalResponse.alertFirstButtonReturn.rawValue {
        case 0:
            return .hide
        case 1:
            return .quit
        default:
            return .cancel
        }
    }
}
