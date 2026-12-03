import Foundation
import XCTest

@MainActor
final class MainWindowLanguagePairTests: OpenTranslateUITestCase {
    func testSwapButtonDisabledWhileSourceIsAutoDetect() async throws {
        let server = try fakeServer()
        try await server.script(LibreTranslateFixtures.standardBootRoutes(detectedLanguage: "es"))
        try seedSettings(.libreTranslateEnabled(endpoint: try fakeOriginString()))
        try launchApp()
        waitForValue("Auto Detect", on: button("Source language"), "source selector")
        waitForEnabled(button("Swap languages"), false, "swap control")
    }

    func testSwapExchangesCodesAndMovesOutputIntoInput() async throws {
        let server = try fakeServer()
        try await server.script(LibreTranslateFixtures.standardBootRoutes(detectedLanguage: "en"))
        try seedSettings(.libreTranslateEnabled(endpoint: try fakeOriginString()))
        try launchApp()
        pickLanguage(code: "en", in: "Source language")
        pickLanguage(code: "es", in: "Target language")
        waitForEnabled(button("Swap languages"), true, "swap control")
        enterText("Hello world", into: textView("Source text"), "source pane")
        waitTranslatedValue("Hola mundo")
        try await server.script(LibreTranslateFixtures.standardBaseRoutes + [
            LibreTranslateFixtures.translateRoute(
                bodyJSON: LibreTranslateFixtures.translatedDetected(text: "Buenas noches", language: "en")
            ),
        ])
        click(button("Swap languages"), "Swap languages button")
        waitForValue("Spanish", on: button("Source language"), "source selector after swap")
        waitForValue("English", on: button("Target language"), "target selector after swap")
        waitForValue("Hola mundo", on: textView("Source text"), "source pane value after swap")
        waitTranslatedValue("Buenas noches")
        waitForVisible(staticText(identifier: "Ready"), "Ready status")
        openHistoryWindow()
        assertHistoryRowCount(2)
    }

    func testAutoDetectIsFirstSourceItemAndReselectable() async throws {
        let server = try fakeServer()
        try await server.script(LibreTranslateFixtures.standardBootRoutes(detectedLanguage: "es"))
        try seedSettings(.libreTranslateEnabled(endpoint: try fakeOriginString()))
        try launchApp()
        waitForValue("Auto Detect", on: button("Source language"), "source selector")
        click(button("Source language"), "source language selector")
        waitForVisible(textField("Search languages..."), "language search field")
        waitForVisible(button("__auto__"), "Auto Detect row")
        click(button("de"), "German row in open popover")
        waitForHidden(textField("Search languages..."), "language popover after German")
        waitForValue("German", on: button("Source language"), "source selector")
        pickLanguage(code: "__auto__", in: "Source language")
        waitForValue("Auto Detect", on: button("Source language"), "source selector")
    }

    func testPickingCurrentTargetAsSourceDemotesTargetToPreviousCode() async throws {
        let server = try fakeServer()
        try await server.script(LibreTranslateFixtures.standardBootRoutes(detectedLanguage: "es"))
        try seedSettings(.libreTranslateEnabled(endpoint: try fakeOriginString()))
        try launchApp()
        pickLanguage(code: "en", in: "Source language")
        pickLanguage(code: "fr", in: "Target language")
        waitForValue("French", on: button("Target language"), "target selector")
        pickLanguage(code: "fr", in: "Source language")
        waitForValue("French", on: button("Source language"), "source selector")
        waitForValue("English", on: button("Target language"), "target selector demoted")
    }

    func testLanguageListSearchFiltersByNameOrCodeAndRestoresOnClear() async throws {
        let server = try fakeServer()
        try await server.script(LibreTranslateFixtures.standardBootRoutes(detectedLanguage: "es"))
        try seedSettings(.libreTranslateEnabled(endpoint: try fakeOriginString()))
        try launchApp()
        click(button("Target language"), "target language selector")
        waitForVisible(textField("Search languages..."), "language search field")
        enterText("fr", into: textField("Search languages..."), "language search field")
        waitForVisible(button("fr"), "French row")
        waitForHidden(button("de"), "German row")
        waitForHidden(button("es"), "Spanish row")
        enterText("", into: textField("Search languages..."), "language search field")
        waitForVisible(button("de"), "German row")
        waitForVisible(button("es"), "Spanish row")
    }

    func testProviderWithoutLanguagesDisablesSelectorsShowsReasonAndSendsNoTranslateRequest() async throws {
        let server = try fakeServer()
        try await server.script([
            LibreTranslateFixtures.catalogRoute(LibreTranslateFixtures.emptyCatalogJSON),
            LibreTranslateFixtures.frontendSettingsRoute,
        ])
        try seedSettings(.libreTranslateEnabled(endpoint: try fakeOriginString()))
        try launchApp()
        for selectorIdentifier in ["Source language", "Target language"] {
            waitForValue("Provider has no languages", on: button(selectorIdentifier), "selector")
            waitForEnabled(button(selectorIdentifier), false, "selector \(selectorIdentifier)")
        }
        waitForVisible(
            textElement(
                equalTo: "Active provider returned no languages — pick another provider in Settings"
            ),
            "source pane empty-catalog placeholder"
        )
        let sourcePane = textView("Source text")
        waitForVisible(sourcePane, "source pane")
        if sourcePane.isHittable {
            sourcePane.typeText("Hello")
        }
        waitForEmptyValue(on: sourcePane, "source pane stayed empty after blocked typing")
        let translateCalls = try await server.requestLog()
            .filter { entry in entry.path == "/translate" }
        XCTAssertEqual(translateCalls.count, 0, "empty catalog reached the provider")
    }

    func testExplicitPairAndHistoryRowPersistAcrossRestart() async throws {
        let server = try fakeServer()
        try await server.script(LibreTranslateFixtures.standardBootRoutes(detectedLanguage: "fr"))
        try seedSettings(.libreTranslateEnabled(endpoint: try fakeOriginString()))
        try launchApp()
        pickLanguage(code: "fr", in: "Source language")
        pickLanguage(code: "de", in: "Target language")
        enterText("Bonjour", into: textView("Source text"), "source pane")
        waitTranslatedValue("Hola mundo")
        openHistoryWindow()
        assertHistoryRowCount(1)
        try restartApp()
        waitForVisible(textView("Source text"), "source text pane")
        waitForValue("LibreTranslate", on: providerControl(), "provider control")
        waitForValue("French", on: button("Source language"), "source selector")
        waitForValue("German", on: button("Target language"), "target selector")
        waitForVisible(textElement(equalTo: "Type or paste text here..."), "input placeholder")
        waitForHidden(button("Clear input"), "Clear input button")
        openHistoryWindow()
        assertHistoryRowCount(1)
    }

    func testUnknownSavedProviderIdFallsBackToFirstEnabledAndReconcilesPair() async throws {
        let server = try fakeServer()
        try await server.script(LibreTranslateFixtures.smallBaseRoutes)
        let origin = try fakeOriginString()
        try seedSettings(.libreTranslateActive(
            endpoint: origin,
            providerId: "deepl",
            sourceSelection: .explicit(code: "de"),
            targetLanguage: "fr"
        ))
        try launchApp()
        waitForValue("LibreTranslate", on: providerControl(), "provider control")
        waitForValue("Auto Detect", on: button("Source language"), "source selector")
        waitForValue("English", on: button("Target language"), "target selector")
    }

    func testDetectedLanguageEqualToTargetSwitchesTargetFromHistory() async throws {
        let server = try fakeServer()
        try await server.script(LibreTranslateFixtures.standardBootRoutes(detectedLanguage: "en"))
        let origin = try fakeOriginString()
        try seedSettings(.libreTranslateActive(
            endpoint: origin,
            providerId: "libretranslate",
            sourceSelection: .auto,
            targetLanguage: nil,
            targetHistory: ["de", "es"]
        ))
        try launchApp()
        waitForValue("English", on: button("Target language"), "target selector")
        enterText("Hello", into: textView("Source text"), "source pane")
        waitTranslatedValue("Hola mundo")
        waitForValue("German", on: button("Target language"), "target selector after auto switch")
        openHistoryWindow()
        enterText("zzz", into: textField("Search history"), "history search field")
        waitForVisible(
            textElement(equalTo: "No results for \"zzz\""),
            "no-results marker proving a reload ran"
        )
        enterText(" ", into: textField("Search history"), "history search field")
        assertHistoryRowCount(2)
        waitForVisible(
            textElement(
                containing: LibreTranslateFixtures.historyMetaLine(
                    source: "en",
                    target: "de",
                    provider: "libretranslate"
                )
            ),
            "row written by the auto-switched translation"
        )
    }
}
