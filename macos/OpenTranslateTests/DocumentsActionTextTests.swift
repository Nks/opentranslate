import XCTest

@MainActor
final class DocumentsActionTextTests: XCTestCase {
    func testDropZoneTextsWhenUnsupported() async {
        let (viewModel, _, _, _) = await makeDocumentSetup(
            status: makeDocumentStatus(
                supported: false,
                message: "Document translation not supported by this provider"
            )
        )
        XCTAssertTrue(viewModel.dropZoneDisabled)
        XCTAssertEqual(viewModel.dropZoneHint, "Document translation is unavailable")
        XCTAssertEqual(viewModel.dropZoneButtonText, "Choose file")
    }

    func testDropZoneTextsWhenSupportedWithoutAFile() async {
        let (viewModel, _, _, _) = await makeDocumentSetup()
        XCTAssertFalse(viewModel.dropZoneDisabled)
        XCTAssertEqual(viewModel.dropZoneHint, "Drop a document here")
        XCTAssertEqual(viewModel.dropZoneButtonText, "Choose file")
    }

    func testDropZoneButtonReadsChooseAnotherFileAfterASelection() async {
        let (viewModel, _, _, _) = await makeDocumentSetup(
            status: makeDocumentStatus(formats: [".txt"])
        )
        await viewModel.drop(items: [.file(path: "/tmp/notes.txt")])
        XCTAssertEqual(viewModel.fileName, "notes.txt")
        XCTAssertEqual(viewModel.dropZoneButtonText, "Choose another file")
    }

    func testTranslateButtonTitleIsPlainWithoutATarget() async {
        let (viewModel, _, _, _) = await makeDocumentSetup(
            savedTarget: nil,
            languages: [
                makeLanguage(code: "en", name: "English", supportsTarget: false),
            ]
        )
        XCTAssertNil(viewModel.targetLabel)
        XCTAssertEqual(viewModel.translateButtonTitle, "Translate")
    }

    func testTranslateButtonTitleAndProgressNameTheTarget() async {
        let (viewModel, _, _, _) = await makeDocumentSetup(
            savedTarget: "es",
            languages: [
                makeLanguage(code: "en", name: "English"),
                makeLanguage(code: "es", name: "Spanish"),
            ]
        )
        await viewModel.drop(items: [.file(path: "/tmp/notes.txt")])
        XCTAssertEqual(viewModel.targetLabel, "Spanish")
        XCTAssertEqual(viewModel.translateButtonTitle, "Translate to Spanish")
        XCTAssertEqual(
            viewModel.translatingProgressText,
            "Translating notes.txt to Spanish…"
        )
    }
}
