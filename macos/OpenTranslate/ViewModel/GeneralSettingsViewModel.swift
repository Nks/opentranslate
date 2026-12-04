import Foundation
import Observation

@MainActor
@Observable
final class GeneralSettingsViewModel {
    static let debounceRange: ClosedRange<UInt32> = 0...5000

    let bridge: SettingsDataBridge

    private(set) var debounceDraft: UInt32?
    private(set) var debounceEditing = false

    init(bridge: SettingsDataBridge) {
        self.bridge = bridge
    }

    func reload() async {
        await bridge.loadIfNeeded()
    }

    var theme: Theme { bridge.app.theme }
    var debounceValue: UInt32? { bridge.app.debounceMs }
    var historyEnabled: Bool { bridge.app.historyEnabled }
    var retentionMode: HistoryRetentionMode { bridge.app.historyRetentionMode }

    var displayedDebounceValue: UInt32? {
        debounceEditing ? debounceDraft : debounceValue
    }

    var closeBehaviorChoice: CloseBehavior {
        bridge.app.closeBehavior == .quit ? .quit : .hide
    }

    func changeCloseBehavior(to behavior: CloseBehavior) async {
        var updated = bridge.app
        updated.closeBehavior = behavior
        bridge.replaceApp(updated)
        await bridge.saveAppKeys([.closeBehavior])
    }

    func changeTheme(to theme: Theme) async {
        var updated = bridge.app
        updated.theme = theme
        bridge.replaceApp(updated)
        await bridge.saveAppKeys([.theme])
    }

    func beginDebounceEdit(value: UInt32?) {
        if !debounceEditing, value == debounceValue {
            return
        }
        debounceEditing = true
        debounceDraft = value
    }

    func commitDebounceEdit() async {
        guard debounceEditing else {
            return
        }
        guard let draft = debounceDraft, draft != bridge.app.debounceMs else {
            endDebounceEdit()
            return
        }
        let stored = bridge.app
        var updated = bridge.app
        updated.debounceMs = draft
        bridge.replaceApp(updated)
        let outcome = await bridge.saveAppKeys([.debounceMs])
        if case .refused = outcome {
            bridge.replaceApp(stored)
        }
        endDebounceEdit()
    }

    func changeDebounce(value: UInt32) async {
        endDebounceEdit()
        var updated = bridge.app
        updated.debounceMs = value
        bridge.replaceApp(updated)
        await bridge.saveAppKeys([.debounceMs])
    }

    private func endDebounceEdit() {
        debounceEditing = false
        debounceDraft = nil
    }

    func changeHistoryEnabled(_ enabled: Bool) async {
        var updated = bridge.app
        updated.historyEnabled = enabled
        bridge.replaceApp(updated)
        await bridge.saveAppKeys([.historyEnabled])
    }

    func changeRetention(to mode: HistoryRetentionMode) async {
        var updated = bridge.app
        updated.historyRetentionMode = mode
        bridge.replaceApp(updated)
        await bridge.saveAppKeys([.historyRetentionMode])
    }
}
