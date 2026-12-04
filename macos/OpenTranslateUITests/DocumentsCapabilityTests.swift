import Foundation
import XCTest

@MainActor
final class DocumentsCapabilityTests: OpenTranslateUITestCase {
    func testNoEnabledProviderShowsEmptyStateWithoutWorkspace() throws {
        try seedSettings(.noProviders())
        try launchApp()
        try openDocumentsWindow()
        try waitForVisible(
            documentAnyElement("Configure a provider to start translating"),
            "documents empty provider state"
        )
        try waitForVisible(
            documentText(
                equalTo: "OpenTranslate Desktop needs a configured translation provider "
                    + "before it can translate text. Open Settings to enable "
                    + "Google Cloud Translation or LibreTranslate."
            ),
            "documents empty provider description"
        )
        let settingsButton = documentButton("Open provider settings")
        try waitForVisible(settingsButton, "Open provider settings button")
        XCTAssertTrue(settingsButton.isEnabled)
        try waitForHidden(documentAnyElement("Document capability"), "document capability area")
        try waitForHidden(documentButton("Choose file"), "Choose file button")
        try waitForHidden(documentButton("Translate document"), "Translate document button")
    }

    func testDeploymentWithoutFilesTranslationReportsUnsupportedLine() async throws {
        let server = try fakeServer()
        try await server.script([
            LibreTranslateFixtures.catalogRoute(DocumentsFixtures.enRuCatalogJSON),
            DocumentsFixtures.fileTranslationDisabledRoute,
        ])
        try seedSettings(.libreTranslateActive(
            endpoint: try fakeOriginString(),
            providerId: "libretranslate",
            sourceSelection: .auto,
            targetLanguage: "ru"
        ))
        try launchApp()
        try openDocumentsWindow()
        try waitCapability("Document translation not supported by this provider")
        try waitForEnabled(documentButton("Choose file"), false, "Choose file button")
        try waitForVisible(
            documentText(equalTo: "Document translation is unavailable"),
            "drop zone unavailable hint"
        )
        try waitTranslateBlocked(reason: "Document translation not supported by this provider")
    }

    func testMissingFileApiShowsUnsupportedNotAnError() async throws {
        let server = try fakeServer()
        try await server.script([
            LibreTranslateFixtures.catalogRoute(DocumentsFixtures.enRuCatalogJSON),
            DocumentsFixtures.settingsNotFoundRoute,
        ])
        try seedSettings(.libreTranslateActive(
            endpoint: try fakeOriginString(),
            providerId: "libretranslate",
            sourceSelection: .auto,
            targetLanguage: "ru"
        ))
        try launchApp()
        try openDocumentsWindow()
        try waitCapability("Document translation not supported by this provider")
        try waitForHidden(documentAnyElement("Supported formats"), "supported formats badges")
        try waitForHidden(documentAnyElement("Error category"), "document error panel")
    }

    func testMalformedCapabilityProbeShowsInvalidResponseLine() async throws {
        let server = try fakeServer()
        try await server.script([
            LibreTranslateFixtures.catalogRoute(DocumentsFixtures.enRuCatalogJSON),
            DocumentsFixtures.settingsMalformedRoute,
        ])
        try seedSettings(.libreTranslateActive(
            endpoint: try fakeOriginString(),
            providerId: "libretranslate",
            sourceSelection: .auto,
            targetLanguage: "ru"
        ))
        try launchApp()
        try openDocumentsWindow()
        try waitCapability("Provider returned an unexpected response.")
        try waitForEnabled(documentButton("Choose file"), false, "Choose file button")
        try waitForVisible(
            documentText(equalTo: "Document translation is unavailable"),
            "drop zone unavailable hint"
        )
    }

    func testFormatBadgesShowNormalizedEntriesOnly() async throws {
        let server = try fakeServer()
        try await server.script(
            DocumentsFixtures.enabledBootRoutes(formatsJSON: DocumentsFixtures.messyFormatsJSON)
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
        try waitForVisible(documentAnyElement("Supported formats"), "supported formats badges")
        let txtBadges = documentTextQuery(equalTo: ".txt")
        try waitForVisible(txtBadges.firstMatch, "txt badge")
        XCTAssertEqual(txtBadges.count, 1, "the txt badge is not deduped")
        let pdfBadges = documentTextQuery(equalTo: ".pdf")
        try waitForVisible(pdfBadges.firstMatch, "pdf badge")
        XCTAssertEqual(pdfBadges.count, 1, "the pdf badge is not deduped")
        try waitForHidden(documentText(containing: "bad"), "invalid format badge")
        try waitForHidden(documentText(containing: "waytoolong"), "overlong format badge")
    }

    func testSupportedProviderWithoutAFileKeepsTranslateOffWithItsReason() async throws {
        let server = try fakeServer()
        try await server.script(
            DocumentsFixtures.enabledBootRoutes(formatsJSON: DocumentsFixtures.txtOdtFormatsJSON)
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
        try waitForVisible(documentText(equalTo: "Drop a document here"), "drop zone hint")
        try waitForHidden(documentAnyElement("Selected document"), "selected document name")
        let translateButton = documentButton("Translate document")
        try waitForEnabled(translateButton, false, "Translate document button")
        XCTAssertEqual(translateButton.label, "Translate to Russian")
        try waitTranslateBlocked(reason: "Choose or drop a document first.")
    }
}
