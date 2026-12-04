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
        openDocumentsWindow()
        waitCapability("Document translation available")
        let sourceSelector = documentButton("Source language")
        waitForValue("Auto Detect", on: sourceSelector, "source selector")
        let logBeforeSelection = try await requestLogSignatures(server)
        pickLanguageInDocuments("es", selectorIdentifier: "Source language")
        waitForValue("Spanish", on: sourceSelector, "source selector")
        waitForValue("Russian", on: documentButton("Target language"), "target selector")
        pickLanguageInDocuments("__auto__", selectorIdentifier: "Source language")
        waitForValue("Auto Detect", on: sourceSelector, "source selector")
        let logAfterSelection = try await requestLogSignatures(server)
        XCTAssertEqual(
            logBeforeSelection,
            logAfterSelection,
            "source selection reached the provider"
        )
    }
}
