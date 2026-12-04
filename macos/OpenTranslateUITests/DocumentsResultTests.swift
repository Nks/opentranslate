import Foundation
import XCTest

@MainActor
final class DocumentsResultTests: OpenTranslateUITestCase {
    private func bootSupportedDeploymentForResults() async throws {
        let server = try fakeServer()
        try await server.script(
            DocumentsFixtures.enabledBootRoutes(
                catalogJSON: LibreTranslateFixtures.wideCatalogJSON,
                formatsJSON: DocumentsFixtures.txtOdtFormatsJSON
            ) + [DocumentsFixtures.notesUploadedRoute, DocumentsFixtures.notesDownloadRoute]
        )
        try seedSettings(.libreTranslateActive(
            endpoint: try fakeOriginString(),
            providerId: "libretranslate",
            sourceSelection: .auto,
            targetLanguage: "ru"
        ))
        try launchApp()
        try openDocumentsWindow()
        try waitCapability("Document translation available")
    }

    func testSupportedDeploymentTranslatesAPickedFileAndReportsTheSavedOutput() async throws {
        try await bootSupportedDeploymentForResults()
        try waitForVisible(documentText(equalTo: ".txt"), "txt badge")
        try waitForVisible(documentText(equalTo: ".odt"), "odt badge")
        let inputURL = try pickDocumentFixture(named: "notes.txt", contents: "Hello world")
        try waitForSelectedDocument("notes.txt")
        XCTAssertEqual(documentButton("Choose file").label, "Choose another file")
        let translateButton = documentButton("Translate document")
        try waitForEnabled(translateButton, true, "Translate document button")
        XCTAssertEqual(translateButton.label, "Translate to Russian")
        try translateDocument()
        try waitTranslationSaved()
        try waitForVisible(
            documentText(containing: "notes.ru.translated.txt"),
            "output path line"
        )
        let outputURL = inputURL
            .deletingLastPathComponent()
            .appendingPathComponent("notes.ru.translated.txt")
        XCTAssertTrue(
            FileManager.default.fileExists(atPath: outputURL.path),
            "the translated file was never written next to the input"
        )
        try waitForVisible(documentButton("Show in folder"), "Show in folder button")
        try documentsClick(documentButton("Copy output path"), "Copy output path button")
        let flippedCopyButton = documentsWindow.buttons.matching(
            NSPredicate(
                format: "identifier == %@ AND label == %@",
                "Copy output path",
                "Copied"
            )
        ).firstMatch
        try waitForVisible(flippedCopyButton, "copy output path button flipped to Copied")
    }

    func testSelectingASecondFileDropsThePreviousResultPanel() async throws {
        try await bootSupportedDeploymentForResults()
        try pickDocumentFixture(named: "notes.txt", contents: "Hello world")
        try waitForSelectedDocument("notes.txt")
        try waitForEnabled(documentButton("Translate document"), true, "Translate document button")
        try translateDocument()
        try waitTranslationSaved()
        try pickDocumentFixture(named: "notes2.txt", contents: "Good evening")
        try waitForSelectedDocument("notes2.txt")
        try waitForHidden(documentText(equalTo: "Translation saved"), "Translation saved notice")
        try waitForHidden(documentButton("Show in folder"), "Show in folder button")
        try waitForHidden(documentAnyElement("Translated document"), "translated document result panel")
    }
}
