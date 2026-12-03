import Foundation
import XCTest

@MainActor
final class MainWindowTranslationTests: OpenTranslateUITestCase {
    func testNoEnabledProviderShowsEmptyStateAndDisabledSelectors() throws {
        try seedSettings(.noProviders())
        try launchApp()
        waitForVisible(
            anyElement(identifier: "Configure a provider to start translating"),
            "empty provider state"
        )
        let settingsButton = button("Open provider settings")
        waitForVisible(settingsButton, "Open provider settings button")
        XCTAssertEqual(settingsButton.label, "Open Settings")
        XCTAssertTrue(settingsButton.isEnabled)
        waitForHidden(textView("Source text"), "source text pane")
        waitForHidden(staticText(identifier: "Translated text"), "translated text pane")
        for selectorIdentifier in ["Source language", "Target language"] {
            waitForValue("Provider has no languages", on: button(selectorIdentifier), "selector")
            waitForEnabled(button(selectorIdentifier), false, "selector \(selectorIdentifier)")
        }
    }

    func testBootWithOneEnabledProviderShowsValuesPlaceholderAndBadge() async throws {
        let server = try fakeServer()
        try await server.script(LibreTranslateFixtures.standardBootRoutes(detectedLanguage: "es"))
        try seedSettings(.libreTranslateEnabled(endpoint: try fakeOriginString()))
        try launchApp()
        waitForVisible(textView("Source text"), "source text pane")
        waitForValue("LibreTranslate", on: providerControl(), "provider control")
        waitForValue("Auto Detect", on: button("Source language"), "source selector")
        waitForValue("English", on: button("Target language"), "target selector")
        waitForVisible(textElement(equalTo: "Type or paste text here..."), "input placeholder")
        waitForVisible(textElement(equalTo: "libretranslate"), "provider badge")
        waitForVisible(staticText(identifier: "Ready"), "Ready status")
    }

    func testTypingTextLandsTranslationAndWritesOneHistoryRow() async throws {
        let server = try fakeServer()
        try await server.script(LibreTranslateFixtures.standardBootRoutes(detectedLanguage: "es"))
        try seedSettings(.libreTranslateEnabled(endpoint: try fakeOriginString()))
        try launchApp()
        pickLanguage(code: "es", in: "Target language")
        waitForValue("Spanish", on: button("Target language"), "target selector")
        enterText("Hello world", into: textView("Source text"), "source pane")
        waitTranslatedValue("Hola mundo")
        waitForVisible(staticText(identifier: "Ready"), "Ready status")
        openHistoryWindow()
        assertHistoryRowCount(1)
    }

    func testCharacterCounterAndClearButtonAppearWithNonEmptyInput() async throws {
        let server = try fakeServer()
        try await server.script(LibreTranslateFixtures.standardBootRoutes(detectedLanguage: "es"))
        try seedSettings(.libreTranslateEnabled(endpoint: try fakeOriginString()))
        try launchApp()
        waitForVisible(textView("Source text"), "source text pane")
        waitForHidden(button("Clear input"), "Clear input button")
        waitForHidden(textElement(equalTo: "5 characters"), "character counter before typing")
        enterText("Hello", into: textView("Source text"), "source pane")
        waitForVisible(textElement(equalTo: "5 characters"), "character counter")
        waitForEnabled(button("Clear input"), true, "Clear input button")
    }

    func testClearEmptiesInputAndOutputAndReturnsToReady() async throws {
        let server = try fakeServer()
        try await server.script(LibreTranslateFixtures.standardBootRoutes(detectedLanguage: "es"))
        try seedSettings(.libreTranslateEnabled(endpoint: try fakeOriginString()))
        try launchApp()
        pickLanguage(code: "es", in: "Target language")
        enterText("Hello world", into: textView("Source text"), "source pane")
        waitTranslatedValue("Hola mundo")
        let clearButton = button("Clear input")
        click(clearButton, "Clear input button")
        waitForHidden(translatedValueElement("Hola mundo"), "the cleared translation text")
        waitForHidden(clearButton, "Clear input button")
        waitForVisible(textElement(equalTo: "Type or paste text here..."), "input placeholder")
        waitForVisible(staticText(identifier: "Ready"), "Ready status")
    }

    func testWhitespaceOnlyInputRunsTheTranslatePassWithoutARequest() async throws {
        let server = try fakeServer()
        try await server.script(LibreTranslateFixtures.standardBootRoutes(detectedLanguage: "es"))
        try seedSettings(.libreTranslateEnabled(endpoint: try fakeOriginString()))
        try launchApp()
        enterText("Hi", into: textView("Source text"), "source pane")
        waitTranslatedValue("Hola mundo")
        enterText("   ", into: textView("Source text"), "source pane")
        waitForHidden(
            translatedValueElement("Hola mundo"),
            "output cleared by the whitespace translate pass"
        )
        try await server.script(LibreTranslateFixtures.standardBaseRoutes + [
            LibreTranslateFixtures.translateRoute(
                bodyJSON: LibreTranslateFixtures.translatedDetected(text: "Buenas noches", language: "es")
            ),
        ])
        enterText("Hi", into: textView("Source text"), "source pane")
        waitTranslatedValue("Buenas noches")
        let translateCalls = try await server.requestLog()
            .filter { entry in entry.path == "/translate" }
        XCTAssertEqual(translateCalls.count, 2, "whitespace input reached the provider")
        openHistoryWindow()
        assertHistoryRowCount(2)
    }

    func testCopyTranslationFlipsLabelAndAccessibleNameToCopied() async throws {
        let server = try fakeServer()
        try await server.script(LibreTranslateFixtures.standardBootRoutes(detectedLanguage: "es"))
        try seedSettings(.libreTranslateEnabled(endpoint: try fakeOriginString()))
        try launchApp()
        pickLanguage(code: "es", in: "Target language")
        enterText("Hello world", into: textView("Source text"), "source pane")
        waitTranslatedValue("Hola mundo")
        let copyButton = button("Copy translation")
        click(copyButton, "Copy translation button")
        let flippedCopyButton = app.buttons.matching(
            NSPredicate(
                format: "identifier == %@ AND label == %@",
                "Copy translation",
                "Translation copied"
            )
        ).firstMatch
        waitForVisible(flippedCopyButton, "copy button flipped to copied")
    }

    func testFileFormatRejectionFromProviderShowsUnsupportedDocumentText() async throws {
        let server = try fakeServer()
        try await server.script([
            LibreTranslateFixtures.catalogRoute(LibreTranslateFixtures.standardCatalogJSON),
            LibreTranslateFixtures.frontendSettingsRoute,
            LibreTranslateFixtures.translateFailureRoute(
                status: 400,
                errorJSON: LibreTranslateFixtures.fileFormatRejectionJSON
            ),
        ])
        try seedSettings(.libreTranslateEnabled(endpoint: try fakeOriginString()))
        try launchApp()
        waitForVisible(textView("Source text"), "source text pane")
        pickLanguage(code: "es", in: "Target language")
        enterText("Hello", into: textView("Source text"), "source pane")
        waitForVisible(
            textElement(
                equalTo: "This file type is not supported for translation. File format not supported"
            ),
            "unsupported document type status text"
        )
    }
}
