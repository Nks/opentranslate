import Foundation
import Observation

@MainActor
@Observable
final class ProviderSessionModel {
    private(set) var descriptors: [ProviderDescriptorDto] = []
    private(set) var enabledProviderIds: Set<String> = []
    private(set) var activeProviderId: String?
    private(set) var languages: [Language] = []
    private(set) var capabilities: ProviderCapabilities?
    private(set) var providerError: String?
    private(set) var providerLoading = false

    private(set) var sourceSelection: SourceLanguageSelection = .auto
    var targetLanguage: String?
    var targetHistory: [String] = []

    private(set) var bootstrapped = false

    let core: CoreObjectProtocol
    let toastFeed = ToastFeed()
    var debounceNanoseconds: UInt64 = 350_000_000

    init(core: CoreObjectProtocol) {
        self.core = core
    }

    var toasts: [AppToast] { toastFeed.toasts }
    var surfacedFailures: [FormattedError] { toastFeed.surfacedFailures }
    var activeDescriptors: [ProviderDescriptorDto] {
        descriptors.filter { descriptor in enabledProviderIds.contains(descriptor.id) }
    }
    var hasConfiguredProvider: Bool { !activeDescriptors.isEmpty }
    var canTranslate: Bool {
        activeProviderId != nil && capabilities?.textTranslation == true
    }
    var sourceLanguages: [Language] { languages.filter { language in language.supportsSource } }
    var targetLanguages: [Language] { languages.filter { language in language.supportsTarget } }
    var selectedSourceCode: String? {
        if case .explicit(let code) = sourceSelection {
            return code
        }
        return nil
    }
    var selectedProviderDisplayName: String? {
        activeDescriptors.first { descriptor in descriptor.id == activeProviderId }?.displayName
    }

    func loadCatalog() {
        descriptors = core.providersList()
    }

    func adoptSavedSessionState(from snapshot: SettingsSnapshot) {
        enabledProviderIds = SettingsAppPatch.enabledProviderIds(
            fromProvidersJSON: snapshot.providers
        )
        debounceNanoseconds = UInt64(
            max(0, snapshot.app.debounceMs) * 1_000_000
        )
        targetHistory = snapshot.app.targetHistory
        if let savedId = snapshot.app.activeProvider.providerId,
           descriptors.contains(where: { descriptor in descriptor.id == savedId }) {
            activeProviderId = savedId
        } else {
            activeProviderId = nil
        }
        sourceSelection = snapshot.app.activeProvider.sourceSelection
        targetLanguage = snapshot.app.activeProvider.targetLanguage
    }

    func applyEnabledProviderIds(from snapshot: SettingsSnapshot) {
        enabledProviderIds = SettingsAppPatch.enabledProviderIds(
            fromProvidersJSON: snapshot.providers
        )
    }

    func bootstrap() async {
        loadCatalog()
        let snapshot: SettingsSnapshot?
        do {
            snapshot = try await core.settingsGet()
        } catch {
            recordFailure(formatted(error))
            snapshot = nil
        }
        if let snapshot {
            adoptSavedSessionState(from: snapshot)
        }
        bootstrapped = true
        if let restoredId = activeProviderId {
            await switchProvider(restoredId)
        } else if let first = activeDescriptors.first {
            await switchProvider(first.id)
        }
    }

    func switchProvider(_ providerId: String, surfaceFailureAsToast: Bool = false) async {
        providerLoading = true
        providerError = nil

        let previousTarget = targetLanguage
        let previousSource = sourceSelection

        do {
            let response = try await core.providerSwitch(
                request: ProviderSwitchRequest(providerId: providerId)
            )
            activeProviderId = providerId
            languages = response.languages
            capabilities = response.capabilities
            sourceSelection = LanguagePairRules.reconcileSource(
                previous: previousSource,
                fromCore: response.selection.source,
                languages: response.languages
            )
            let reconciledTarget = LanguagePairRules.reconcileTarget(
                previous: previousTarget,
                fromCore: response.selection.target,
                languages: response.languages
            )
            targetLanguage = reconciledTarget
                ?? LanguagePairRules.firstSupportedTarget(response.languages)
            if let responseError = response.error {
                providerError = responseError
            }
            await persistSelection()
        } catch {
            capabilities = nil
            languages = []
            let failure = formatted(error)
            providerError = failure.short
            if surfaceFailureAsToast {
                recordFailure(failure)
            }
        }
        providerLoading = false
    }

    func changeSource(_ code: String?) async {
        let next = LanguagePairRules.applySourceChange(
            current: LanguagePair(source: sourceSelection, target: targetLanguage),
            picked: code
        )
        sourceSelection = next.source
        targetLanguage = next.target
        await persistSelection()
    }

    func changeTarget(_ code: String?) async {
        let next = LanguagePairRules.applyTargetChange(
            current: LanguagePair(source: sourceSelection, target: targetLanguage),
            picked: code
        )
        sourceSelection = next.source
        targetLanguage = next.target
        await pushTargetHistory(next.target)
        await persistSelection()
    }

    func setSourceSelection(_ selection: SourceLanguageSelection) {
        sourceSelection = selection
    }

    func dismissProviderError() {
        providerError = nil
    }

    func recordFailure(_ failure: FormattedError) {
        toastFeed.recordFailure(failure)
    }

    func recordNotice(title: String, description: String, isError: Bool) {
        toastFeed.recordNotice(title: title, description: description, isError: isError)
    }

    func dismissToast(_ id: Int) {
        toastFeed.dismissToast(id)
    }

    func formatted(_ error: Error) -> FormattedError {
        formattedError(error)
    }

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
