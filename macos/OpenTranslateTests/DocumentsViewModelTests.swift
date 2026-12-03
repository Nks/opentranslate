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

    func testOwnFailedProviderSwitchStillClearsSelectionAndRechecks() async {
        let (viewModel, core, _, _) = await makeDocumentSetup(
            providers: ["a", "b"],
            status: makeDocumentStatus(formats: [".pdf"]),
            panelPath: "/tmp/report.pdf"
        )
        await viewModel.pickDocument()
        XCTAssertEqual(viewModel.fileName, "report.pdf")
        core.switchErrors["b"] = makeCoreError(message: "provider b unreachable")
        let statusCallsBefore = core.documentOps.statusCalls

        await viewModel.switchProvider("b")
        XCTAssertNotNil(viewModel.providerError)
        XCTAssertNil(viewModel.filePath)
        XCTAssertNil(viewModel.outputPath)
        XCTAssertNil(viewModel.error)
        XCTAssertEqual(core.documentOps.statusCalls, statusCallsBefore + 1)
    }

    func testTwoConsecutiveForwardedProviderChangesEachRecheckOnce() async {
        let (viewModel, core, _, _) = await makeDocumentSetup(providers: ["a", "b", "c"])
        let statusCallsBefore = core.documentOps.statusCalls

        await viewModel.session.switchProvider("b")
        await viewModel.activeProviderChanged()
        XCTAssertEqual(core.documentOps.statusCalls, statusCallsBefore + 1)

        await viewModel.session.switchProvider("c")
        await viewModel.activeProviderChanged()
        XCTAssertEqual(core.documentOps.statusCalls, statusCallsBefore + 2)
    }

    func testDisappearThenAppearRechecksOnceOnNextChange() async {
        let (viewModel, core, _, _) = await makeDocumentSetup(providers: ["a", "b"])
        let statusCallsBefore = core.documentOps.statusCalls

        viewModel.onDisappear()
        await viewModel.onAppear()
        await viewModel.session.switchProvider("b")
        await viewModel.activeProviderChanged()
        XCTAssertEqual(core.documentOps.statusCalls, statusCallsBefore + 2)
    }

    func testDisappearDuringOwnSwitchIgnoresLaterForwardedChange() async {
        let (viewModel, core, _, _) = await makeDocumentSetup(providers: ["a", "b"])
        core.switchDelayNanoseconds = 300_000_000
        let ownSwitch = Task {
            await viewModel.switchProvider("b")
        }
        await waitUntil("the in-flight switch reached the core") { core.switchCalls.count == 2 }
        viewModel.onDisappear()
        await ownSwitch.value

        let statusCallsBefore = core.documentOps.statusCalls
        await viewModel.session.switchProvider("a")
        await viewModel.activeProviderChanged()
        XCTAssertEqual(core.documentOps.statusCalls, statusCallsBefore)
    }

    func testWindowDisappearIgnoresForwardedProviderChanges() async {
        let (viewModel, core, _, _) = await makeDocumentSetup(providers: ["a", "b"])
        let statusCallsBefore = core.documentOps.statusCalls
        viewModel.onDisappear()

        await viewModel.session.switchProvider("b")
        await viewModel.activeProviderChanged()
        XCTAssertEqual(core.documentOps.statusCalls, statusCallsBefore)
        XCTAssertNotNil(viewModel.status)

        await viewModel.onAppear()
        await viewModel.session.switchProvider("a")
        await viewModel.activeProviderChanged()
        XCTAssertEqual(core.documentOps.statusCalls, statusCallsBefore + 2)
    }

    func testProviderChangeWhileWindowIsOpenResetsSelectionAndRechecksSupport() async {
        let (viewModel, core, _, _) = await makeDocumentSetup(
            providers: ["a", "b"],
            status: makeDocumentStatus(formats: [".pdf"]),
            panelPath: "/tmp/report.pdf"
        )
        await viewModel.pickDocument()
        XCTAssertEqual(viewModel.fileName, "report.pdf")
        let statusCallsBefore = core.documentOps.statusCalls

        await viewModel.session.switchProvider("b")
        await viewModel.activeProviderChanged()

        XCTAssertNil(viewModel.filePath)
        XCTAssertNil(viewModel.outputPath)
        XCTAssertNil(viewModel.error)
        XCTAssertEqual(core.documentOps.statusCalls, statusCallsBefore + 1)
    }

    func testForwardedChangeAfterOwnSwitchDoesNotRecheckTwice() async {
        let (viewModel, core, _, _) = await makeDocumentSetup(providers: ["a", "b"])
        let statusCallsBefore = core.documentOps.statusCalls

        await viewModel.switchProvider("b")
        await viewModel.activeProviderChanged()
        XCTAssertEqual(core.documentOps.statusCalls, statusCallsBefore + 1)
    }

    func testProviderChangeWhileWindowIsClosedDoesNotResetSelection() async {
        let (viewModel, core, _, _) = await makeDocumentSetup(
            providers: ["a", "b"],
            status: makeDocumentStatus(formats: [".pdf"]),
            panelPath: "/tmp/report.pdf"
        )
        await viewModel.pickDocument()
        viewModel.onDisappear()

        await viewModel.session.switchProvider("b")
        await viewModel.activeProviderChanged()

        XCTAssertEqual(viewModel.fileName, "report.pdf")
        XCTAssertEqual(core.documentOps.statusCalls, 2)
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
