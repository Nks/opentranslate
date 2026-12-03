import Accessibility
import Foundation
import Observation

@MainActor
@Observable
final class SettingsDataBridge {
    static let errorTitle = "Error"
    static let defaultStatusNoticeLifetimeNanoseconds: UInt64 = 5_000_000_000

    private(set) var app = SettingsSliceJSON.defaultAppSettings()
    private(set) var providerSlices: [String: [String: Any]] = [:]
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
    private var pendingSaves = SettingsPendingSaves()

    init(
        core: CoreObjectProtocol,
        picker: any CredentialsFilePicking,
        session: ProviderSessionModel,
        statusNoticeLifetimeNanoseconds: UInt64 = SettingsDataBridge
            .defaultStatusNoticeLifetimeNanoseconds,
        statusNoticeSleep: @escaping @Sendable (Duration) async throws -> Void = { duration in
            try await Task.sleep(for: duration)
        }
    ) {
        self.core = core
        self.picker = picker
        self.session = session
        self.statusNoticeLifetimeNanoseconds = statusNoticeLifetimeNanoseconds
        self.statusNoticeSleep = statusNoticeSleep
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
            providerSlices = SettingsSliceJSON.parseProviderSlices(from: snapshot.providers)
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

    func storeProviderSlice(providerId: String, slice: [String: Any]) {
        providerSlices[providerId] = slice
    }

    func saveAppKeys(_ keys: [AppSettingKey]) async {
        let sentKeys = pendingSaves.mergedAppKeys(keys)
        let sentProviderIds = pendingSaves.providerIds
        await save(
            appJSON: SettingsSliceJSON.appPatchJSON(app, keys: sentKeys),
            providersJSON: providersPatchJSON(for: sentProviderIds),
            sent: SettingsSaveItems(
                appKeys: sentKeys,
                providerIds: sentProviderIds
            )
        )
    }

    func saveProviderSlice(providerId: String) async {
        guard providerSlices[providerId] != nil else {
            return
        }
        let sentProviderIds = pendingSaves.providerIds.union([providerId])
        await save(
            appJSON: pendingSaves.appKeys.isEmpty
                ? nil
                : SettingsSliceJSON.appPatchJSON(app, keys: pendingSaves.appKeys),
            providersJSON: providersPatchJSON(for: sentProviderIds),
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
                return .refused(errorParts(of: error).message)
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

    private func providersPatchJSON(for providerIds: Set<String>) -> String? {
        var slices: [String: [String: Any]] = [:]
        for providerId in providerIds {
            if let slice = providerSlices[providerId] {
                slices[providerId] = slice
            }
        }
        guard !slices.isEmpty else {
            return nil
        }
        return SettingsSliceJSON.providersPatchJSON(for: slices)
    }

    private func save(
        appJSON: String?,
        providersJSON: String?,
        sent: SettingsSaveItems
    ) async {
        saveMessage = nil
        await writeChain.run {
            do {
                let snapshot = try await self.core.settingsUpdate(patch: SettingsPatch(
                    app: appJSON,
                    providers: providersJSON
                ))
                self.pendingSaves.settle(sent: sent)
                if !self.pendingSaves.hasWaiting {
                    self.readOnlyNote = nil
                }
                self.saveMessage = "Saved"
                self.scheduleSaveMessageClear()
                self.reportSavedSettings(sent: sent, snapshot: snapshot)
            } catch {
                self.noteSettingsSaveFailure(error, sent: sent)
            }
        }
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
        let parts = errorParts(of: failure)
        if SettingsWriteNote.isWriteBlock(parts.appText) {
            readOnlyNote = parts.message
            pendingSaves.retain(sent: sent)
        }
        saveMessage = "Error: \(parts.message)"
    }

    private func scheduleSaveMessageClear() {
        Task { [weak self] in
            try? await Task.sleep(nanoseconds: 2_000_000_000)
            self?.saveMessage = nil
        }
    }
}
