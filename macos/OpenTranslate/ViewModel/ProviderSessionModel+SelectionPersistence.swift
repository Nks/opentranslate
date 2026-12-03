import Foundation

@MainActor
extension ProviderSessionModel {
    func persistSelection() async {
        let patch = AppSettingsPatch.selection(
            providerId: activeProviderId,
            source: sourceSelection,
            target: targetLanguage
        )
        do {
            _ = try await core.settingsUpdate(
                patch: SettingsPatch(app: patch, providers: [:])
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
                    app: AppSettingsPatch.targetHistory(next),
                    providers: [:]
                )
            )
        } catch {
            recordFailure(formatted(error))
        }
    }
}
