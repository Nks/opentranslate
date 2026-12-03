import Foundation

final class FakeProviderCheckRecorder: @unchecked Sendable {
    private let lock = NSLock()

    var calls: [String] {
        get { withLock { callsStorage } }
        set { withLock { callsStorage = newValue } }
    }
    var errors: [String: CoreError] {
        get { withLock { errorsStorage } }
        set { withLock { errorsStorage = newValue } }
    }
    var responses: [String: ProviderCheckResponse] {
        get { withLock { responsesStorage } }
        set { withLock { responsesStorage = newValue } }
    }

    private var callsStorage: [String] = []
    private var errorsStorage: [String: CoreError] = [:]
    private var responsesStorage: [String: ProviderCheckResponse] = [:]

    private func withLock<Result>(_ body: () throws -> Result) rethrows -> Result {
        lock.lock()
        defer {
            lock.unlock()
        }
        return try body()
    }

    func check(providerId: String) async throws -> ProviderCheckResponse {
        return try withLock {
            callsStorage.append(providerId)
            if let error = errorsStorage[providerId] {
                throw error
            }
            return responsesStorage[providerId] ?? makeProviderCheckResponse()
        }
    }
}

extension FakeCore {
    func providerCheck(providerId: String) async throws -> ProviderCheckResponse {
        try await providerChecks.check(providerId: providerId)
    }

    func detect(text: String) async throws -> LanguageDetectionResult {
        fatalError("unused by this lane")
    }

    func languageList(request: LanguageListRequest) async throws -> [Language] {
        fatalError("unused by this lane")
    }
}
