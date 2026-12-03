import Foundation
import Observation

@MainActor
@Observable
final class GeneralSettingsViewModel {
    static let debounceRange: ClosedRange<UInt32> = 0...5000

    let bridge: SettingsDataBridge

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

    func changeDebounce(value: UInt32?) async {
        var updated = bridge.app
        updated.debounceMs = value ?? 0
        bridge.replaceApp(updated)
        await bridge.saveAppKeys([.debounceMs])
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
