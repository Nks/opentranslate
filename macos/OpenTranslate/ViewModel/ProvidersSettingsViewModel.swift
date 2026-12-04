import Foundation
import Observation

struct ProviderTestOutcome: Equatable {
    let text: String
    let succeeded: Bool
}

@MainActor
@Observable
final class ProvidersSettingsViewModel {
    static let ephemeralVaultNote =
        "The key is kept only until you quit, because no system keychain was found."
    static let numberFieldRange: ClosedRange<UInt32> = 1...UInt32.max

    let bridge: SettingsDataBridge
    private(set) var testingProviderId: String?
    private(set) var testOutcomes: [String: ProviderTestOutcome] = [:]
    private(set) var fileFieldErrors: [String: String] = [:]
    private(set) var pickingForField: String?
    private(set) var secretValues: [String: String] = [:]
    private struct PendingNumberEdit {
        let providerId: String
        let fieldKey: String
        var value: UInt32?
    }

    private var numberDrafts: [String: PendingNumberEdit] = [:]

    init(bridge: SettingsDataBridge) {
        self.bridge = bridge
    }

    var descriptors: [ProviderDescriptorDto] { bridge.descriptors }
    var hasDescriptors: Bool { !bridge.descriptors.isEmpty }

    func slice(_ providerId: String) -> [String: ProviderValue] {
        bridge.providerSlices[providerId] ?? [:]
    }

    func visibleFields(
        _ descriptor: ProviderDescriptorDto,
        group: ProviderFieldGroup
    ) -> [ProviderSettingsField] {
        descriptor.settingsFields.filter { field in
            field.group == group && isFieldVisible(field, providerId: descriptor.id)
        }
    }

    func displayText(providerId: String, field: ProviderSettingsField) -> String {
        slice(providerId)[field.key]?.displayText ?? ""
    }

    func numberValue(providerId: String, field: ProviderSettingsField) -> UInt32? {
        slice(providerId)[field.key]?.numberValue
    }

    func displayedNumberValue(providerId: String, field: ProviderSettingsField) -> UInt32? {
        let key = formKey(providerId, field.key)
        guard let draft = numberDrafts[key] else {
            return numberValue(providerId: providerId, field: field)
        }
        return draft.value
    }

    func beginNumberEdit(providerId: String, field: ProviderSettingsField, value: UInt32?) {
        let key = formKey(providerId, field.key)
        if numberDrafts[key] == nil, value == numberValue(providerId: providerId, field: field) {
            return
        }
        numberDrafts[key] = PendingNumberEdit(
            providerId: providerId,
            fieldKey: field.key,
            value: value
        )
    }

    func commitNumberEdit(providerId: String, field: ProviderSettingsField) async {
        await commitPendingNumberEdit(at: formKey(providerId, field.key))
    }

    func commitPendingNumberEdits() async {
        for key in numberDrafts.keys.sorted() {
            await commitPendingNumberEdit(at: key)
        }
    }

    private func commitPendingNumberEdit(at key: String) async {
        guard let pending = numberDrafts[key] else {
            return
        }
        let storedValue = slice(pending.providerId)[pending.fieldKey]?.numberValue
        guard let draft = pending.value, draft != storedValue else {
            numberDrafts[key] = nil
            return
        }
        let storedSlice = slice(pending.providerId)
        let outcome = await applyField(
            providerId: pending.providerId,
            key: pending.fieldKey,
            value: .number(value: draft)
        )
        if case .refused = outcome {
            bridge.storeProviderSlice(providerId: pending.providerId, slice: storedSlice)
        }
        numberDrafts[key] = nil
    }

    func booleanValue(providerId: String, field: ProviderSettingsField) -> Bool {
        slice(providerId)[field.key]?.booleanValue ?? false
    }

    func clearTypedSecrets() {
        secretValues = [:]
    }

    func reload() async {
        await bridge.loadIfNeeded()
        clearTypedSecrets()
    }

    func fileError(providerId: String, field: ProviderSettingsField) -> String? {
        fileFieldErrors[formKey(providerId, field.key)]
    }

    func isPicking(field: ProviderSettingsField, providerId: String) -> Bool {
        pickingForField == formKey(providerId, field.key)
    }

    func changeText(providerId: String, field: ProviderSettingsField, text: String) async {
        await applyField(providerId: providerId, key: field.key, value: .text(text: text))
    }

    func changeEnum(
        providerId: String,
        field: ProviderSettingsField,
        value: String
    ) async {
        await applyField(providerId: providerId, key: field.key, value: .text(text: value))
    }

    func changeBoolean(
        providerId: String,
        field: ProviderSettingsField,
        value: Bool
    ) async {
        await applyField(providerId: providerId, key: field.key, value: .boolean(value: value))
    }

    func changeNumber(
        providerId: String,
        field: ProviderSettingsField,
        value: UInt32
    ) async {
        numberDrafts[formKey(providerId, field.key)] = nil
        await applyField(
            providerId: providerId,
            key: field.key,
            value: .number(value: value)
        )
    }

    func browse(providerId: String, field: ProviderSettingsField) async {
        guard pickingForField == nil else {
            return
        }
        pickingForField = formKey(providerId, field.key)
        defer {
            pickingForField = nil
        }
        guard let pickedPath = bridge.picker.pickJSONPath() else {
            return
        }
        do {
            let response = try await bridge.core.pickCredentialsFile(
                filePath: pickedPath,
                validate: field.validate
            )
            guard let filePath = response.filePath else {
                return
            }
            if let validation = response.validation, !validation.ok {
                fileFieldErrors[formKey(providerId, field.key)] =
                    validation.error ?? "File validation failed."
                return
            }
            fileFieldErrors[formKey(providerId, field.key)] = nil
            await applyField(providerId: providerId, key: field.key, value: .text(text: filePath))
        } catch {
            bridge.recordFailure(formattedError(error))
        }
    }

    func testConnection(providerId: String) async {
        testingProviderId = providerId
        testOutcomes[providerId] = nil
        defer {
            testingProviderId = nil
        }
        do {
            let result = try await bridge.core.providerCheck(providerId: providerId)
            if let responseError = result.error {
                testOutcomes[providerId] = ProviderTestOutcome(
                    text: responseError,
                    succeeded: false
                )
            } else {
                testOutcomes[providerId] = ProviderTestOutcome(
                    text: "OK \u{2014} \(result.languageCount) languages loaded",
                    succeeded: true
                )
            }
        } catch {
            testOutcomes[providerId] = ProviderTestOutcome(
                text: errorMessage(of: error),
                succeeded: false
            )
        }
    }

    func testResult(_ providerId: String) -> String? {
        guard let outcome = testOutcomes[providerId], !outcome.text.isEmpty else {
            return nil
        }
        return outcome.text
    }

    func isTestResultGreen(providerId: String) -> Bool {
        guard let outcome = testOutcomes[providerId] else {
            return false
        }
        return outcome.succeeded
    }

    func isTesting(providerId: String) -> Bool {
        testingProviderId == providerId
    }

    func secretText(providerId: String, field: ProviderSecretField) -> String {
        secretValues[formKey(providerId, field.key)] ?? ""
    }

    func changeSecret(
        providerId: String,
        field: ProviderSecretField,
        text: String
    ) async {
        secretValues[formKey(providerId, field.key)] = text
        await bridge.setSecret(providerId: providerId, value: text)
    }

    func secretStored(_ descriptor: ProviderDescriptorDto) -> Bool {
        !descriptor.secretFields.isEmpty && bridge.secretPresence[descriptor.id] == true
    }

    func vaultNoteVisible(providerId: String) -> Bool {
        bridge.vaultEphemeral[providerId] == true
    }

    private func isFieldVisible(
        _ field: ProviderSettingsField,
        providerId: String
    ) -> Bool {
        guard let dependency = field.dependsOn else {
            return true
        }
        return slice(providerId)[dependency.key] == dependency.equals
    }

    @discardableResult
    private func applyField(
        providerId: String,
        key: String,
        value: ProviderValue
    ) async -> SettingsSaveOutcome {
        var updated = slice(providerId)
        updated[key] = value
        bridge.storeProviderSlice(providerId: providerId, slice: updated)
        return await bridge.saveProviderSlice(providerId: providerId)
    }

    private func formKey(_ providerId: String, _ fieldKey: String) -> String {
        providerId + "." + fieldKey
    }
}
