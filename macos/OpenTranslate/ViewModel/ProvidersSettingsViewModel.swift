import Foundation
import Observation

@MainActor
@Observable
final class ProvidersSettingsViewModel {
    static let ephemeralVaultNote =
        "The key is kept only until you quit, because no system keychain was found."

    let bridge: SettingsDataBridge
    private(set) var testingProviderId: String?
    private(set) var testResults: [String: String] = [:]
    private(set) var fileFieldErrors: [String: String] = [:]
    private(set) var pickingForField: String?
    private(set) var secretValues: [String: String] = [:]

    init(bridge: SettingsDataBridge) {
        self.bridge = bridge
    }

    var descriptors: [ProviderDescriptorDto] { bridge.descriptors }
    var hasDescriptors: Bool { !bridge.descriptors.isEmpty }

    func slice(_ providerId: String) -> [String: Any] {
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
        SettingsSliceJSON.displayText(slice(providerId)[field.key])
    }

    func numberValue(providerId: String, field: ProviderSettingsField) -> Double? {
        (slice(providerId)[field.key] as? NSNumber)?.doubleValue
    }

    func booleanValue(providerId: String, field: ProviderSettingsField) -> Bool {
        SettingsSliceJSON.booleanValue(slice(providerId)[field.key])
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
        await applyField(providerId: providerId, key: field.key, value: .string(text))
    }

    func changeEnum(
        providerId: String,
        field: ProviderSettingsField,
        value: String
    ) async {
        await applyField(providerId: providerId, key: field.key, value: .string(value))
    }

    func changeBoolean(
        providerId: String,
        field: ProviderSettingsField,
        value: Bool
    ) async {
        await applyField(providerId: providerId, key: field.key, value: .bool(value))
    }

    func changeNumber(
        providerId: String,
        field: ProviderSettingsField,
        value: Double?
    ) async {
        await applyField(
            providerId: providerId,
            key: field.key,
            value: .number(value ?? 0)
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
            await applyField(providerId: providerId, key: field.key, value: .string(filePath))
        } catch {
            bridge.recordFailure(formattedError(error))
        }
    }

    func testConnection(providerId: String) async {
        testingProviderId = providerId
        testResults[providerId] = ""
        defer {
            testingProviderId = nil
        }
        do {
            let result = try await bridge.core.providerSwitch(
                request: ProviderSwitchRequest(providerId: providerId)
            )
            testResults[providerId] = result.error ??
                "OK \u{2014} \(result.languages.count) languages loaded"
        } catch {
            testResults[providerId] = errorParts(of: error).message
        }
    }

    func testResult(_ providerId: String) -> String? {
        guard let text = testResults[providerId], !text.isEmpty else {
            return nil
        }
        return text
    }

    func isTestResultGreen(_ text: String) -> Bool {
        text.hasPrefix("OK")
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
        return SettingsSliceJSON.dependsOnMatches(
            storedValue: slice(providerId)[dependency.key],
            dependency: dependency
        )
    }

    private func applyField(
        providerId: String,
        key: String,
        value: SettingsFieldValue
    ) async {
        var updated = slice(providerId)
        updated[key] = value.jsonObject
        bridge.storeProviderSlice(providerId: providerId, slice: updated)
        let postsChange = providerId == bridge.activeProviderId || key == "enabled"
        await bridge.saveProviderSlice(providerId: providerId, postsChange: postsChange)
        await bridge.reapplyActiveProviderIfNeeded(providerId: providerId)
    }

    private func formKey(_ providerId: String, _ fieldKey: String) -> String {
        providerId + "." + fieldKey
    }
}
