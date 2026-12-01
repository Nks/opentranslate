import Foundation

final class FakeCore: CoreObjectProtocol, @unchecked Sendable {
    private let lock = NSLock()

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

    private var descriptorsStorage: [ProviderDescriptorDto] = []
    private var snapshotStorage = makeSnapshot()
    private var settingsGetErrorStorage: CoreError?
    private var settingsUpdateErrorStorage: CoreError?
    private var switchResponsesStorage: [String: ProviderSwitchResponse] = [:]
    private var switchErrorsStorage: [String: CoreError] = [:]
    private var translateResponderStorage:
        ((TranslationInput) async -> Result<TranslationOutput?, CoreError>)?
    private var historyErrorStorage: CoreError?
    private var switchCallsStorage: [String] = []
    private var translateCallsStorage: [TranslationInput] = []
    private var historyAddsStorage: [HistoryAddRequest] = []
    private var settingsPatchesStorage: [SettingsPatch] = []
    private var translateCancelCountStorage = 0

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

    func settingsGet() async throws -> SettingsSnapshot {
        if let settingsGetError {
            throw settingsGetError
        }
        return snapshotValue
    }

    func settingsUpdate(patch: SettingsPatch) async throws -> SettingsSnapshot {
        withLock { settingsPatchesStorage.append(patch) }
        if let settingsUpdateError {
            throw settingsUpdateError
        }
        return snapshotValue
    }

    func providerSwitch(request: ProviderSwitchRequest) async throws -> ProviderSwitchResponse {
        withLock { switchCallsStorage.append(request.providerId) }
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
        fatalError("unused by this lane")
    }

    func pickCredentialsFile(
        filePath: String?,
        validate: CredentialProfile?
    ) async throws -> PickFileResponse {
        fatalError("unused by this lane")
    }

    func secretsSet(request: SecretsSetRequest) async throws -> SecretsSetResponse {
        fatalError("unused by this lane")
    }

    func secretsTest(request: SecretsTestRequest) async throws -> SecretsTestResponse {
        fatalError("unused by this lane")
    }

    func historyList(request: HistoryListRequest) async throws -> [HistoryEntry] {
        fatalError("unused by this lane")
    }

    func historySearch(request: HistorySearchRequest) async throws -> [HistoryEntry] {
        fatalError("unused by this lane")
    }

    func historyDelete(request: HistoryDeleteRequest) async throws {
        fatalError("unused by this lane")
    }

    func historyClear() async throws {
        fatalError("unused by this lane")
    }

    func historyToggle(request: HistoryToggleRequest) async throws {
        fatalError("unused by this lane")
    }

    func languageList(request: LanguageListRequest) async throws -> [Language] {
        fatalError("unused by this lane")
    }

    func documentStatus() async throws -> DocumentStatus {
        fatalError("unused by this lane")
    }

    func documentSelect(filePath: String) async throws -> DocumentPickResponse {
        fatalError("unused by this lane")
    }

    func documentDrop(filePath: String) async throws -> DocumentPickResponse {
        fatalError("unused by this lane")
    }

    func documentTranslate(
        request: DocumentTranslateRequest
    ) async throws -> DocumentTranslateResponse {
        fatalError("unused by this lane")
    }

    func documentRevealTarget() throws -> String {
        fatalError("unused by this lane")
    }
}
