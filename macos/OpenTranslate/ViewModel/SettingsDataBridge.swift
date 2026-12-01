import Foundation
import Observation

extension Notification.Name {
    static let opentranslateSettingsChanged = Notification.Name(
        "opentranslate-settings-changed"
    )
}

struct SettingsSaveItems: Equatable {
    var appKeys: [AppSettingKey] = []
    var providerIds: Set<String> = []
}

@MainActor
@Observable
final class SettingsDataBridge: CloseBehaviorPersisting {
    private(set) var app = SettingsSliceJSON.defaultAppSettings()
    private(set) var providerSlices: [String: [String: Any]] = [:]
    private(set) var secretPresence: [String: Bool] = [:]
    private(set) var vaultEphemeral: [String: Bool] = [:]
    private(set) var saveMessage: String?
    private(set) var readOnlyNote: String?
    private(set) var loading = false

    let core: CoreObjectProtocol
    let picker: any CredentialsFilePicking
    let session: ProviderSessionModel
    private var loaded = false
    private var pendingAppKeys: [AppSettingKey] = []
    private var pendingProviderIds: Set<String> = []

    init(
        core: CoreObjectProtocol,
        picker: any CredentialsFilePicking,
        session: ProviderSessionModel
    ) {
        self.core = core
        self.picker = picker
        self.session = session
    }

    var descriptors: [ProviderDescriptorDto] { session.descriptors }
    var toasts: [AppToast] { session.toasts }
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
            clearPendingSaves()
            if !session.bootstrapped {
                session.adoptSavedSessionState(from: snapshot)
            }
            await probeSecretPresence()
        } catch {
            session.recordFailure(formattedError(error))
        }
        syncReadOnlyNote()
    }

    func syncReadOnlyNote() {
        if let block = core.settingsWriteBlock() {
            readOnlyNote = SettingsWriteNote.text(for: block)
        } else {
            readOnlyNote = nil
        }
    }

    func recordNotice(title: String, description: String, isError: Bool) {
        session.recordNotice(title: title, description: description, isError: isError)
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

    func saveAppKeys(_ keys: [AppSettingKey], postsChange: Bool = false) async {
        let sentKeys = mergedAppKeys(keys)
        let sentProviderIds = pendingProviderIds
        await save(patch: SettingsPatch(
            app: SettingsSliceJSON.appPatchJSON(app, keys: sentKeys),
            providers: providersPatchJSON(for: sentProviderIds)
        ), postsChange: postsChange, sent: SettingsSaveItems(
            appKeys: sentKeys,
            providerIds: sentProviderIds
        ))
    }

    func saveProviderSlice(providerId: String, postsChange: Bool = false) async {
        guard providerSlices[providerId] != nil else {
            return
        }
        let sentProviderIds = pendingProviderIds.union([providerId])
        await save(patch: SettingsPatch(
            app: pendingAppKeys.isEmpty
                ? nil
                : SettingsSliceJSON.appPatchJSON(app, keys: pendingAppKeys),
            providers: providersPatchJSON(for: sentProviderIds)
        ), postsChange: postsChange, sent: SettingsSaveItems(
            appKeys: pendingAppKeys,
            providerIds: sentProviderIds
        ))
    }

    func persistCloseBehavior(_ behavior: CloseBehavior) async {
        var updated = app
        updated.closeBehavior = behavior
        replaceApp(updated)
        await saveAppKeys([.closeBehavior], postsChange: false)
    }

    func reapplyActiveProviderIfNeeded(providerId: String) async {
        guard activeProviderId == providerId else {
            return
        }
        await session.switchProvider(providerId, surfaceFailureAsToast: true)
    }

    func setSecret(providerId: String, value: String) async {
        do {
            let response = try await core.secretsSet(request: SecretsSetRequest(
                providerId: providerId,
                secret: value
            ))
            if response.ephemeral {
                vaultEphemeral[providerId] = true
            }
        } catch {
            session.recordFailure(formattedError(error))
        }
    }

    func recordFailure(_ failure: FormattedError) {
        session.recordFailure(failure)
    }

    func dismissToast(_ id: Int) {
        session.dismissToast(id)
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

    private func mergedAppKeys(_ keys: [AppSettingKey]) -> [AppSettingKey] {
        var merged: [AppSettingKey] = []
        for key in keys + pendingAppKeys where !merged.contains(key) {
            merged.append(key)
        }
        return merged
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

    private func clearPendingSaves() {
        pendingAppKeys = []
        pendingProviderIds = []
    }

    private func settlePendingSaves(sent: SettingsSaveItems) {
        pendingAppKeys.removeAll { sentKey in
            sent.appKeys.contains(sentKey)
        }
        pendingProviderIds.subtract(sent.providerIds)
    }

    private func retainPendingSaves(sent: SettingsSaveItems) {
        for key in sent.appKeys where !pendingAppKeys.contains(key) {
            pendingAppKeys.append(key)
        }
        pendingProviderIds.formUnion(sent.providerIds)
    }

    private func save(
        patch: SettingsPatch,
        postsChange: Bool,
        sent: SettingsSaveItems
    ) async {
        saveMessage = nil
        do {
            let snapshot = try await core.settingsUpdate(patch: patch)
            settlePendingSaves(sent: sent)
            session.applyEnabledProviderIds(from: snapshot)
            readOnlyNote = nil
            saveMessage = "Saved"
            scheduleSaveMessageClear()
            if postsChange {
                NotificationCenter.default.post(name: .opentranslateSettingsChanged, object: nil)
            }
        } catch {
            let parts = errorParts(of: error)
            if SettingsWriteNote.isWriteBlock(parts.appText) {
                readOnlyNote = parts.message
                retainPendingSaves(sent: sent)
            }
            saveMessage = "Error: \(parts.message)"
        }
    }

    private func scheduleSaveMessageClear() {
        Task { [weak self] in
            try? await Task.sleep(nanoseconds: 2_000_000_000)
            self?.saveMessage = nil
        }
    }
}
