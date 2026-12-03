import Accessibility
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
    private(set) var providerErrorDetail: String?
    private(set) var appError: String?
    private(set) var appErrorDetail: String?
    private(set) var providerLoading = false
    private(set) var providerUnavailableReason: String?

    private(set) var sourceSelection: SourceLanguageSelection = .auto
    var targetLanguage: String?
    var targetHistory: [String] = []

    private(set) var bootstrapped = false
    private(set) var surfacedFailures: [FormattedError] = []

    let core: CoreObjectProtocol
    var debounceNanoseconds: UInt64 = 350_000_000
    var secretSwitchQuietNanoseconds: UInt64 = 600_000_000
    private var providerSwitchGeneration = 0
    @ObservationIgnored private(set) var inFlightSwitchProviderId: String?
    @ObservationIgnored private(set) var pendingSettingsSwitch: Task<Void, Never>?
    @ObservationIgnored private(set) var pendingSecretSwitches: [String: Task<Void, Never>] = [:]

    init(core: CoreObjectProtocol) {
        self.core = core
    }

    var activeDescriptors: [ProviderDescriptorDto] {
        descriptors.filter { descriptor in enabledProviderIds.contains(descriptor.id) }
    }
    var hasConfiguredProvider: Bool { !activeDescriptors.isEmpty }
    var providerCanTranslate: Bool {
        activeProviderId != nil
            && capabilities?.textTranslation == true
    }
    var canTranslate: Bool {
        providerCanTranslate && targetLanguage != nil
    }
    var hasEmptyCatalog: Bool {
        activeProviderId != nil
            && capabilities != nil
            && !providerLoading
            && languages.isEmpty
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
        enabledProviderIds = snapshot.providers.enabledProviderIds()
        debounceNanoseconds = UInt64(snapshot.app.debounceMs) * 1_000_000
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

    func applySavedValuesFromSnapshot(_ snapshot: SettingsSnapshot) {
        enabledProviderIds = snapshot.providers.enabledProviderIds()
        debounceNanoseconds = UInt64(snapshot.app.debounceMs) * 1_000_000
    }

    func clearLoadedProviderState() {
        languages = []
        capabilities = nil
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

    func switchProvider(_ providerId: String) async {
        providerSwitchGeneration += 1
        let generation = providerSwitchGeneration
        inFlightSwitchProviderId = providerId
        defer {
            if generation == providerSwitchGeneration {
                inFlightSwitchProviderId = nil
            }
        }
        providerLoading = true
        clearProviderNotice()
        providerUnavailableReason = nil

        let previousTarget = targetLanguage
        let previousSource = sourceSelection

        do {
            let response = try await core.providerSwitch(
                request: ProviderSwitchRequest(providerId: providerId)
            )
            guard generation == providerSwitchGeneration else {
                return
            }
            activeProviderId = providerId
            languages = response.languages
            capabilities = response.capabilities
            providerUnavailableReason = Self.unavailableReason(after: response)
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
                showNotice(responseError, detail: nil, fromProvider: true)
            }
            await persistSelection()
            guard generation == providerSwitchGeneration else {
                return
            }
            providerLoading = false
        } catch {
            guard generation == providerSwitchGeneration else {
                return
            }
            capabilities = nil
            languages = []
            let failure = formatted(error)
            providerUnavailableReason = failure.short
            showNotice(failure.short, detail: failure.detail, fromProvider: true)
            providerLoading = false
        }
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

    func clearProviderNotice() {
        providerError = nil
        providerErrorDetail = nil
    }

    func clearAppNotice() {
        appError = nil
        appErrorDetail = nil
    }

    private func showNotice(_ text: String, detail: String?, fromProvider: Bool) {
        let newlyShown = fromProvider ? providerError != text : appError != text
        if fromProvider {
            providerError = text
            providerErrorDetail = detail
        } else {
            appError = text
            appErrorDetail = detail
        }
        if newlyShown {
            AccessibilityNotification.Announcement(text).post()
        }
    }

    func recordFailure(_ failure: FormattedError) {
        noteFailure(failure)
        showNotice(failure.short, detail: failure.detail, fromProvider: false)
    }

    func noteFailure(_ failure: FormattedError) {
        surfacedFailures.append(failure)
    }

    func formatted(_ error: Error) -> FormattedError {
        formattedError(error)
    }

    func supersedeScheduledProviderSwitches() {
        pendingSettingsSwitch?.cancel()
        pendingSettingsSwitch = nil
        for switchTask in pendingSecretSwitches.values {
            switchTask.cancel()
        }
        pendingSecretSwitches = [:]
        providerSwitchGeneration += 1
        inFlightSwitchProviderId = nil
        providerLoading = false
        providerUnavailableReason = nil
        clearProviderNotice()
    }

    func scheduleProviderSwitch(_ providerId: String, onlyIfCounted: Bool) {
        pendingSettingsSwitch = Task { [weak self] in
            guard let self, !Task.isCancelled else {
                return
            }
            if onlyIfCounted {
                await self.reswitchProviderIfCounted(providerId)
            } else {
                await self.switchProvider(providerId)
            }
        }
    }

    func scheduleSecretSwitch(providerId: String) {
        pendingSecretSwitches[providerId]?.cancel()
        let quietNanoseconds = secretSwitchQuietNanoseconds
        let switchTask = Task { [weak self] in
            try? await Task.sleep(nanoseconds: quietNanoseconds)
            guard let self, !Task.isCancelled else {
                return
            }
            self.pendingSecretSwitches[providerId] = nil
            await self.reswitchProviderIfCounted(providerId)
        }
        pendingSecretSwitches[providerId] = switchTask
        pendingSettingsSwitch = switchTask
    }

    func reswitchProviderIfCounted(_ providerId: String) async {
        if let countedProviderId = inFlightSwitchProviderId ?? activeProviderId {
            guard countedProviderId == providerId else {
                return
            }
        } else {
            let isProviderEnabled = activeDescriptors.contains { descriptor in
                descriptor.id == providerId
            }
            guard isProviderEnabled else {
                return
            }
        }
        await switchProvider(providerId)
    }
}
