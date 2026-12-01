import Foundation
import Observation

@MainActor
@Observable
final class AdvancedSettingsViewModel {
    static let timeoutLabel = "Request timeout (ms)"
    static let timeoutName = "Request timeout"
    static let resetButtonLabel = "Reset Settings…"
    static let resetButtonIdentifier = "Reset all local data"
    static let resetHelperText =
        "Erases saved settings. Translation history and keys in the Keychain are kept."
    static let resetHelperIdentifier = "advanced.reset.helper"
    static let resetDialogTitle = "Reset settings?"
    static let resetDialogBody =
        "This erases the settings saved on this Mac, including cached languages and "
        + "the last-used provider. Translation history and keys in the Keychain are "
        + "not affected."
    static let resetDialogBodyIdentifier = "advanced.reset.body"
    static let resetCancelLabel = "Cancel"
    static let resetCancelIdentifier = "Cancel reset"
    static let resetConfirmLabel = "Reset Settings"
    static let resetConfirmIdentifier = "Confirm reset local data"
    static let resetSuccessTitle = "Settings reset"
    static let resetSuccessDescription =
        "Settings cleared. History and Keychain keys were not affected."
    static let resetFailureTitle = "Reset failed"

    let bridge: SettingsDataBridge

    var onResetComplete: (@MainActor () async -> Void)?

    private(set) var resetDialogOpen = false
    private(set) var resetting = false

    init(bridge: SettingsDataBridge) {
        self.bridge = bridge
    }

    var timeoutValue: Double? {
        bridge.app.advanced.requestTimeoutMs
    }

    func reload() async {
        await bridge.loadIfNeeded()
    }

    func changeTimeout(value: Double?) async {
        var updated = bridge.app
        updated.advanced.requestTimeoutMs = value ?? 0
        bridge.replaceApp(updated)
        await bridge.saveAppKeys([.advanced], postsChange: false)
    }

    func openResetDialog() {
        resetDialogOpen = true
    }

    func cancelReset() {
        guard !resetting else {
            return
        }
        resetDialogOpen = false
    }

    func confirmReset() async {
        guard !resetting else {
            return
        }
        resetting = true
        defer {
            resetting = false
        }
        do {
            _ = try await bridge.core.settingsReset()
            bridge.markStale()
            await bridge.loadIfNeeded()
            bridge.syncReadOnlyNote()
            resetDialogOpen = false
            bridge.recordNotice(
                title: Self.resetSuccessTitle,
                description: Self.resetSuccessDescription,
                isError: false
            )
            if let onResetComplete {
                await onResetComplete()
            }
        } catch {
            bridge.recordNotice(
                title: Self.resetFailureTitle,
                description: errorParts(of: error).message,
                isError: true
            )
        }
    }
}
