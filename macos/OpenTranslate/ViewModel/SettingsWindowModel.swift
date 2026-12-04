import Foundation
import Observation

@MainActor
@Observable
final class SettingsWindowModel {
    let general: GeneralSettingsViewModel
    let providers: ProvidersSettingsViewModel
    let shortcuts: ShortcutsSettingsViewModel
    let advanced: AdvancedSettingsViewModel
    let about: AboutSettingsViewModel
    private let activationRelay: AppActivationRelay

    init(
        bridge: SettingsDataBridge,
        keyMonitor: any ShortcutKeyMonitoring = AppKitShortcutKeyMonitor(),
        trust: any AccessibilityTrustChecking = SystemAccessibilityTrust(),
        trustRechecker: (any QuickTranslateTrustRechecking)? = nil,
        activationRelay: AppActivationRelay = AppActivationRelay()
    ) {
        self.activationRelay = activationRelay
        general = GeneralSettingsViewModel(bridge: bridge)
        providers = ProvidersSettingsViewModel(bridge: bridge)
        shortcuts = ShortcutsSettingsViewModel(
            bridge: bridge,
            monitor: keyMonitor,
            trust: trust,
            trustRechecker: trustRechecker
        )
        advanced = AdvancedSettingsViewModel(bridge: bridge)
        about = AboutSettingsViewModel()
        advanced.onResetComplete = { [weak self] in
            await self?.reloadAllTabs()
        }
    }

    func registerActivationRefresh() {
        activationRelay.setRefresh({ [shortcuts] in
            shortcuts.refreshAccessibilityPermission()
        }, for: self)
    }

    func unregisterActivationRefresh() {
        activationRelay.setRefresh(nil, for: self)
    }

    func reloadAllTabs() async {
        await general.reload()
        await providers.reload()
        await shortcuts.reload()
        await advanced.reload()
    }

    func commitPendingEdits() async {
        await general.commitDebounceEdit()
        await advanced.commitTimeoutEdit()
        await providers.commitPendingNumberEdits()
    }
}
