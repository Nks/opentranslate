import Accessibility
import Foundation
import Observation

@MainActor
@Observable
final class SettingsDataBridge {
    static let errorTitle = "Error"
    static let defaultStatusNoticeLifetimeNanoseconds: UInt64 = 5_000_000_000

    private(set) var app = AppSettings.defaults()
    private(set) var providerSlices: [String: [String: ProviderValue]] = [:]
    private(set) var secretPresence: [String: Bool] = [:]
    private(set) var vaultEphemeral: [String: Bool] = [:]
    private(set) var saveMessage: String?
    private(set) var statusNotice: String?
    private(set) var alertNotice: SettingsNotice?
    private(set) var alertPresentations = 0
    private(set) var readOnlyNote: String?
    private(set) var loading = false

    let core: CoreObjectProtocol
    let picker: any CredentialsFilePicking
    let session: ProviderSessionModel
    private var loaded = false
    private let writeChain = SettingsWriteChain()
    @ObservationIgnored private(set) var statusNoticeClearTask: Task<Void, Never>?
    private let statusNoticeLifetimeNanoseconds: UInt64
    private let statusNoticeSleep: @Sendable (Duration) async throws -> Void
    private let saveMessageClearDelayNanoseconds: UInt64
    private let saveMessageSleep: @Sendable (Duration) async throws -> Void
    private var pendingSaves = SettingsPendingSaves()
    private let saveMessageTimer: SaveMessageTimer

    var saveMessageClearTask: Task<Void, Never>? {
        saveMessageTimer.clearTask
    }

    init(
        core: CoreObjectProtocol,
        picker: any CredentialsFilePicking,
        session: ProviderSessionModel,
        statusNoticeLifetimeNanoseconds: UInt64 = SettingsDataBridge
            .defaultStatusNoticeLifetimeNanoseconds,
        statusNoticeSleep: @escaping @Sendable (Duration) async throws -> Void = { duration in
            try await Task.sleep(for: duration)
        },
        saveMessageClearDelayNanoseconds: UInt64 = SaveMessageTimer.defaultClearDelayNanoseconds,
        saveMessageSleep: @escaping @Sendable (Duration) async throws -> Void = { duration in
            try await Task.sleep(for: duration)
        }
    ) {
        self.core = core
        self.picker = picker
        self.session = session
        self.statusNoticeLifetimeNanoseconds = statusNoticeLifetimeNanoseconds
        self.statusNoticeSleep = statusNoticeSleep
        self.saveMessageClearDelayNanoseconds = saveMessageClearDelayNanoseconds
        self.saveMessageSleep = saveMessageSleep
        self.saveMessageTimer = SaveMessageTimer(
            clearDelayNanoseconds: saveMessageClearDelayNanoseconds,
            sleep: saveMessageSleep
        )
    }

    var descriptors: [ProviderDescriptorDto] { session.descriptors }
    var surfacedFailures: [FormattedError] { session.surfacedFailures }
    var isReadOnly: Bool { readOnlyNote != nil }
    var activeProviderId: String? { session.activeProviderId }

    func loadIfNeeded() async {
        guard !loading, !loaded else {
            return
        }
        loading = true
        loaded = true
        defer {
            loading = false
        }
        session.loadCatalog()
        do {
            let snapshot = try await core.settingsGet()
            app = snapshot.app
            providerSlices = snapshot.providers.sliceValues()
            pendingSaves.clear()
            if !session.bootstrapped {
                session.adoptSavedSessionState(from: snapshot)
            }
            await probeSecretPresence()
        } catch {
            recordFailure(formattedError(error))
        }
        syncReadOnlyNote()
    }

    func syncReadOnlyNote() {
        readOnlyNote = core.settingsWriteBlock()?.message
    }

    func recordNotice(title: String, description: String, isError: Bool) {
        if isError {
            raiseErrorNotice(title: title, message: description)
        } else {
            showStatusNotice("\(title). \(description)")
        }
    }

    func showStatusNotice(_ text: String) {
        statusNotice = text
        AccessibilityNotification.Announcement(text).post()
        statusNoticeClearTask?.cancel()
        let lifetime = Duration.nanoseconds(Int128(statusNoticeLifetimeNanoseconds))
        let sleep = statusNoticeSleep
        statusNoticeClearTask = Task { [weak self] in
            try? await sleep(lifetime)
            guard !Task.isCancelled else {
                return
            }
            guard let self, self.statusNotice == text else {
                return
            }
            self.statusNotice = nil
        }
    }

    func dismissAlert() {
        alertNotice = nil
    }

    func markStale() {
        loaded = false
    }

    func replaceApp(_ newApp: AppSettings) {
        app = newApp
    }

    func storeProviderSlice(providerId: String, slice: [String: ProviderValue]) {
        providerSlices[providerId] = slice
    }

    @discardableResult
    func saveAppKeys(_ keys: [AppSettingKey]) async -> SettingsSaveOutcome {
        let sentKeys = pendingSaves.mergedAppKeys(keys)
        let sentProviderIds = pendingSaves.providerIds
        return await save(
            app: AppSettingsPatch.keyed(from: app, keys: sentKeys),
            providers: providersPatch(for: sentProviderIds),
            sent: SettingsSaveItems(
                appKeys: sentKeys,
                providerIds: sentProviderIds
            )
        )
    }

    @discardableResult
    func saveProviderSlice(providerId: String) async -> SettingsSaveOutcome {
        guard providerSlices[providerId] != nil else {
            return .skipped
        }
        let sentProviderIds = pendingSaves.providerIds.union([providerId])
        return await save(
            app: pendingSaves.appKeys.isEmpty
                ? nil
                : AppSettingsPatch.keyed(from: app, keys: pendingSaves.appKeys),
            providers: providersPatch(for: sentProviderIds),
            sent: SettingsSaveItems(
                appKeys: pendingSaves.appKeys,
                providerIds: sentProviderIds
            )
        )
    }

    func setSecret(providerId: String, value: String) async {
        await writeChain.run {
            do {
                let response = try await self.core.secretsSet(request: SecretsSetRequest(
                    providerId: providerId,
                    secret: value
                ))
                if response.ephemeral {
                    self.vaultEphemeral[providerId] = true
                }
                self.session.settingsSaved(.secret(providerId), snapshot: nil)
            } catch {
                self.recordFailure(formattedError(error))
            }
        }
    }

    func resetSavedSettings() async -> SettingsResetResult {
        await writeChain.run {
            do {
                let snapshot = try await self.core.settingsReset()
                self.session.settingsSaved(.reset, snapshot: snapshot)
                return .applied
            } catch {
                return .refused(errorMessage(of: error))
            }
        }
    }

    func recordFailure(_ failure: FormattedError) {
        session.noteFailure(failure)
        raiseErrorNotice(title: Self.errorTitle, message: failure.detail)
    }

    private func raiseErrorNotice(title: String, message: String) {
        if var notice = alertNotice {
            notice.title = title
            notice.message = message
            alertNotice = notice
            return
        }
        alertPresentations += 1
        alertNotice = SettingsNotice(title: title, message: message)
    }

    private func probeSecretPresence() async {
        for descriptor in descriptors where !descriptor.secretFields.isEmpty {
            guard let result = try? await core.secretsTest(
                request: SecretsTestRequest(providerId: descriptor.id)
            ) else {
                continue
            }
            secretPresence[descriptor.id] = result.present
        }
    }

    private func providersPatch(
        for providerIds: Set<String>
    ) -> [String: ProviderSettingsPatch] {
        var patches: [String: ProviderSettingsPatch] = [:]
        for providerId in providerIds {
            if let slice = providerSlices[providerId] {
                patches[providerId] = ProviderSettingsPatch(values: slice)
            }
        }
        return patches
    }

    private func save(
        app: AppSettingsPatch?,
        providers: [String: ProviderSettingsPatch],
        sent: SettingsSaveItems
    ) async -> SettingsSaveOutcome {
        return await writeChain.run {
            self.saveMessage = nil
            do {
                let snapshot = try await self.core.settingsUpdate(patch: SettingsPatch(
                    app: app,
                    providers: providers
                ))
                self.pendingSaves.settle(sent: sent)
                if !self.pendingSaves.hasWaiting {
                    self.readOnlyNote = nil
                }
                self.saveMessage = "Saved"
                self.saveMessageTimer.scheduleClear(
                    message: "Saved",
                    currentMessage: { [weak self] in self?.saveMessage },
                    setMessage: { [weak self] message in self?.saveMessage = message }
                )
                self.reportSavedSettings(sent: sent, snapshot: snapshot)
                return .saved
            } catch {
                self.noteSettingsSaveFailure(error, sent: sent)
                return self.outcome(ofSaveFailure: error)
            }
        }
    }

    private func outcome(ofSaveFailure failure: Error) -> SettingsSaveOutcome {
        if case CoreError.SettingsReadOnly(let message)? = failure as? CoreError {
            return .readOnly(message: message)
        }
        return .refused(message: errorMessage(of: failure))
    }

    private func reportSavedSettings(
        sent: SettingsSaveItems,
        snapshot: SettingsSnapshot
    ) {
        if !sent.appKeys.isEmpty {
            session.settingsSaved(.app(Set(sent.appKeys)), snapshot: snapshot)
        }
        for providerId in sent.providerIds.sorted() {
            session.settingsSaved(.provider(providerId), snapshot: snapshot)
        }
    }

    private func noteSettingsSaveFailure(_ failure: Error, sent: SettingsSaveItems) {
        if case CoreError.SettingsReadOnly(let message)? = failure as? CoreError {
            readOnlyNote = message
            pendingSaves.retain(sent: sent)
        }
        saveMessage = "Error: \(errorMessage(of: failure))"
    }
}
