import XCTest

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
    core.descriptorsValue = providers.map { id in makeDescriptor(id: id) }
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

@MainActor
final class DocumentsViewModelTests: XCTestCase {
    func testWindowReappearReprobesSupportWithoutRebootstrapping() async {
        let (viewModel, core, _, _) = await makeDocumentSetup()
        XCTAssertEqual(core.switchCalls, ["libretranslate"])
        XCTAssertEqual(core.documentOps.statusCalls, 1)
        await viewModel.onAppear()
        XCTAssertEqual(core.switchCalls, ["libretranslate"])
        XCTAssertEqual(core.documentOps.statusCalls, 2)
    }

    func testBootWithoutProvidersStillChecksStatus() async {
        let (viewModel, core, _, _) = await makeDocumentSetup(providers: [])
        XCTAssertFalse(viewModel.session.hasConfiguredProvider)
        XCTAssertEqual(core.documentOps.statusCalls, 1)
        XCTAssertEqual(viewModel.statusMessage, "Document translation available")
    }

    func testBootSwitchesActiveProviderThenChecksStatusOnce() async {
        let (viewModel, core, _, _) = await makeDocumentSetup()
        XCTAssertEqual(core.switchCalls, ["libretranslate"])
        XCTAssertEqual(core.documentOps.statusCalls, 1)
        XCTAssertTrue(viewModel.supported)
        XCTAssertEqual(viewModel.statusMessage, "Document translation available")
    }

    func testUnknownStatusFailureShowsUnableAndToast() async {
        let core = FakeCore()
        core.documentOps.statusError = CoreError.Unknown(ErrorParts(
            name: "Error",
            message: "document: boom",
            appText: "document: boom",
            detail: nil
        ))
        let viewModel = DocumentsViewModel(
            session: ProviderSessionModel(core: core),
            picker: StubDocumentPanel(path: nil),
            revealer: StubRevealer()
        )
        await viewModel.checkSupport()
        XCTAssertEqual(viewModel.statusMessage, "Unable to check document support")
        XCTAssertEqual(viewModel.toasts.count, 1)
        XCTAssertFalse(viewModel.supported)
    }

    func testKnownStatusFailureShowsFriendlyShort() async {
        let core = FakeCore()
        core.documentOps.statusError = makeCoreError(
            message: "libretranslate: http 429 \u{2014} Too Many Requests"
        )
        let viewModel = DocumentsViewModel(
            session: ProviderSessionModel(core: core),
            picker: StubDocumentPanel(path: nil),
            revealer: StubRevealer()
        )
        await viewModel.checkSupport()
        XCTAssertEqual(
            viewModel.statusMessage,
            "Provider rate-limited the request. Wait a moment and retry. Too Many Requests"
        )
        XCTAssertEqual(viewModel.toasts.count, 1)
    }

    func testProviderSwitchResetsSelectionResultAndRechecks() async {
        let (viewModel, core, _, _) = await makeDocumentSetup(
            providers: ["a", "b"],
            status: makeDocumentStatus(formats: [".pdf"]),
            panelPath: "/tmp/report.pdf"
        )
        await viewModel.pickDocument()
        XCTAssertEqual(viewModel.fileName, "report.pdf")
        let statusCallsBefore = core.documentOps.statusCalls

        await viewModel.switchProvider("b")
        XCTAssertNil(viewModel.filePath)
        XCTAssertNil(viewModel.outputPath)
        XCTAssertNil(viewModel.error)
        XCTAssertEqual(core.documentOps.statusCalls, statusCallsBefore + 1)
        XCTAssertEqual(viewModel.statusMessage, "Document translation available")
    }

    func testPickAsksPanelWithStatusFormatsAndRegistersSelection() async {
        let (viewModel, core, panel, _) = await makeDocumentSetup(
            status: makeDocumentStatus(formats: [".pdf", ".docx"]),
            panelPath: "/tmp/report.pdf"
        )
        let statusCallsBefore = core.documentOps.statusCalls
        await viewModel.pickDocument()
        XCTAssertEqual(panel.formatsSeen.last, [".pdf", ".docx"])
        XCTAssertEqual(core.documentOps.statusCalls, statusCallsBefore + 1)
        XCTAssertEqual(core.documentOps.selectCalls, ["/tmp/report.pdf"])
        XCTAssertEqual(viewModel.fileName, "report.pdf")
        XCTAssertEqual(viewModel.fileExtension, ".pdf")
        XCTAssertNil(viewModel.blockedReason)
        XCTAssertTrue(viewModel.canTranslateDocument)
    }

    func testPickCancelKeepsPreviousSelection() async {
        let (viewModel, core, panel, _) = await makeDocumentSetup(
            status: makeDocumentStatus(formats: [".pdf"]),
            panelPath: "/tmp/a.pdf"
        )
        await viewModel.pickDocument()
        panel.path = nil
        await viewModel.pickDocument()
        XCTAssertEqual(core.documentOps.selectCalls, ["/tmp/a.pdf"])
        XCTAssertEqual(viewModel.fileName, "a.pdf")
    }

    func testPickRejectionSurfacesFormattedError() async {
        let (viewModel, core, _, _) = await makeDocumentSetup(panelPath: "/tmp/x.png")
        core.documentOps.selectResponder = { _ in
            .failure(makeUnsupportedDocumentTypeError(
                message: "document: unsupported file type \".png\" - Supported formats: .pdf"
            ))
        }
        await viewModel.pickDocument()
        XCTAssertNil(viewModel.selection)
        XCTAssertEqual(
            viewModel.error?.short,
            "This file type is not supported for translation."
        )
        XCTAssertEqual(viewModel.error?.category, "unsupported_document_type")
    }

    func testTargetLabelPrefersNameThenCode() async {
        let (viewModel, _, _, _) = await makeDocumentSetup(
            savedTarget: "es",
            languages: [makeLanguage(code: "es", name: "Spanish")]
        )
        XCTAssertEqual(viewModel.targetLabel, "Spanish")
        viewModel.session.targetLanguage = "zz"
        XCTAssertEqual(viewModel.targetLabel, "zz")
        viewModel.session.targetLanguage = nil
        XCTAssertNil(viewModel.targetLabel)
    }

    func testPickAsksPanelWithEmptyFormatsWhenStatusHasNone() async {
        let (viewModel, _, panel, _) = await makeDocumentSetup(
            status: makeDocumentStatus(formats: [])
        )
        panel.path = "/tmp/anything.bin"
        await viewModel.pickDocument()
        XCTAssertEqual(panel.formatsSeen.last, [])
        XCTAssertEqual(viewModel.fileName, "anything.bin")
    }
}
