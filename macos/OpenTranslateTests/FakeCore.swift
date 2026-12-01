import Foundation

final class FakeCore: CoreObjectProtocol, @unchecked Sendable {
    private let lock = NSLock()

    let historyOps = FakeHistoryOps()
    let documentOps = FakeDocumentOps()
    let quickTranslate = QuickTranslateFakeRecorder()

    var descriptorsValue: [ProviderDescriptorDto] {
        get { withLock { descriptorsStorage } }
        set { withLock { descriptorsStorage = newValue } }
    }
    var snapshotValue: SettingsSnapshot {
        get { withLock { snapshotStorage } }
        set { withLock { snapshotStorage = newValue } }
    }
    var settingsGetError: CoreError? {
        get { withLock { settingsGetErrorStorage } }
        set { withLock { settingsGetErrorStorage = newValue } }
    }
    var settingsUpdateError: CoreError? {
        get { withLock { settingsUpdateErrorStorage } }
        set { withLock { settingsUpdateErrorStorage = newValue } }
    }
    var switchResponses: [String: ProviderSwitchResponse] {
        get { withLock { switchResponsesStorage } }
        set { withLock { switchResponsesStorage = newValue } }
    }
    var switchErrors: [String: CoreError] {
        get { withLock { switchErrorsStorage } }
        set { withLock { switchErrorsStorage = newValue } }
    }
    var translateResponder: ((TranslationInput) async -> Result<TranslationOutput?, CoreError>)? {
        get { withLock { translateResponderStorage } }
        set { withLock { translateResponderStorage = newValue } }
    }
    var settingsUpdateResponder:
        ((SettingsPatch) async throws -> SettingsSnapshot)? {
        get { withLock { settingsUpdateResponderStorage } }
        set { withLock { settingsUpdateResponderStorage = newValue } }
    }
    var historyError: CoreError? {
        get { withLock { historyErrorStorage } }
        set { withLock { historyErrorStorage = newValue } }
    }
    var switchCalls: [String] {
        get { withLock { switchCallsStorage } }
        set { withLock { switchCallsStorage = newValue } }
    }
    var translateCalls: [TranslationInput] {
        get { withLock { translateCallsStorage } }
        set { withLock { translateCallsStorage = newValue } }
    }
    var historyAdds: [HistoryAddRequest] {
        get { withLock { historyAddsStorage } }
        set { withLock { historyAddsStorage = newValue } }
    }
    var settingsPatches: [SettingsPatch] {
        get { withLock { settingsPatchesStorage } }
        set { withLock { settingsPatchesStorage = newValue } }
    }
    var translateCancelCount: Int {
        get { withLock { translateCancelCountStorage } }
        set { withLock { translateCancelCountStorage = newValue } }
    }
    var settingsResetError: CoreError? {
        get { withLock { settingsResetErrorStorage } }
        set { withLock { settingsResetErrorStorage = newValue } }
    }
    var secretsSetError: CoreError? {
        get { withLock { secretsSetErrorStorage } }
        set { withLock { secretsSetErrorStorage = newValue } }
    }
    var secretsSetResponse: SecretsSetResponse {
        get { withLock { secretsSetResponseStorage } }
        set { withLock { secretsSetResponseStorage = newValue } }
    }
    var secretsSetCalls: [SecretsSetRequest] {
        get { withLock { secretsSetCallsStorage } }
        set { withLock { secretsSetCallsStorage = newValue } }
    }
    var secretsTestError: CoreError? {
        get { withLock { secretsTestErrorStorage } }
        set { withLock { secretsTestErrorStorage = newValue } }
    }
    var secretsTestCalls: [String] {
        get { withLock { secretsTestCallsStorage } }
        set { withLock { secretsTestCallsStorage = newValue } }
    }
    var secretPresenceOverrides: [String: Bool] {
        get { withLock { secretPresenceOverridesStorage } }
        set { withLock { secretPresenceOverridesStorage = newValue } }
    }
    var pickFileResponder:
        ((String?, CredentialProfile?) -> Result<PickFileResponse, CoreError>)? {
        get { withLock { pickFileResponderStorage } }
        set { withLock { pickFileResponderStorage = newValue } }
    }
    var pickFileCalls: [String?] {
        get { withLock { pickFileCallsStorage } }
        set { withLock { pickFileCallsStorage = newValue } }
    }
    var pickFileProfiles: [CredentialProfile?] {
        get { withLock { pickFileProfilesStorage } }
        set { withLock { pickFileProfilesStorage = newValue } }
    }
    var settingsGetCalls: Int {
        get { withLock { settingsGetCallsStorage } }
        set { withLock { settingsGetCallsStorage = newValue } }
    }
    var settingsWriteBlockValue: SettingsWriteBlock? {
        get { withLock { settingsWriteBlockStorage } }
        set { withLock { settingsWriteBlockStorage = newValue } }
    }
    private(set) var settingsResetCalls: Int {
        get { withLock { settingsResetCallsStorage } }
        set { withLock { settingsResetCallsStorage = newValue } }
    }
    var settingsResetDelayNanoseconds: UInt64 {
        get { withLock { settingsResetDelayStorage } }
        set { withLock { settingsResetDelayStorage = newValue } }
    }
    var historyAddResponder: ((HistoryAddRequest) async -> Result<HistoryEntry?, CoreError>)? {
        get { withLock { historyAddResponderStorage } }
        set { withLock { historyAddResponderStorage = newValue } }
    }
    var switchDelayNanoseconds: UInt64 {
        get { withLock { switchDelayStorage } }
        set { withLock { switchDelayStorage = newValue } }
    }

    private var descriptorsStorage: [ProviderDescriptorDto] = []
    private var snapshotStorage = makeSnapshot()
    private var settingsGetErrorStorage: CoreError?
    private var settingsUpdateErrorStorage: CoreError?
    private var switchResponsesStorage: [String: ProviderSwitchResponse] = [:]
    private var switchErrorsStorage: [String: CoreError] = [:]
    private var translateResponderStorage:
        ((TranslationInput) async -> Result<TranslationOutput?, CoreError>)?
    private var settingsUpdateResponderStorage:
        ((SettingsPatch) async throws -> SettingsSnapshot)?
    private var historyErrorStorage: CoreError?
    private var switchCallsStorage: [String] = []
    private var translateCallsStorage: [TranslationInput] = []
    private var historyAddsStorage: [HistoryAddRequest] = []
    private var settingsPatchesStorage: [SettingsPatch] = []
    private var translateCancelCountStorage = 0
    private var settingsResetErrorStorage: CoreError?
    private var secretsSetErrorStorage: CoreError?
    private var secretsSetResponseStorage = SecretsSetResponse(stored: true, ephemeral: false)
    private var secretsSetCallsStorage: [SecretsSetRequest] = []
    private var secretsTestErrorStorage: CoreError?
    private var secretsTestCallsStorage: [String] = []
    private var secretPresenceOverridesStorage: [String: Bool] = [:]
    private var pickFileResponderStorage:
        ((String?, CredentialProfile?) -> Result<PickFileResponse, CoreError>)?
    private var pickFileCallsStorage: [String?] = []
    private var pickFileProfilesStorage: [CredentialProfile?] = []
    private var settingsGetCallsStorage = 0
    private var settingsWriteBlockStorage: SettingsWriteBlock?
    private var settingsResetCallsStorage = 0
    private var settingsResetDelayStorage: UInt64 = 0
    private var historyAddResponderStorage:
        ((HistoryAddRequest) async -> Result<HistoryEntry?, CoreError>)?
    private var switchDelayStorage: UInt64 = 0

    private func withLock<T>(_ body: () -> T) -> T {
        lock.lock()
        defer {
            lock.unlock()
        }
        return body()
    }

    func providersList() -> [ProviderDescriptorDto] {
        descriptorsValue
    }

    func settingsWriteBlock() -> SettingsWriteBlock? {
        settingsWriteBlockValue
    }

    func settingsGet() async throws -> SettingsSnapshot {
        withLock { settingsGetCallsStorage += 1 }
        if let settingsGetError {
            throw settingsGetError
        }
        return snapshotValue
    }

    func settingsUpdate(patch: SettingsPatch) async throws -> SettingsSnapshot {
        withLock { settingsPatchesStorage.append(patch) }
        if let settingsUpdateResponder {
            return try await settingsUpdateResponder(patch)
        }
        if let settingsUpdateError {
            throw settingsUpdateError
        }
        return snapshotValue
    }

    func providerSwitch(request: ProviderSwitchRequest) async throws -> ProviderSwitchResponse {
        withLock { switchCallsStorage.append(request.providerId) }
        let delay = switchDelayNanoseconds
        if delay > 0 {
            try? await Task.sleep(nanoseconds: delay)
        }
        if let error = switchErrors[request.providerId] {
            throw error
        }
        return switchResponses[request.providerId] ?? makeSwitchResponse()
    }

    func translate(input: TranslationInput) async throws -> TranslationOutput? {
        withLock { translateCallsStorage.append(input) }
        let responder = translateResponder
        if let responder {
            return try await responder(input).get()
        }
        return makeOutput(translatedText: "translation of \(input.text)")
    }

    func translateCancel() {
        withLock { translateCancelCountStorage += 1 }
    }

    func historyAdd(request: HistoryAddRequest) async throws -> HistoryEntry? {
        withLock { historyAddsStorage.append(request) }
        if let historyAddResponder {
            return try await historyAddResponder(request).get()
        }
        if let historyError {
            throw historyError
        }
        return HistoryEntry(
            id: "fake-id",
            sourceText: request.sourceText,
            translatedText: request.translatedText,
            sourceLanguageCode: request.sourceLanguageCode,
            targetLanguageCode: request.targetLanguageCode,
            provider: request.provider,
            createdAt: "2026-12-01T00:00:00.000Z"
        )
    }

    func detect(text: String) async throws -> LanguageDetectionResult {
        fatalError("unused by this lane")
    }

    func settingsReset() async throws -> SettingsSnapshot {
        withLock { settingsResetCallsStorage += 1 }
        let delay = settingsResetDelayNanoseconds
        if delay > 0 {
            try? await Task.sleep(nanoseconds: delay)
        }
        if let settingsResetError {
            throw settingsResetError
        }
        return snapshotValue
    }

    func pickCredentialsFile(
        filePath: String?,
        validate: CredentialProfile?
    ) async throws -> PickFileResponse {
        withLock {
            pickFileCallsStorage.append(filePath)
            pickFileProfilesStorage.append(validate)
        }
        if let pickFileResponder {
            return try pickFileResponder(filePath, validate).get()
        }
        return PickFileResponse(filePath: filePath, validation: nil)
    }

    func secretsSet(request: SecretsSetRequest) async throws -> SecretsSetResponse {
        withLock { secretsSetCallsStorage.append(request) }
        if let secretsSetError {
            throw secretsSetError
        }
        let present = !request.secret.isEmpty
        withLock { secretPresenceOverridesStorage[request.providerId] = present }
        return secretsSetResponse
    }

    func secretsTest(request: SecretsTestRequest) async throws -> SecretsTestResponse {
        withLock { secretsTestCallsStorage.append(request.providerId) }
        if let secretsTestError {
            throw secretsTestError
        }
        let present = secretPresenceOverrides[request.providerId] ?? false
        return SecretsTestResponse(present: present, lastUpdated: present ? "1" : nil)
    }

    func languageList(request: LanguageListRequest) async throws -> [Language] {
        fatalError("unused by this lane")
    }
}
