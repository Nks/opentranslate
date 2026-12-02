import Foundation

func makeHistoryEntry(
    id: String = "entry-1",
    sourceText: String = "Hello",
    translatedText: String = "Hola",
    sourceLanguageCode: String = "en",
    targetLanguageCode: String = "es",
    provider: String = "libretranslate",
    createdAt: String = "2026-12-01T00:00:00.000Z"
) -> HistoryEntry {
    HistoryEntry(
        id: id,
        sourceText: sourceText,
        translatedText: translatedText,
        sourceLanguageCode: sourceLanguageCode,
        targetLanguageCode: targetLanguageCode,
        provider: provider,
        createdAt: createdAt
    )
}

func sampleProviderDisplayName(id: String) -> String {
    switch id {
    case "libretranslate":
        return "LibreTranslate"
    case "google":
        return "Google Cloud Translation"
    default:
        return id.capitalized
    }
}

func makeDocumentStatus(
    supported: Bool = true,
    formats: [String] = [],
    message: String = "Document translation available"
) -> DocumentStatus {
    DocumentStatus(supported: supported, formats: formats, message: message)
}

func makeDocumentPick(path: String) -> DocumentPickResponse {
    let url = URL(fileURLWithPath: path)
    let rawExtension = url.pathExtension
    return DocumentPickResponse(
        filePath: path,
        fileName: url.lastPathComponent,
        extension: rawExtension.isEmpty ? "" : ".\(rawExtension.lowercased())"
    )
}

final class StubDocumentPanel: DocumentPicking, @unchecked Sendable {
    private let lock = NSLock()

    var path: String? {
        get { withLock { pathStorage } }
        set { withLock { pathStorage = newValue } }
    }
    var formatsSeen: [[String]] {
        get { withLock { formatsSeenStorage } }
        set { withLock { formatsSeenStorage = newValue } }
    }

    private var pathStorage: String?
    private var formatsSeenStorage: [[String]] = []

    init(path: String?) {
        pathStorage = path
    }

    private func withLock<Result>(_ body: () throws -> Result) rethrows -> Result {
        lock.lock()
        defer {
            lock.unlock()
        }
        return try body()
    }

    @MainActor
    func pickDocumentPath(formats: [String]) -> String? {
        formatsSeen.append(formats)
        return path
    }
}

final class StubRevealer: DocumentRevealing, @unchecked Sendable {
    private let lock = NSLock()

    var revealedPaths: [String] {
        get { withLock { revealedPathsStorage } }
        set { withLock { revealedPathsStorage = newValue } }
    }

    private var revealedPathsStorage: [String] = []

    private func withLock<Result>(_ body: () throws -> Result) rethrows -> Result {
        lock.lock()
        defer {
            lock.unlock()
        }
        return try body()
    }

    @MainActor
    func reveal(path: String) {
        revealedPaths.append(path)
    }
}

func makeUnsupportedDocumentTypeError(message: String) -> CoreError {
    CoreError.UnsupportedDocumentType(ErrorParts(
        name: "AppError",
        message: message,
        appText: message,
        detail: nil
    ))
}

@MainActor
func makeDocumentSetup(
    providers: [String] = ["libretranslate"],
    savedSource: SourceLanguageSelection = .auto,
    savedTarget: String? = nil,
    languages: [Language] = [makeLanguage(code: "en"), makeLanguage(code: "es")],
    status: DocumentStatus = makeDocumentStatus(),
    panelPath: String? = nil
) async -> (DocumentsViewModel, FakeCore, StubDocumentPanel, StubRevealer) {
    let core = FakeCore()
    core.descriptorsValue = providers.map { id in
        makeDescriptor(id: id, displayName: sampleProviderDisplayName(id: id))
    }
    var enabled: [String: Bool] = [:]
    for id in providers {
        enabled[id] = true
    }
    core.snapshotValue = makeSnapshot(
        enabled: enabled,
        active: makeSelection(
            providerId: providers.first,
            source: savedSource,
            target: savedTarget
        )
    )
    for id in providers {
        core.switchResponses[id] = makeSwitchResponse(languages: languages)
    }
    core.documentOps.statusValue = status
    let session = ProviderSessionModel(core: core)
    let panel = StubDocumentPanel(path: panelPath)
    let revealer = StubRevealer()
    let viewModel = DocumentsViewModel(session: session, picker: panel, revealer: revealer)
    await session.bootstrap()
    await viewModel.onAppear()
    return (viewModel, core, panel, revealer)
}
