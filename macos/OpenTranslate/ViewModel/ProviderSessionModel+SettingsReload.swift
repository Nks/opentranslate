import Foundation

enum SavedSettingsChange: Equatable {
    case app(Set<AppSettingKey>)
    case provider(String)
    case secret(String)
    case reset
}

@MainActor
extension ProviderSessionModel {
    func settingsSaved(_ change: SavedSettingsChange, snapshot: SettingsSnapshot?) {
        switch change {
        case .reset:
            guard let snapshot else {
                return
            }
            supersedeScheduledProviderSwitches()
            adoptSavedSessionState(from: snapshot)
            if let restoredId = activeProviderId {
                scheduleProviderSwitch(restoredId, onlyIfCounted: false)
                return
            }
            if let first = activeDescriptors.first {
                scheduleProviderSwitch(first.id, onlyIfCounted: false)
                return
            }
            clearLoadedProviderState()
        case .app:
            if let snapshot {
                applySavedValuesFromSnapshot(snapshot)
            }
        case .provider(let providerId):
            if let snapshot {
                applySavedValuesFromSnapshot(snapshot)
            }
            scheduleProviderSwitch(providerId, onlyIfCounted: true)
        case .secret(let providerId):
            if let snapshot {
                applySavedValuesFromSnapshot(snapshot)
            }
            scheduleSecretSwitch(providerId: providerId)
        }
    }
}
