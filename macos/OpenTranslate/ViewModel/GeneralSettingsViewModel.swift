import Foundation
import Observation

@MainActor
@Observable
final class GeneralSettingsViewModel {
    let bridge: SettingsDataBridge

    init(bridge: SettingsDataBridge) {
        self.bridge = bridge
    }

    func reload() async {
        await bridge.loadIfNeeded()
    }

    var theme: Theme { bridge.app.theme }
    var debounceValue: Double? { bridge.app.debounceMs }
    var historyEnabled: Bool { bridge.app.historyEnabled }
    var retentionMode: HistoryRetentionMode { bridge.app.historyRetentionMode }

    var closeBehaviorChoice: CloseBehavior {
        bridge.app.closeBehavior == .quit ? .quit : .hide
    }

    func changeCloseBehavior(to behavior: CloseBehavior) async {
        var updated = bridge.app
        updated.closeBehavior = behavior
        bridge.replaceApp(updated)
        await bridge.saveAppKeys([.closeBehavior], postsChange: false)
    }

    func changeTheme(to theme: Theme) async {
        var updated = bridge.app
        updated.theme = theme
        bridge.replaceApp(updated)
        await bridge.saveAppKeys([.theme], postsChange: false)
    }

    func changeDebounce(value: Double?) async {
        var updated = bridge.app
        updated.debounceMs = value ?? 0
        bridge.replaceApp(updated)
        await bridge.saveAppKeys([.debounceMs], postsChange: true)
    }

    func changeHistoryEnabled(_ enabled: Bool) async {
        var updated = bridge.app
        updated.historyEnabled = enabled
        bridge.replaceApp(updated)
        await bridge.saveAppKeys([.historyEnabled], postsChange: false)
    }

    func changeRetention(to mode: HistoryRetentionMode) async {
        var updated = bridge.app
        updated.historyRetentionMode = mode
        bridge.replaceApp(updated)
        await bridge.saveAppKeys([.historyRetentionMode], postsChange: false)
    }
}
