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

    init(
        bridge: SettingsDataBridge,
        keyMonitor: any ShortcutKeyMonitoring = AppKitShortcutKeyMonitor()
    ) {
        general = GeneralSettingsViewModel(bridge: bridge)
        providers = ProvidersSettingsViewModel(bridge: bridge)
        shortcuts = ShortcutsSettingsViewModel(bridge: bridge, monitor: keyMonitor)
        advanced = AdvancedSettingsViewModel(bridge: bridge)
        about = AboutSettingsViewModel()
        advanced.onResetComplete = { [weak self] in
            await self?.reloadAllTabs()
        }
    }

    func reloadAllTabs() async {
        await general.reload()
        await providers.reload()
        await shortcuts.reload()
        await advanced.reload()
    }
}
