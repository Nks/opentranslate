import XCTest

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

    func testUnknownStatusFailureShowsUnableThenItsOwnText() async {
        let core = FakeCore()
        let boom = CoreError.Unknown(ErrorParts(
            name: "Error",
            message: "document: boom",
            appText: "document: boom",
            detail: nil
        ))
        core.documentOps.statusError = boom
        let session = ProviderSessionModel(core: core)
        let viewModel = DocumentsViewModel(
            session: session,
            picker: StubDocumentPanel(path: nil),
            revealer: StubRevealer()
        )
        await viewModel.checkSupport()
        let failure = formattedError(boom)
        XCTAssertEqual(
            viewModel.statusMessage,
            "Unable to check document support. \(failure.short)"
        )
        XCTAssertEqual(viewModel.checkFailureText, viewModel.statusMessage)
        XCTAssertEqual(viewModel.statusError, failure)
        XCTAssertEqual(viewModel.statusError?.category, "unknown")
        XCTAssertNil(viewModel.error)
        XCTAssertNil(session.providerError)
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
        XCTAssertEqual(
            viewModel.statusError?.short,
            "Provider rate-limited the request. Wait a moment and retry. Too Many Requests"
        )
    }

    func testSupportFailureKeepsOneLineAndLaterSuccessClearsIt() async {
        let core = FakeCore()
        core.documentOps.statusError = makeCoreError(message: "document: down")
        let session = ProviderSessionModel(core: core)
        let viewModel = DocumentsViewModel(
            session: session,
            picker: StubDocumentPanel(path: nil),
            revealer: StubRevealer()
        )
        await viewModel.checkSupport()
        let firstFailure = viewModel.statusError
        XCTAssertNotNil(firstFailure)
        await viewModel.checkSupport()
        XCTAssertEqual(viewModel.statusError, firstFailure)
        core.documentOps.statusError = nil
        await viewModel.checkSupport()
        XCTAssertNil(viewModel.statusError)
    }

    func testCheckFailureWithoutProviderNeverReachesTheErrorPanelState() async {
        let (viewModel, core, _, _) = await makeDocumentSetup(providers: [])
        core.documentOps.statusError = makeCoreError(message: "document: no provider")
        await viewModel.checkSupport()
        XCTAssertFalse(viewModel.session.hasConfiguredProvider)
        XCTAssertNotNil(viewModel.statusError)
        XCTAssertNil(viewModel.error)
        XCTAssertEqual(viewModel.checkFailureText, viewModel.statusMessage)
    }

    func testFailedSupportCheckPreservesATranslationError() async {
        let (viewModel, core, _, _) = await makeDocumentSetup(
            status: makeDocumentStatus(formats: [".pdf"]),
            panelPath: "/tmp/report.pdf"
        )
        await viewModel.pickDocument()
        core.documentOps.translateResponder = { _ in
            .failure(makeCoreError(message: "document: provider refused the file"))
        }
        await viewModel.translateDocument()
        let translationFailure = viewModel.error
        XCTAssertNotNil(translationFailure)
        core.documentOps.statusError = makeCoreError(message: "document: down again")
        await viewModel.checkSupport()
        XCTAssertNotNil(viewModel.statusError)
        XCTAssertEqual(viewModel.error, translationFailure)
    }

    func testSuccessfulSupportCheckKeepsATranslationFailure() async {
        let (viewModel, core, _, _) = await makeDocumentSetup(
            status: makeDocumentStatus(formats: [".pdf"]),
            panelPath: "/tmp/report.pdf"
        )
        await viewModel.pickDocument()
        core.documentOps.translateResponder = { _ in
            .failure(makeCoreError(message: "document: provider refused the file"))
        }
        await viewModel.translateDocument()
        let translationFailure = viewModel.error
        XCTAssertNotNil(translationFailure)
        await viewModel.checkSupport()
        XCTAssertEqual(viewModel.error, translationFailure)
        XCTAssertNil(viewModel.statusError)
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
