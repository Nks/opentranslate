import Foundation

@MainActor
extension ProviderSessionModel {
    func persistSelection() async {
        let patch = SettingsAppPatch.activeProviderJSON(
            providerId: activeProviderId,
            source: sourceSelection,
            target: targetLanguage
        )
        do {
            _ = try await core.settingsUpdate(
                patch: SettingsPatch(app: patch, providers: nil)
            )
        } catch {
            recordFailure(formatted(error))
        }
    }

    func pushTargetHistory(_ code: String?) async {
        guard let next = LanguagePairRules.pushedTargetHistory(
            history: targetHistory,
            picked: code
        ) else {
            return
        }
        targetHistory = next
        do {
            _ = try await core.settingsUpdate(
                patch: SettingsPatch(
                    app: SettingsAppPatch.targetHistoryJSON(next),
                    providers: nil
                )
            )
        } catch {
            recordFailure(formatted(error))
        }
    }
}
