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
    private(set) var descriptors: [ProviderDescriptorDto] = []
    private(set) var app = SettingsSliceJSON.defaultAppSettings()
    private(set) var providerSlices: [String: [String: Any]] = [:]
    private(set) var secretPresence: [String: Bool] = [:]
    private(set) var vaultEphemeral: [String: Bool] = [:]
    private(set) var saveMessage: String?
    private(set) var readOnlyNote: String?
    private(set) var toasts: [AppToast] = []
    private(set) var surfacedFailures: [FormattedError] = []
    private(set) var loading = false

    let core: CoreObjectProtocol
    let picker: any CredentialsFilePicking
    private(set) var toastID = 0
    private var loaded = false

    init(core: CoreObjectProtocol, picker: any CredentialsFilePicking) {
        self.core = core
        self.picker = picker
    }

    var isReadOnly: Bool { readOnlyNote != nil }
    var activeProviderId: String? { app.activeProvider.providerId }

    func loadIfNeeded() async {
        guard !loading, !loaded else {
            return
        }
        loading = true
        loaded = true
        defer {
            loading = false
        }
        descriptors = core.providersList()
        do {
            let snapshot = try await core.settingsGet()
            app = snapshot.app
            providerSlices = SettingsSliceJSON.parseProviderSlices(from: snapshot.providers)
            await probeSecretPresence()
        } catch {
            recordFailure(formattedError(error))
        }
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

    func saveAppSlice(postsChange: Bool = false) async {
        await save(patch: SettingsPatch(
            app: SettingsSliceJSON.appSliceJSON(app),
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
        do {
            _ = try await core.providerSwitch(
                request: ProviderSwitchRequest(providerId: providerId)
            )
        } catch {
            recordFailure(formattedError(error))
        }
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
            recordFailure(formattedError(error))
        }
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

    func dismissToast(_ id: Int) {
        toasts.removeAll { toast in toast.id == id }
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
            _ = try await core.settingsUpdate(patch: patch)
            readOnlyNote = nil
            saveMessage = "Saved"
            scheduleSaveMessageClear()
            if postsChange {
                NotificationCenter.default.post(name: .opentranslateSettingsChanged, object: nil)
            }
        } catch {
            let parts = errorParts(of: error)
            if parts.appText.hasPrefix(SettingsDataBridge.writeBlockPrefix) {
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

    private static let writeBlockPrefix = "Settings can't be saved:"
}
