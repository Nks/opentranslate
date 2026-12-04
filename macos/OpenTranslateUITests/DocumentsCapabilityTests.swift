import Foundation
import XCTest

@MainActor
final class DocumentsCapabilityTests: OpenTranslateUITestCase {
    func testNoEnabledProviderShowsEmptyStateWithoutWorkspace() throws {
        try seedSettings(.noProviders())
        try launchApp()
        openDocumentsWindow()
        waitForVisible(
            documentAnyElement("Configure a provider to start translating"),
            "documents empty provider state"
        )
        waitForVisible(
            documentText(
                equalTo: "OpenTranslate Desktop needs a configured translation provider "
                    + "before it can translate text. Open Settings to enable "
                    + "Google Cloud Translation or LibreTranslate."
            ),
            "documents empty provider description"
        )
        let settingsButton = documentButton("Open provider settings")
        waitForVisible(settingsButton, "Open provider settings button")
        XCTAssertTrue(settingsButton.isEnabled)
        waitForHidden(documentAnyElement("Document capability"), "document capability area")
        waitForHidden(documentButton("Choose file"), "Choose file button")
        waitForHidden(documentButton("Translate document"), "Translate document button")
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
        openDocumentsWindow()
        waitCapability("Document translation not supported by this provider")
        waitForEnabled(documentButton("Choose file"), false, "Choose file button")
        waitForVisible(
            documentText(equalTo: "Document translation is unavailable"),
            "drop zone unavailable hint"
        )
        waitTranslateBlocked(reason: "Document translation not supported by this provider")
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
        openDocumentsWindow()
        waitCapability("Document translation not supported by this provider")
        waitForHidden(documentAnyElement("Supported formats"), "supported formats badges")
        waitForHidden(documentText(equalTo: "Translation saved"), "translation saved notice")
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
        openDocumentsWindow()
        waitCapability("Provider returned an unexpected response.")
        waitForEnabled(documentButton("Choose file"), false, "Choose file button")
        waitForVisible(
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
        openDocumentsWindow()
        waitCapability("Document translation available")
        waitForVisible(documentAnyElement("Supported formats"), "supported formats badges")
        waitForVisible(documentText(equalTo: ".txt"), "txt badge")
        waitForVisible(documentText(equalTo: ".pdf"), "pdf badge")
        waitForHidden(documentText(containing: "bad"), "invalid format badge")
        waitForHidden(documentText(containing: "waytoolong"), "overlong format badge")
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
        openDocumentsWindow()
        waitCapability("Document translation available")
        waitForVisible(documentText(equalTo: "Drop a document here"), "drop zone hint")
        waitForHidden(documentAnyElement("Selected document"), "selected document name")
        waitTranslateBlocked(reason: "Choose or drop a document first.")
    }
}
