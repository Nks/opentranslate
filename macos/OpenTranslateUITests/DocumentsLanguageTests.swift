import Foundation
import XCTest

@MainActor
final class DocumentsLanguageTests: OpenTranslateUITestCase {
    func testSourceSelectionChangesLocallyWithoutProviderCalls() async throws {
        let server = try fakeServer()
        try await server.script(DocumentsFixtures.enabledBootRoutes(
            catalogJSON: DocumentsFixtures.sourcePickerCatalogJSON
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
        let sourceSelector = documentButton("Source language")
        try waitForValue("Auto Detect", on: sourceSelector, "source selector")
        let logBeforeSelection = try await requestLogSignatures(server)
        try pickLanguageInDocuments("es", selectorIdentifier: "Source language")
        try waitForValue("Spanish", on: sourceSelector, "source selector")
        try waitForValue("Russian", on: documentButton("Target language"), "target selector")
        try pickLanguageInDocuments("__auto__", selectorIdentifier: "Source language")
        try waitForValue("Auto Detect", on: sourceSelector, "source selector")
        let logAfterSelection = try await requestLogSignatures(server)
        XCTAssertEqual(
            logBeforeSelection,
            logAfterSelection,
            "source selection reached the provider"
        )
    }
}
