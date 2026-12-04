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
        openDocumentsWindow()
        waitCapability("Document translation available")
    }

    func testSupportedDeploymentTranslatesAPickedFileAndReportsTheSavedOutput() async throws {
        try await bootSupportedDeploymentForResults()
        waitForVisible(documentText(equalTo: ".txt"), "txt badge")
        waitForVisible(documentText(equalTo: ".odt"), "odt badge")
        let inputURL = try pickDocumentFixture(named: "notes.txt", contents: "Hello world")
        waitForSelectedDocument("notes.txt")
        waitForEnabled(documentButton("Translate document"), true, "Translate document button")
        translateDocument()
        waitTranslationSaved()
        waitForVisible(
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
        waitForVisible(documentButton("Show in folder"), "Show in folder button")
        waitForVisible(documentButton("Copy output path"), "Copy output path button")
    }

    func testSelectingASecondFileDropsThePreviousResultPanel() async throws {
        try await bootSupportedDeploymentForResults()
        try pickDocumentFixture(named: "notes.txt", contents: "Hello world")
        waitForSelectedDocument("notes.txt")
        waitForEnabled(documentButton("Translate document"), true, "Translate document button")
        translateDocument()
        waitTranslationSaved()
        try pickDocumentFixture(named: "notes2.txt", contents: "Good evening")
        waitForSelectedDocument("notes2.txt")
        waitForHidden(documentText(equalTo: "Translation saved"), "Translation saved notice")
        waitForHidden(documentButton("Show in folder"), "Show in folder button")
        waitForHidden(documentAnyElement("Translated document"), "translated document result panel")
    }
}
