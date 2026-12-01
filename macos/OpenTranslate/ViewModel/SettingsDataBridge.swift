import Foundation
import Observation

extension Notification.Name {
    static let opentranslateSettingsChanged = Notification.Name(
        "opentranslate-settings-changed"
    )
}

@MainActor
@Observable
final class SettingsDataBridge {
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
        await save(patch: SettingsPatch(
            app: SettingsSliceJSON.appPatchJSON(app, keys: keys),
            providers: nil
        ), postsChange: postsChange)
    }

    func saveProviderSlice(providerId: String, postsChange: Bool = false) async {
        guard let slice = providerSlices[providerId] else {
            return
        }
        await save(patch: SettingsPatch(
            app: nil,
            providers: SettingsSliceJSON.providersPatchJSON(
                providerId: providerId,
                slice: slice
            )
        ), postsChange: postsChange)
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

    private func save(patch: SettingsPatch, postsChange: Bool) async {
        saveMessage = nil
        do {
            let snapshot = try await core.settingsUpdate(patch: patch)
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
