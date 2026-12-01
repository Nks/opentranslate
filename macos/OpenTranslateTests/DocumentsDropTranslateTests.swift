import XCTest

@MainActor
final class DocumentsDropTranslateTests: XCTestCase {
    func testDropSingleFileUsesDocumentDrop() async {
        let (viewModel, core, _, _) = await makeDocumentSetup(
            status: makeDocumentStatus(formats: [".pdf"])
        )
        await viewModel.drop(items: [.file(path: "/tmp/dropped.pdf")])
        XCTAssertEqual(core.documentOps.dropCalls, ["/tmp/dropped.pdf"])
        XCTAssertEqual(viewModel.fileName, "dropped.pdf")
        XCTAssertNil(viewModel.error)
    }

    func testDropTwoFilesRejectedWithoutCoreCall() async {
        let (viewModel, core, _, _) = await makeDocumentSetup(
            status: makeDocumentStatus(formats: [".pdf"])
        )
        await viewModel.drop(items: [
            .file(path: "/tmp/one.pdf"),
            .file(path: "/tmp/two.pdf"),
        ])
        XCTAssertEqual(viewModel.error?.short, "Drop exactly one file.")
        XCTAssertEqual(viewModel.error?.category, "unsupported_document_type")
        XCTAssertTrue(core.documentOps.dropCalls.isEmpty)
    }

    func testDropWithoutItemsRejected() async {
        let (viewModel, _, _, _) = await makeDocumentSetup()
        await viewModel.drop(items: [])
        XCTAssertEqual(viewModel.error?.short, "Drop exactly one file.")
    }

    func testPathlessDropItemRejected() async {
        let (viewModel, core, _, _) = await makeDocumentSetup()
        await viewModel.drop(items: [.notAFile])
        XCTAssertEqual(
            viewModel.error?.short,
            "The dropped item is not a file. Drop a file from your computer."
        )
        XCTAssertTrue(core.documentOps.dropCalls.isEmpty)
    }

    func testDropWhileUnsupportedShowsStatusMessage() async {
        let (viewModel, core, _, _) = await makeDocumentSetup(
            status: makeDocumentStatus(
                supported: false,
                message: "Document translation not supported by this provider"
            )
        )
        await viewModel.drop(items: [.file(path: "/tmp/one.pdf")])
        XCTAssertEqual(
            viewModel.error?.short,
            "Document translation not supported by this provider"
        )
        XCTAssertEqual(viewModel.error?.category, "unsupported_document_type")
        XCTAssertTrue(core.documentOps.dropCalls.isEmpty)
    }

    func testDropRejectionSurfacesFormattedError() async {
        let (viewModel, core, _, _) = await makeDocumentSetup(
            status: makeDocumentStatus(formats: [".pdf"])
        )
        core.documentOps.dropResponder = { _ in
            .failure(makeUnsupportedDocumentTypeError(
                message: "document: file is too large \u{2014} Maximum size is 50 MiB."
            ))
        }
        await viewModel.drop(items: [.file(path: "/tmp/big.pdf")])
        XCTAssertEqual(
            viewModel.error?.short,
            "This file type is not supported for translation. Maximum size is 50 MiB."
        )
    }

    func testBlockedReasonsWithoutFileAndBadExtension() async {
        let (viewModel, _, panel, _) = await makeDocumentSetup(
            status: makeDocumentStatus(formats: [".pdf"]),
            panelPath: "/tmp/notes.txt"
        )
        XCTAssertEqual(viewModel.blockedReason, "Choose or drop a document first.")
        XCTAssertFalse(viewModel.canTranslateDocument)

        await viewModel.pickDocument()
        XCTAssertEqual(
            viewModel.blockedReason,
            "This provider does not accept .txt files. Supported formats: .pdf"
        )

        panel.path = "/tmp/notes"
        await viewModel.pickDocument()
        XCTAssertEqual(
            viewModel.blockedReason,
            "This provider does not accept files without an extension. Supported formats: .pdf"
        )
    }

    func testBlockedReasonWithoutTargetLanguage() async {
        let (viewModel, _, _, _) = await makeDocumentSetup(
            languages: [makeLanguage(code: "eo", supportsTarget: false)],
            status: makeDocumentStatus(formats: [".pdf"]),
            panelPath: "/tmp/doc.pdf"
        )
        XCTAssertNil(viewModel.session.targetLanguage)
        await viewModel.pickDocument()
        XCTAssertEqual(viewModel.blockedReason, "Select a target language.")
    }

    func testTranslateSendsAutoSourceAndSetsOutputPath() async {
        let (viewModel, core, _, _) = await makeDocumentSetup(
            status: makeDocumentStatus(formats: [".pdf"]),
            panelPath: "/tmp/report.pdf"
        )
        await viewModel.pickDocument()
        await viewModel.translateDocument()
        let request = core.documentOps.translateCalls.first
        XCTAssertEqual(request?.filePath, "/tmp/report.pdf")
        XCTAssertEqual(request?.sourceLanguage, .auto)
        XCTAssertEqual(request?.targetLanguage, "en")
        XCTAssertNotNil(viewModel.outputPath)
        XCTAssertTrue(viewModel.hasResult)
    }

    func testTranslateMapsExplicitSourceSelection() async {
        let (viewModel, core, _, _) = await makeDocumentSetup(
            savedSource: .explicit(code: "fr"),
            languages: [makeLanguage(code: "fr"), makeLanguage(code: "es")],
            status: makeDocumentStatus(formats: [".pdf"]),
            panelPath: "/tmp/report.pdf"
        )
        await viewModel.pickDocument()
        await viewModel.translateDocument()
        XCTAssertEqual(core.documentOps.translateCalls.first?.sourceLanguage, .explicit(code: "fr"))
    }

    func testTranslateGuardedWhenNothingSelected() async {
        let (viewModel, core, _, _) = await makeDocumentSetup()
        await viewModel.translateDocument()
        XCTAssertTrue(core.documentOps.translateCalls.isEmpty)
        XCTAssertFalse(viewModel.translating)
    }

    func testTranslateFailureShowsErrorAndNoResult() async {
        let (viewModel, core, _, _) = await makeDocumentSetup(
            status: makeDocumentStatus(formats: [".pdf"]),
            panelPath: "/tmp/report.pdf"
        )
        core.documentOps.translateResponder = { _ in
            .failure(makeCoreError(message: "libretranslate: down"))
        }
        await viewModel.pickDocument()
        await viewModel.translateDocument()
        XCTAssertNil(viewModel.outputPath)
        XCTAssertEqual(
            viewModel.error?.short,
            "Provider rate-limited the request. Wait a moment and retry."
        )
    }

    func testTranslatingIgnoresPickAndDrop() async {
        let (viewModel, core, panel, _) = await makeDocumentSetup(
            status: makeDocumentStatus(formats: [".pdf"]),
            panelPath: "/tmp/report.pdf"
        )
        core.documentOps.translateResponder = { _ in
            try? await Task.sleep(nanoseconds: 300_000_000)
            return .success(DocumentTranslateResponse(outputPath: "/tmp/out.pdf", provider: "fake"))
        }
        await viewModel.pickDocument()
        let translateTask = Task {
            await viewModel.translateDocument()
        }
        await Task.yield()
        XCTAssertTrue(viewModel.translating)
        panel.path = "/tmp/second.pdf"
        await viewModel.pickDocument()
        await viewModel.drop(items: [.file(path: "/tmp/dropped.pdf")])
        await translateTask.value
        XCTAssertEqual(core.documentOps.selectCalls, ["/tmp/report.pdf"])
        XCTAssertTrue(core.documentOps.dropCalls.isEmpty)
        XCTAssertEqual(viewModel.outputPath, "/tmp/out.pdf")
    }

    func testNewSelectionClearsResultAndError() async {
        let (viewModel, _, panel, _) = await makeDocumentSetup(
            status: makeDocumentStatus(formats: [".pdf"]),
            panelPath: "/tmp/report.pdf"
        )
        await viewModel.drop(items: [])
        XCTAssertNotNil(viewModel.error)
        await viewModel.pickDocument()
        await viewModel.translateDocument()
        XCTAssertNotNil(viewModel.outputPath)

        panel.path = "/tmp/next.pdf"
        await viewModel.pickDocument()
        XCTAssertNil(viewModel.outputPath)
        XCTAssertNil(viewModel.error)
        XCTAssertEqual(viewModel.fileName, "next.pdf")
    }

    func testRevealHandsCorePathToRevealer() async {
        let (viewModel, core, _, revealer) = await makeDocumentSetup()
        core.documentOps.revealValue = "/tmp/report.en.translated.pdf"
        await viewModel.revealDocument()
        XCTAssertEqual(revealer.revealedPaths, ["/tmp/report.en.translated.pdf"])
    }

    func testRevealFailureShowsErrorAndRevealsNothing() async {
        let (viewModel, core, _, revealer) = await makeDocumentSetup()
        core.documentOps.revealError = CoreError.InternalAppError(ErrorParts(
            name: "AppError",
            message: "document:reveal: no translated file to show yet",
            appText: "document:reveal: no translated file to show yet",
            detail: nil
        ))
        await viewModel.revealDocument()
        XCTAssertTrue(revealer.revealedPaths.isEmpty)
        XCTAssertEqual(
            viewModel.error?.short,
            "Something went wrong. See details for the underlying error."
        )
    }
}
