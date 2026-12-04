import Foundation
import XCTest

@MainActor
final class DocumentsChooseTests: OpenTranslateUITestCase {
    func testTargetlessCatalogKeepsTargetUnsetAndTranslateBlocked() async throws {
        let server = try fakeServer()
        try await server.script(DocumentsFixtures.enabledBootRoutes(
            catalogJSON: DocumentsFixtures.noTargetCatalogJSON
        ))
        try seedSettings(.libreTranslateActive(
            endpoint: try fakeOriginString(),
            providerId: "libretranslate",
            sourceSelection: .auto,
            targetLanguage: nil
        ))
        try launchApp()
        try openDocumentsWindow()
        try waitCapability("Document translation available")
        let targetSelector = documentButton("Target language")
        try waitForValue("Provider has no languages", on: targetSelector, "target selector")
        try waitForEnabled(targetSelector, false, "target selector")
        try pickDocumentFixture(named: "notes.txt", contents: "Hello world")
        try waitForSelectedDocument("notes.txt")
        let translateButton = documentButton("Translate document")
        try waitForEnabled(translateButton, false, "Translate document button")
        XCTAssertEqual(translateButton.label, "Translate")
        try waitTranslateBlocked(reason: "Select a target language.")
    }

    func testPickingAnUnsupportedExtensionThroughAllFilesRaisesTheAlert() async throws {
        let server = try fakeServer()
        try await server.script(DocumentsFixtures.enabledBootRoutes(
            formatsJSON: DocumentsFixtures.txtOdtFormatsJSON
        ))
        try seedSettings(.libreTranslateActive(
            endpoint: try fakeOriginString(),
            providerId: "libretranslate",
            sourceSelection: .auto,
            targetLanguage: "ru"
        ))
        try launchApp()
        try openDocumentsWindow()
        try waitCapability("Document translation available")
        try pickDocumentFixture(
            named: "report.pdf",
            contents: "%PDF-1.4 fake document bytes",
            allowAllFilesFilter: true
        )
        try waitDocumentsError(
            "This file type is not supported for translation. Supported formats: .txt, .odt",
            categoryLabel: "Unsupported document type"
        )
        try openDocumentsErrorDetails(assertDetail: """
        document: unsupported file type ".pdf" \u{2014} Supported formats: .txt, .odt
        """)
        try waitForVisible(documentButton("Copy error details"), "copy error details button")
        try documentsClick(documentButton("Dismiss error"), "dismiss error button")
        try waitForHidden(documentAnyElement("Error category"), "error category after dismiss")
        try waitForHidden(documentAnyElement("Selected document"), "selected document name")
        try waitTranslateBlocked(reason: "Choose or drop a document first.")
    }

    func testEmptyDocumentIsRejectedUnderTheUnsupportedCategory() async throws {
        let server = try fakeServer()
        try await server.script(DocumentsFixtures.enabledBootRoutes())
        try seedSettings(.libreTranslateActive(
            endpoint: try fakeOriginString(),
            providerId: "libretranslate",
            sourceSelection: .auto,
            targetLanguage: "ru"
        ))
        try launchApp()
        try openDocumentsWindow()
        try waitCapability("Document translation available")
        try pickDocumentFixture(named: "empty.txt", contents: "")
        try waitDocumentsError(
            "This file type is not supported for translation. Pick a non-empty document.",
            categoryLabel: "Unsupported document type"
        )
        try openDocumentsErrorDetails(assertDetail: """
        document: file is empty \u{2014} Pick a non-empty document.
        """)
    }

    func testEscapeClearsTheShownDocumentError() async throws {
        let server = try fakeServer()
        try await server.script(DocumentsFixtures.enabledBootRoutes())
        try seedSettings(.libreTranslateActive(
            endpoint: try fakeOriginString(),
            providerId: "libretranslate",
            sourceSelection: .auto,
            targetLanguage: "ru"
        ))
        try launchApp()
        try openDocumentsWindow()
        try waitCapability("Document translation available")
        try pickDocumentFixture(named: "empty.txt", contents: "")
        try waitDocumentsError(
            "This file type is not supported for translation. Pick a non-empty document.",
            categoryLabel: "Unsupported document type"
        )
        app.activate()
        app.typeKey(.escape, modifierFlags: [])
        try waitForHidden(
            documentText(equalTo: "This file type is not supported for translation. Pick a non-empty document."),
            "document error line after Escape"
        )
        try waitForHidden(documentAnyElement("Error category"), "error category after Escape")
    }
}
