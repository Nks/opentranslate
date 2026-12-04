import Foundation
import Observation

@MainActor
@Observable
final class AdvancedSettingsViewModel {
    static let timeoutLabel = "Request timeout (ms)"
    static let timeoutName = "Request timeout"
    static let timeoutRange: ClosedRange<UInt32> = 1...UInt32.max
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
    static let resetConfirmLabel = "Reset Settings"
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

    private(set) var timeoutDraft: UInt32?
    private(set) var timeoutEditing = false

    var timeoutValue: UInt32? {
        bridge.app.advanced.requestTimeoutMs
    }

    var displayedTimeoutValue: UInt32? {
        timeoutEditing ? timeoutDraft : timeoutValue
    }

    func reload() async {
        await bridge.loadIfNeeded()
    }

    func beginTimeoutEdit(value: UInt32?) {
        if !timeoutEditing, value == timeoutValue {
            return
        }
        timeoutEditing = true
        timeoutDraft = value
    }

    func commitTimeoutEdit() async {
        guard timeoutEditing else {
            return
        }
        guard let draft = timeoutDraft, draft != bridge.app.advanced.requestTimeoutMs else {
            endTimeoutEdit()
            return
        }
        let stored = bridge.app
        var updated = bridge.app
        updated.advanced.requestTimeoutMs = draft
        bridge.replaceApp(updated)
        let outcome = await bridge.saveAppKeys([.advanced])
        if case .refused = outcome {
            bridge.replaceApp(stored)
        }
        endTimeoutEdit()
    }

    func changeTimeout(value: UInt32) async {
        endTimeoutEdit()
        var updated = bridge.app
        updated.advanced.requestTimeoutMs = value
        bridge.replaceApp(updated)
        await bridge.saveAppKeys([.advanced])
    }

    private func endTimeoutEdit() {
        timeoutEditing = false
        timeoutDraft = nil
    }

    func openResetDialog() {
        guard !resetting else {
            return
        }
        resetDialogOpen = true
    }

    func cancelReset() {
        resetDialogOpen = false
    }

    func confirmReset() async {
        guard !resetting else {
            return
        }
        resetting = true
        resetDialogOpen = false
        defer {
            resetting = false
        }
        switch await bridge.resetSavedSettings() {
        case .applied:
            bridge.markStale()
            await bridge.loadIfNeeded()
            bridge.syncReadOnlyNote()
            bridge.recordNotice(
                title: Self.resetSuccessTitle,
                description: Self.resetSuccessDescription,
                isError: false
            )
            if let onResetComplete {
                await onResetComplete()
            }
        case .refused(let message):
            bridge.recordNotice(
                title: Self.resetFailureTitle,
                description: message,
                isError: true
            )
        }
    }
}
