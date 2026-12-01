import Foundation

final class FakeHistoryOps: @unchecked Sendable {
    private let lock = NSLock()

    private var entriesStorage: [HistoryEntry] = []
    private var listErrorStorage: CoreError?
    private var searchErrorStorage: CoreError?
    private var deleteErrorStorage: CoreError?
    private var clearErrorStorage: CoreError?
    private var toggleErrorStorage: CoreError?
    private var listCallsStorage: [HistoryListRequest] = []
    private var searchCallsStorage: [HistorySearchRequest] = []
    private var deleteCallsStorage: [String] = []
    private var clearCallsStorage = 0
    private var toggleCallsStorage: [Bool] = []

    var entries: [HistoryEntry] {
        get { withLock { entriesStorage } }
        set { withLock { entriesStorage = newValue } }
    }
    var listError: CoreError? {
        get { withLock { listErrorStorage } }
        set { withLock { listErrorStorage = newValue } }
    }
    var searchError: CoreError? {
        get { withLock { searchErrorStorage } }
        set { withLock { searchErrorStorage = newValue } }
    }
    var deleteError: CoreError? {
        get { withLock { deleteErrorStorage } }
        set { withLock { deleteErrorStorage = newValue } }
    }
    var clearError: CoreError? {
        get { withLock { clearErrorStorage } }
        set { withLock { clearErrorStorage = newValue } }
    }
    var toggleError: CoreError? {
        get { withLock { toggleErrorStorage } }
        set { withLock { toggleErrorStorage = newValue } }
    }
    var listCalls: [HistoryListRequest] {
        get { withLock { listCallsStorage } }
        set { withLock { listCallsStorage = newValue } }
    }
    var searchCalls: [HistorySearchRequest] {
        get { withLock { searchCallsStorage } }
        set { withLock { searchCallsStorage = newValue } }
    }
    var deleteCalls: [String] {
        get { withLock { deleteCallsStorage } }
        set { withLock { deleteCallsStorage = newValue } }
    }
    var clearCalls: Int {
        get { withLock { clearCallsStorage } }
        set { withLock { clearCallsStorage = newValue } }
    }
    var toggleCalls: [Bool] {
        get { withLock { toggleCallsStorage } }
        set { withLock { toggleCallsStorage = newValue } }
    }

    private func withLock<Result>(_ body: () throws -> Result) rethrows -> Result {
        lock.lock()
        defer {
            lock.unlock()
        }
        return try body()
    }

    func list(request: HistoryListRequest) throws -> [HistoryEntry] {
        return try withLock {
            listCallsStorage.append(request)
            if let listErrorStorage {
                throw listErrorStorage
            }
            return entriesStorage
        }
    }

    func search(request: HistorySearchRequest) throws -> [HistoryEntry] {
        return try withLock {
            searchCallsStorage.append(request)
            if let searchErrorStorage {
                throw searchErrorStorage
            }
            let needle = request.query.lowercased()
            return entriesStorage.filter { entry in
                entry.sourceText.lowercased().contains(needle)
                    || entry.translatedText.lowercased().contains(needle)
            }
        }
    }

    func delete(request: HistoryDeleteRequest) throws {
        try withLock {
            deleteCallsStorage.append(request.id)
            if let deleteErrorStorage {
                throw deleteErrorStorage
            }
            entriesStorage.removeAll { entry in entry.id == request.id }
        }
    }

    func clear() throws {
        try withLock {
            clearCallsStorage += 1
            if let clearErrorStorage {
                throw clearErrorStorage
            }
            entriesStorage = []
        }
    }

    func toggle(request: HistoryToggleRequest) throws {
        try withLock {
            toggleCallsStorage.append(request.enabled)
            if let toggleErrorStorage {
                throw toggleErrorStorage
            }
        }
    }
}

final class FakeDocumentOps: @unchecked Sendable {
    private let lock = NSLock()

    private var statusValueStorage = makeDocumentStatus(
        supported: false,
        message: "No provider selected"
    )
    private var statusErrorStorage: CoreError?
    private var statusCallsStorage = 0
    private var selectResponderStorage: ((String) -> Result<DocumentPickResponse, CoreError>)?
    private var dropResponderStorage: ((String) -> Result<DocumentPickResponse, CoreError>)?
    private var selectCallsStorage: [String] = []
    private var dropCallsStorage: [String] = []
    private var translateResponderStorage:
        ((DocumentTranslateRequest) async -> Result<DocumentTranslateResponse, CoreError>)?
    private var translateCallsStorage: [DocumentTranslateRequest] = []
    private var revealValueStorage: String?
    private var revealErrorStorage: CoreError?
    private var revealCallsStorage = 0

    var statusValue: DocumentStatus {
        get { withLock { statusValueStorage } }
        set { withLock { statusValueStorage = newValue } }
    }
    var statusError: CoreError? {
        get { withLock { statusErrorStorage } }
        set { withLock { statusErrorStorage = newValue } }
    }
    var statusCalls: Int {
        get { withLock { statusCallsStorage } }
        set { withLock { statusCallsStorage = newValue } }
    }
    var selectResponder: ((String) -> Result<DocumentPickResponse, CoreError>)? {
        get { withLock { selectResponderStorage } }
        set { withLock { selectResponderStorage = newValue } }
    }
    var dropResponder: ((String) -> Result<DocumentPickResponse, CoreError>)? {
        get { withLock { dropResponderStorage } }
        set { withLock { dropResponderStorage = newValue } }
    }
    var selectCalls: [String] {
        get { withLock { selectCallsStorage } }
        set { withLock { selectCallsStorage = newValue } }
    }
    var dropCalls: [String] {
        get { withLock { dropCallsStorage } }
        set { withLock { dropCallsStorage = newValue } }
    }
    var translateResponder:
        ((DocumentTranslateRequest) async -> Result<DocumentTranslateResponse, CoreError>)? {
        get { withLock { translateResponderStorage } }
        set { withLock { translateResponderStorage = newValue } }
    }
    var translateCalls: [DocumentTranslateRequest] {
        get { withLock { translateCallsStorage } }
        set { withLock { translateCallsStorage = newValue } }
    }
    var revealValue: String? {
        get { withLock { revealValueStorage } }
        set { withLock { revealValueStorage = newValue } }
    }
    var revealError: CoreError? {
        get { withLock { revealErrorStorage } }
        set { withLock { revealErrorStorage = newValue } }
    }
    var revealCalls: Int {
        get { withLock { revealCallsStorage } }
        set { withLock { revealCallsStorage = newValue } }
    }

    private func withLock<Result>(_ body: () throws -> Result) rethrows -> Result {
        lock.lock()
        defer {
            lock.unlock()
        }
        return try body()
    }

    func status() async throws -> DocumentStatus {
        withLock { statusCallsStorage += 1 }
        if let statusError {
            throw statusError
        }
        return statusValue
    }

    func select(filePath: String) async throws -> DocumentPickResponse {
        withLock { selectCallsStorage.append(filePath) }
        if let selectResponder {
            return try selectResponder(filePath).get()
        }
        return makeDocumentPick(path: filePath)
    }

    func drop(filePath: String) async throws -> DocumentPickResponse {
        withLock { dropCallsStorage.append(filePath) }
        if let dropResponder {
            return try dropResponder(filePath).get()
        }
        return makeDocumentPick(path: filePath)
    }

    func translate(
        request: DocumentTranslateRequest
    ) async throws -> DocumentTranslateResponse {
        withLock { translateCallsStorage.append(request) }
        if let translateResponder {
            return try await translateResponder(request).get()
        }
        return DocumentTranslateResponse(
            outputPath: "/tmp/\(URL(fileURLWithPath: request.filePath).lastPathComponent).translated",
            provider: "fake"
        )
    }

    func revealTarget() throws -> String {
        withLock { revealCallsStorage += 1 }
        if let revealError {
            throw revealError
        }
        if let revealValue {
            return revealValue
        }
        return "/tmp/translated-output.txt"
    }
}

extension FakeCore {
    func historyList(request: HistoryListRequest) async throws -> [HistoryEntry] {
        try historyOps.list(request: request)
    }

    func historySearch(request: HistorySearchRequest) async throws -> [HistoryEntry] {
        try historyOps.search(request: request)
    }

    func historyDelete(request: HistoryDeleteRequest) async throws {
        try historyOps.delete(request: request)
    }

    func historyClear() async throws {
        try historyOps.clear()
    }

    func historyToggle(request: HistoryToggleRequest) async throws {
        try historyOps.toggle(request: request)
    }

    func documentStatus() async throws -> DocumentStatus {
        try await documentOps.status()
    }

    func documentSelect(filePath: String) async throws -> DocumentPickResponse {
        try await documentOps.select(filePath: filePath)
    }

    func documentDrop(filePath: String) async throws -> DocumentPickResponse {
        try await documentOps.drop(filePath: filePath)
    }

    func documentTranslate(
        request: DocumentTranslateRequest
    ) async throws -> DocumentTranslateResponse {
        try await documentOps.translate(request: request)
    }

    func documentRevealTarget() throws -> String {
        try documentOps.revealTarget()
    }
}
