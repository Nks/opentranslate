import Foundation
import XCTest

@MainActor
final class DocumentsErrorTests: OpenTranslateUITestCase {
    private func bootWithRejectedUpload(script: [FakeTranslationServer.Route]) async throws {
        let server = try fakeServer()
        try await server.script(script)
        try seedSettings(.libreTranslateActive(
            endpoint: try fakeOriginString(),
            providerId: "libretranslate",
            sourceSelection: .auto,
            targetLanguage: "ru"
        ))
        try launchApp()
        openDocumentsWindow()
        waitCapability("Document translation available")
        try pickDocumentFixture(named: "notes.txt", contents: "Hello world")
        waitForSelectedDocument("notes.txt")
        waitForEnabled(documentButton("Translate document"), true, "Translate document button")
        translateDocument()
    }

    func testUnauthorizedCatalogShowsADismissibleProviderBanner() async throws {
        let server = try fakeServer()
        try await server.script([
            DocumentsFixtures.unauthorizedCatalogRoute,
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
        let bannerLine = "libretranslate: http 401 \u{2014} Invalid API key"
        waitForVisible(documentText(equalTo: bannerLine), "provider error banner")
        documentsClick(documentButton("Dismiss provider error"), "dismiss provider error button")
        waitForHidden(documentText(equalTo: bannerLine), "provider error banner after dismiss")
    }

    func testRateLimitedUploadShowsTheRateLimitLineAndCategory() async throws {
        try await bootWithRejectedUpload(script: DocumentsFixtures.enabledBootRoutes() + [
            DocumentsFixtures.translateFileRoute(
                status: 429,
                bodyJSON: #"{"error":"Too many requests"}"#
            ),
        ])
        waitDocumentsError(
            "Provider rate-limited the request. Wait a moment and retry.",
            categoryLabel: "Rate limited"
        )
        openDocumentsErrorDetails(assertDetail: """
        libretranslate: http 429 \u{2014} Too many requests
        """)
    }

    func testUploadResponseWithoutATranslatedFileUrlIsAnInvalidResponse() async throws {
        try await bootWithRejectedUpload(script: DocumentsFixtures.enabledBootRoutes() + [
            DocumentsFixtures.translateFileRoute(status: 200, bodyJSON: #"{"ok":true}"#),
        ])
        waitDocumentsError(
            "Provider returned an unexpected response.",
            categoryLabel: "Invalid provider response"
        )
        openDocumentsErrorDetails(assertDetail: """
        libretranslate: /translate_file response missing translatedFileUrl
        """)
    }

    func testDownloadUrlOnAnotherOriginIsRefusedBeforeSaving() async throws {
        try await bootWithRejectedUpload(script: DocumentsFixtures.enabledBootRoutes() + [
            DocumentsFixtures.translateFileRoute(
                status: 200,
                bodyJSON: #"{"translatedFileUrl":"http://download.invalid/file/notes.txt"}"#
            ),
        ])
        waitDocumentsError(
            "Provider returned an unexpected response.",
            categoryLabel: "Invalid provider response"
        )
        openDocumentsErrorDetails(assertDetail: """
        libretranslate: download URL is not on the configured endpoint origin
        """)
        waitForHidden(documentText(equalTo: "Translation saved"), "Translation saved notice")
    }
}
