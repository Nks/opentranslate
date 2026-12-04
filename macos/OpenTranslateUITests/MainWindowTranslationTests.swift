import Foundation
import XCTest

@MainActor
final class MainWindowTranslationTests: OpenTranslateUITestCase {
    func testNoEnabledProviderShowsEmptyStateAndDisabledSelectors() throws {
        try seedSettings(.noProviders())
        try launchApp()
        try waitForVisible(
            anyElement(identifier: "Configure a provider to start translating"),
            "empty provider state"
        )
        let settingsButton = button("Open provider settings")
        try waitForVisible(settingsButton, "Open provider settings button")
        XCTAssertEqual(settingsButton.label, "Open Settings")
        XCTAssertTrue(settingsButton.isEnabled)
        try waitForHidden(textView("Source text"), "source text pane")
        try waitForHidden(staticText(identifier: "Translated text"), "translated text pane")
        for selectorIdentifier in ["Source language", "Target language"] {
            try waitForValue("Provider has no languages", on: button(selectorIdentifier), "selector")
            try waitForEnabled(button(selectorIdentifier), false, "selector \(selectorIdentifier)")
        }
    }

    func testBootWithOneEnabledProviderShowsValuesPlaceholderAndBadge() async throws {
        let server = try fakeServer()
        try await server.script(LibreTranslateFixtures.standardBootRoutes(detectedLanguage: "es"))
        try seedSettings(.libreTranslateEnabled(endpoint: try fakeOriginString()))
        try launchApp()
        try waitForVisible(textView("Source text"), "source text pane")
        try waitForValue("LibreTranslate", on: providerControl(), "provider control")
        try waitForValue("Auto Detect", on: button("Source language"), "source selector")
        try waitForValue("English", on: button("Target language"), "target selector")
        try waitForVisible(textElement(equalTo: "Type or paste text here..."), "input placeholder")
        try waitForVisible(textElement(equalTo: "libretranslate"), "provider badge")
        try waitForVisible(staticText(identifier: "Ready"), "Ready status")
    }

    func testTypingTextLandsTranslationAndWritesOneHistoryRow() async throws {
        let server = try fakeServer()
        try await server.script(LibreTranslateFixtures.standardBootRoutes(detectedLanguage: "es"))
        try seedSettings(.libreTranslateEnabled(endpoint: try fakeOriginString()))
        try launchApp()
        try pickLanguage(code: "es", in: "Target language")
        try waitForValue("Spanish", on: button("Target language"), "target selector")
        try enterText("Hello world", into: textView("Source text"), "source pane")
        try waitTranslatedValue("Hola mundo")
        try waitForVisible(staticText(identifier: "Ready"), "Ready status")
        try openHistoryWindow()
        try assertHistoryRowCount(1)
    }

    func testCharacterCounterAndClearButtonAppearWithNonEmptyInput() async throws {
        let server = try fakeServer()
        try await server.script(LibreTranslateFixtures.standardBootRoutes(detectedLanguage: "es"))
        try seedSettings(.libreTranslateEnabled(endpoint: try fakeOriginString()))
        try launchApp()
        try waitForVisible(textView("Source text"), "source text pane")
        try waitForHidden(button("Clear input"), "Clear input button")
        try waitForHidden(textElement(equalTo: "5 characters"), "character counter before typing")
        try enterText("Hello", into: textView("Source text"), "source pane")
        try waitForVisible(textElement(equalTo: "5 characters"), "character counter")
        try waitForEnabled(button("Clear input"), true, "Clear input button")
    }

    func testClearEmptiesInputAndOutputAndReturnsToReady() async throws {
        let server = try fakeServer()
        try await server.script(LibreTranslateFixtures.standardBootRoutes(detectedLanguage: "es"))
        try seedSettings(.libreTranslateEnabled(endpoint: try fakeOriginString()))
        try launchApp()
        try pickLanguage(code: "es", in: "Target language")
        try enterText("Hello world", into: textView("Source text"), "source pane")
        try waitTranslatedValue("Hola mundo")
        let clearButton = button("Clear input")
        try click(clearButton, "Clear input button")
        try waitForHidden(translatedValueElement("Hola mundo"), "the cleared translation text")
        try waitForHidden(clearButton, "Clear input button")
        try waitForVisible(textElement(equalTo: "Type or paste text here..."), "input placeholder")
        try waitForVisible(staticText(identifier: "Ready"), "Ready status")
    }

    func testWhitespaceOnlyInputRunsTheTranslatePassWithoutARequest() async throws {
        let server = try fakeServer()
        try await server.script(LibreTranslateFixtures.standardBootRoutes(detectedLanguage: "es"))
        try seedSettings(.libreTranslateEnabled(endpoint: try fakeOriginString()))
        try launchApp()
        try enterText("Hi", into: textView("Source text"), "source pane")
        try waitTranslatedValue("Hola mundo")
        try enterText("   ", into: textView("Source text"), "source pane")
        try waitForHidden(
            translatedValueElement("Hola mundo"),
            "output cleared by the whitespace translate pass"
        )
        try await server.script(LibreTranslateFixtures.standardBaseRoutes + [
            LibreTranslateFixtures.translateRoute(
                bodyJSON: LibreTranslateFixtures.translatedDetected(text: "Buenas noches", language: "es")
            ),
        ])
        try enterText("Hi", into: textView("Source text"), "source pane")
        try waitTranslatedValue("Buenas noches")
        let translateCalls = try await server.requestLog()
            .filter { entry in entry.path == "/translate" }
        XCTAssertEqual(translateCalls.count, 2, "whitespace input reached the provider")
        try openHistoryWindow()
        try assertHistoryRowCount(2)
    }

    func testCopyTranslationFlipsLabelAndAccessibleNameToCopied() async throws {
        let server = try fakeServer()
        try await server.script(LibreTranslateFixtures.standardBootRoutes(detectedLanguage: "es"))
        try seedSettings(.libreTranslateEnabled(endpoint: try fakeOriginString()))
        try launchApp()
        try pickLanguage(code: "es", in: "Target language")
        try enterText("Hello world", into: textView("Source text"), "source pane")
        try waitTranslatedValue("Hola mundo")
        let copyButton = button("Copy translation")
        try click(copyButton, "Copy translation button")
        let flippedCopyButton = app.buttons.matching(
            NSPredicate(
                format: "identifier == %@ AND label == %@",
                "Copy translation",
                "Copied"
            )
        ).firstMatch
        try waitForVisible(flippedCopyButton, "copy button flipped to copied")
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
        try waitForVisible(textView("Source text"), "source text pane")
        try pickLanguage(code: "es", in: "Target language")
        try enterText("Hello", into: textView("Source text"), "source pane")
        try waitForVisible(
            textElement(
                equalTo: "This file type is not supported for translation. File format not supported"
            ),
            "unsupported document type status text"
        )
    }
}
