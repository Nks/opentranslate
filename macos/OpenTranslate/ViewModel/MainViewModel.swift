import Foundation
import Observation

struct AppToast: Equatable, Identifiable {
    let id: Int
    let title: String
    let description: String
}

@MainActor
@Observable
final class MainViewModel {
    private(set) var descriptors: [ProviderDescriptorDto] = []
    private(set) var enabledProviderIds: Set<String> = []
    private(set) var activeProviderId: String?
    private(set) var languages: [Language] = []
    private(set) var capabilities: ProviderCapabilities?
    private(set) var providerError: String?
    private(set) var providerLoading = false

    var sourceText = ""
    var translatedText = ""
    var detectedSourceLanguage: String?
    var translationError: String?
    var translationErrorDetail: String?
    var translationLoading = false

    private(set) var sourceSelection: SourceLanguageSelection = .auto
    var targetLanguage: String?
    var targetHistory: [String] = []
    var surfacedFailures: [FormattedError] = []
    var toasts: [AppToast] = []

    let core: CoreObjectProtocol
    var debounceNanoseconds: UInt64 = 350_000_000
    var scheduleID = 0
    var scheduledTask: Task<Void, Never>?
    var toastID = 0

    init(core: CoreObjectProtocol) {
        self.core = core
    }

    var activeDescriptors: [ProviderDescriptorDto] {
        descriptors.filter { descriptor in enabledProviderIds.contains(descriptor.id) }
    }
    var hasConfiguredProvider: Bool { !activeDescriptors.isEmpty }
    var canTranslate: Bool {
        activeProviderId != nil && capabilities?.textTranslation == true
    }
    var inputDisabled: Bool { !canTranslate }
    var statusLoading: Bool { translationLoading || providerLoading }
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

    func bootstrap() async {
        descriptors = core.providersList()
        let snapshot: SettingsSnapshot?
        do {
            snapshot = try await core.settingsGet()
        } catch {
            recordFailure(formatted(error))
            snapshot = nil
        }
        if let snapshot {
            enabledProviderIds = SettingsAppPatch.enabledProviderIds(
                fromProvidersJSON: snapshot.providers
            )
            debounceNanoseconds = UInt64(
                max(0, snapshot.app.debounceMs) * 1_000_000
            )
            targetHistory = snapshot.app.targetHistory
            let saved = snapshot.app.activeProvider
            if let savedId = saved.providerId,
               descriptors.contains(where: { descriptor in descriptor.id == savedId }) {
                activeProviderId = savedId
            } else {
                activeProviderId = nil
            }
            sourceSelection = saved.sourceSelection
            targetLanguage = saved.targetLanguage
        }
        if let restoredId = activeProviderId {
            await switchProvider(restoredId)
        } else if let first = activeDescriptors.first {
            await switchProvider(first.id)
        }
    }

    func switchProvider(_ providerId: String) async {
        cancelSchedule()
        providerLoading = true
        providerError = nil
        defer { providerLoading = false }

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
            if canTranslate,
               !LanguagePairRules.trimmedJavaScriptWhitespace(sourceText).isEmpty {
                scheduleTranslate()
            }
        } catch {
            capabilities = nil
            languages = []
            providerError = formatted(error).short
        }
    }

    func onSourceInput(_ text: String) {
        sourceText = text
        scheduleTranslate()
    }

    func changeSource(_ code: String?) async {
        let next = LanguagePairRules.applySourceChange(
            current: LanguagePair(source: sourceSelection, target: targetLanguage),
            picked: code
        )
        sourceSelection = next.source
        targetLanguage = next.target
        await persistSelection()
        scheduleTranslate()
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
        scheduleTranslate()
    }

    func swapLanguages() async {
        guard case .explicit(let currentSource) = sourceSelection else {
            return
        }
        if let currentTarget = targetLanguage {
            sourceSelection = .explicit(code: currentTarget)
        }
        if !currentSource.isEmpty {
            targetLanguage = currentSource
        }
        if !translatedText.isEmpty {
            sourceText = translatedText
            translatedText = ""
        }
        await persistSelection()
        scheduleTranslate()
    }

    func clearInput() {
        sourceText = ""
        translatedText = ""
        detectedSourceLanguage = nil
        translationError = nil
        translationErrorDetail = nil
        cancelSchedule()
        core.translateCancel()
    }

    func dismissProviderError() {
        providerError = nil
    }

    func dismissToast(_ id: Int) {
        toasts.removeAll { toast in toast.id == id }
    }

    func recordFailure(_ failure: FormattedError) {
        surfacedFailures.append(failure)
        toastID += 1
        let toast = AppToast(
            id: toastID,
            title: "Error",
            description: failure.detail
        )
        toasts.append(toast)
        Task { [weak self] in
            try? await Task.sleep(nanoseconds: 5_000_000_000)
            self?.dismissToast(toast.id)
        }
    }

    func retryTranslation() {
        scheduleTranslate()
    }

    func scheduleTranslate() {
        cancelSchedule()
        let id = scheduleID
        let nanoseconds = debounceNanoseconds
        scheduledTask = Task { [weak self] in
            try? await Task.sleep(nanoseconds: nanoseconds)
            if Task.isCancelled {
                return
            }
            guard let self else {
                return
            }
            if self.scheduleID != id {
                return
            }
            await self.executeTranslate()
        }
    }

    func cancelSchedule() {
        scheduleID += 1
        scheduledTask?.cancel()
        scheduledTask = nil
    }
}
