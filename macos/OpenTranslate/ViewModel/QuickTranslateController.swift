import Foundation

struct QuickTranslateAlert {
    enum Style: Equatable {
        case warning
        case informational
    }

    let style: Style
    let title: String
    let message: String
    let detail: String
    let buttons: [String]
    let onSelect: (@Sendable (Int) -> Void)?
}

@MainActor
protocol QuickTranslateAlertPresenting: AnyObject {
    func present(_ alert: QuickTranslateAlert)
}

typealias ChordKeyHandler = @Sendable (KeyEvent) -> Void

@MainActor
protocol ChordKeyMonitoring: AnyObject {
    func begin(_ handler: @escaping ChordKeyHandler)
    func end()
}

protocol AccessibilityTrustChecking: Sendable {
    func isTrusted() -> Bool
    func promptAndOpenAccessibilitySettings()
}

protocol AccessibilityPromptStoring: AnyObject, Sendable {
    var promptShown: Bool { get set }
}

@MainActor
protocol QuickTranslateTrustRechecking: AnyObject {
    func recheckTrustForQuickTranslate()
}

enum QuickTranslateCopy {
    static let unavailableTitle = "Quick Translate unavailable"
    static let unavailableMessage = "Quick translate shortcut could not be registered"
    static let unavailableDetail =
        "Could not start the global key observer. Check that OpenTranslate Desktop "
        + "has Accessibility permission in System Settings → Privacy & Security → Accessibility."
    static let notAppliedTitle = "Quick Translate shortcut not applied"
    static let notAppliedMessage = "The new quick-translate shortcut could not be registered"
    static let accessibilityTitle = "Accessibility permission required"
    static let accessibilityMessage = "Enable the quick translate shortcut"
    static let accessibilityDetail =
        "OpenTranslate Desktop needs Accessibility permission to detect the "
        + "quick-translate chord anywhere on your Mac. Open System Settings → "
        + "Privacy & Security → Accessibility, enable OpenTranslate Desktop. "
        + "Quick translate turns on as soon as permission is granted."
    static let openSettingsButton = "Open System Settings"
    static let laterButton = "Later"
    static let okButton = "OK"
    static let noPreviousShortcut = "(none)"
}

@MainActor
final class QuickTranslateController: QuickTranslateTrustRechecking {
    private let core: CoreObjectProtocol
    private let trust: any AccessibilityTrustChecking
    private let promptStore: any AccessibilityPromptStoring
    private let alerts: any QuickTranslateAlertPresenting
    private let keys: any ChordKeyMonitoring
    private let platform: String

    private var lastApplied: String?
    private var lastEnabled = false
    private var hasRegistrar = false
    private var keysActive = false
    private var pendingAccelerator: String?
    private var waitingOnTrust = false
    private var accessibilityAlertPresentedInRun = false

    init(
        core: CoreObjectProtocol,
        trust: any AccessibilityTrustChecking,
        promptStore: any AccessibilityPromptStoring,
        alerts: any QuickTranslateAlertPresenting,
        keys: any ChordKeyMonitoring,
        platform: String = appGetPlatform()
    ) {
        self.core = core
        self.trust = trust
        self.promptStore = promptStore
        self.alerts = alerts
        self.keys = keys
        self.platform = platform
    }

    func start(accelerator: String, enabled: Bool) {
        lastEnabled = enabled
        if !enabled {
            forgetPendingRegistration()
            lastApplied = accelerator
            return
        }
        if registerObserver(accelerator: accelerator) {
            lastApplied = accelerator
        }
    }

    func applyFromSettings(accelerator: String, enabled: Bool) {
        if accelerator == lastApplied, enabled == lastEnabled {
            return
        }
        if !enabled {
            stopKeys()
            forgetPendingRegistration()
            lastApplied = accelerator
            lastEnabled = false
            return
        }
        if !hasRegistrar || !lastEnabled {
            if registerObserver(accelerator: accelerator) {
                lastApplied = accelerator
                lastEnabled = true
            }
            return
        }
        if let blocker = registrationBlocker(for: accelerator) {
            alerts.present(notAppliedAlert(previous: formatPrevious(), reason: blocker))
            return
        }
        do {
            try core.setShortcut(accelerator: accelerator, enabled: true)
        } catch {
            alerts.present(notAppliedAlert(
                previous: formatPrevious(),
                reason: errorParts(of: error).message
            ))
            return
        }
        lastApplied = accelerator
        lastEnabled = true
        startKeys()
    }

    func recheckTrustForQuickTranslate() {
        guard waitingOnTrust, let accelerator = pendingAccelerator else {
            return
        }
        guard trust.isTrusted() else {
            return
        }
        if registerObserver(accelerator: accelerator) {
            lastApplied = accelerator
            lastEnabled = true
        }
    }

    func stop() {
        stopKeys()
    }

    @discardableResult
    private func registerObserver(accelerator: String) -> Bool {
        if !trust.isTrusted() {
            pendingAccelerator = accelerator
            waitingOnTrust = true
            presentAccessibilityAlertOnce()
            return false
        }
        forgetPendingRegistration()
        hasRegistrar = true
        if let blocker = registrationBlocker(for: accelerator) {
            alerts.present(unavailableAlert(reason: blocker))
            return false
        }
        do {
            try core.setShortcut(accelerator: accelerator, enabled: true)
        } catch {
            alerts.present(unavailableAlert(reason: errorParts(of: error).message))
            return false
        }
        startKeys()
        return true
    }

    private func startKeys() {
        if keysActive {
            return
        }
        keysActive = true
        let core = self.core
        keys.begin { [weak self] event in
            do {
                try core.chordKeyDown(event: event)
            } catch {
                let reason = errorParts(of: error).message
                Task { @MainActor [weak self] in
                    self?.handleChordForwardingFailure(reason: reason)
                }
            }
        }
    }

    private func handleChordForwardingFailure(reason: String) {
        guard keysActive else {
            return
        }
        stopKeys()
        alerts.present(unavailableAlert(reason: reason))
    }

    private func stopKeys() {
        if !keysActive {
            return
        }
        keysActive = false
        keys.end()
    }

    private func registrationBlocker(for accelerator: String) -> String? {
        let parsed: ParsedShortcut
        do {
            parsed = try parseQuickTranslateShortcut(
                accelerator: accelerator,
                platform: platform
            )
        } catch {
            return errorParts(of: error).message
        }
        if !ChordKeyTable.supports(key: parsed.key) {
            return "Unsupported key \"\(parsed.key)\" for global shortcut"
        }
        return nil
    }

    private func formatPrevious() -> String {
        guard let lastApplied else {
            return QuickTranslateCopy.noPreviousShortcut
        }
        return formatShortcutForDisplay(accelerator: lastApplied, platform: platform)
    }

    private func presentAccessibilityAlertOnce() {
        guard !accessibilityAlertPresentedInRun, !promptStore.promptShown else {
            return
        }
        accessibilityAlertPresentedInRun = true
        alerts.present(accessibilityAlert())
    }

    private func forgetPendingRegistration() {
        pendingAccelerator = nil
        waitingOnTrust = false
    }

    private func accessibilityAlert() -> QuickTranslateAlert {
        QuickTranslateAlert(
            style: .informational,
            title: QuickTranslateCopy.accessibilityTitle,
            message: QuickTranslateCopy.accessibilityMessage,
            detail: QuickTranslateCopy.accessibilityDetail,
            buttons: [
                QuickTranslateCopy.openSettingsButton,
                QuickTranslateCopy.laterButton,
            ],
            onSelect: { [trust, promptStore] index in
                promptStore.promptShown = true
                if index == 0 {
                    trust.promptAndOpenAccessibilitySettings()
                }
            }
        )
    }

    private func unavailableAlert(reason: String) -> QuickTranslateAlert {
        QuickTranslateAlert(
            style: .warning,
            title: QuickTranslateCopy.unavailableTitle,
            message: QuickTranslateCopy.unavailableMessage,
            detail: "\(QuickTranslateCopy.unavailableDetail)\n\nDetails: \(reason)",
            buttons: [QuickTranslateCopy.okButton],
            onSelect: nil
        )
    }

    private func notAppliedAlert(previous: String, reason: String) -> QuickTranslateAlert {
        QuickTranslateAlert(
            style: .warning,
            title: QuickTranslateCopy.notAppliedTitle,
            message: QuickTranslateCopy.notAppliedMessage,
            detail: "The previous shortcut \"\(previous)\" remains active.\n\nDetails: \(reason)",
            buttons: [QuickTranslateCopy.okButton],
            onSelect: nil
        )
    }
}
