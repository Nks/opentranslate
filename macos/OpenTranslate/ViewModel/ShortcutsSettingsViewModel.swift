import Foundation
import Observation

@MainActor
@Observable
final class ShortcutsSettingsViewModel {
    static let shortcutLabel = "Quick translate shortcut"
    static let helpText =
        "Click the field, then press the key combination you want. "
        + "The shortcut is always the same key pressed twice."
    static let enableLabel = "Enable quick translate"
    static let emptyShortcutMessage =
        "Shortcut can't be empty. Record a new shortcut or keep the current one."
    static let accessibilityNote =
        "Quick translate needs Accessibility permission to watch its shortcut. "
        + "Grant it in System Settings, then return to this app."
    static let openSettingsButtonTitle = "Open System Settings…"

    let bridge: SettingsDataBridge
    let recorder: ShortcutRecorderModel

    private let trust: any AccessibilityTrustChecking
    private let trustRechecker: (any QuickTranslateTrustRechecking)?

    private(set) var accessibilityPermissionMissing = false

    init(
        bridge: SettingsDataBridge,
        monitor: any ShortcutKeyMonitoring = AppKitShortcutKeyMonitor(),
        trust: any AccessibilityTrustChecking = SystemAccessibilityTrust(),
        trustRechecker: (any QuickTranslateTrustRechecking)? = nil,
        platform: String = appGetPlatform()
    ) {
        self.bridge = bridge
        self.trust = trust
        self.trustRechecker = trustRechecker
        recorder = ShortcutRecorderModel(monitor: monitor, platform: platform)
        recorder.onCommit = { [weak self] accelerator in
            Task {
                await self?.apply(accelerator: accelerator)
            }
        }
        recorder.onError = { [weak self] message in
            self?.reportFailure(message)
        }
    }

    var quickTranslateEnabled: Bool {
        bridge.app.shortcuts.quickTranslateEnabled
    }

    func reload() async {
        await bridge.loadIfNeeded()
        recorder.accelerator = bridge.app.shortcuts.quickTranslate
        refreshAccessibilityPermission()
    }

    func tabAppeared() {
        refreshAccessibilityPermission()
        trustRechecker?.recheckTrustForQuickTranslate()
    }

    func openAccessibilitySettings() {
        trust.promptAndOpenAccessibilitySettings()
    }

    func apply(accelerator: String) async {
        guard !accelerator.isEmpty else {
            reportFailure(Self.emptyShortcutMessage)
            return
        }
        var updated = bridge.app
        updated.shortcuts.quickTranslate = accelerator
        bridge.replaceApp(updated)
        recorder.accelerator = accelerator
        await bridge.saveAppKeys([.shortcuts], postsChange: false)
    }

    func changeEnabled(_ enabled: Bool) async {
        var updated = bridge.app
        updated.shortcuts.quickTranslateEnabled = enabled
        bridge.replaceApp(updated)
        await bridge.saveAppKeys([.shortcuts], postsChange: false)
        refreshAccessibilityPermission()
    }

    func reportFailure(_ message: String) {
        bridge.recordNotice(
            title: ToastFeed.errorTitle,
            description: message,
            isError: true
        )
    }

    func refreshAccessibilityPermission() {
        accessibilityPermissionMissing = quickTranslateEnabled && !trust.isTrusted()
    }
}
