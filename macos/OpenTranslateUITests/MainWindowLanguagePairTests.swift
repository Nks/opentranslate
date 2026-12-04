import Foundation
import XCTest

@MainActor
final class MainWindowLanguagePairTests: OpenTranslateUITestCase {
    func testSwapButtonDisabledWhileSourceIsAutoDetect() async throws {
        let server = try fakeServer()
        try await server.script(LibreTranslateFixtures.standardBootRoutes(detectedLanguage: "es"))
        try seedSettings(.libreTranslateEnabled(endpoint: try fakeOriginString()))
        try launchApp()
        try waitForValue("Auto Detect", on: button("Source language"), "source selector")
        try waitForEnabled(button("Swap languages"), false, "swap control")
    }

    func testSwapExchangesCodesAndMovesOutputIntoInput() async throws {
        let server = try fakeServer()
        try await server.script(LibreTranslateFixtures.standardBootRoutes(detectedLanguage: "en"))
        try seedSettings(.libreTranslateEnabled(endpoint: try fakeOriginString()))
        try launchApp()
        try pickLanguage(code: "en", in: "Source language")
        try pickLanguage(code: "es", in: "Target language")
        try waitForEnabled(button("Swap languages"), true, "swap control")
        try enterText("Hello world", into: textView("Source text"), "source pane")
        try waitTranslatedValue("Hola mundo")
        try await server.script(LibreTranslateFixtures.standardBaseRoutes + [
            LibreTranslateFixtures.translateRoute(
                bodyJSON: LibreTranslateFixtures.translatedDetected(text: "Buenas noches", language: "en")
            ),
        ])
        try click(button("Swap languages"), "Swap languages button")
        try waitForValue("Spanish", on: button("Source language"), "source selector after swap")
        try waitForValue("English", on: button("Target language"), "target selector after swap")
        try waitForValue("Hola mundo", on: textView("Source text"), "source pane value after swap")
        try waitTranslatedValue("Buenas noches")
        try waitForVisible(staticText(identifier: "Ready"), "Ready status")
        try openHistoryWindow()
        try assertHistoryRowCount(2)
    }

    func testAutoDetectIsFirstSourceItemAndReselectable() async throws {
        let server = try fakeServer()
        try await server.script(LibreTranslateFixtures.standardBootRoutes(detectedLanguage: "es"))
        try seedSettings(.libreTranslateEnabled(endpoint: try fakeOriginString()))
        try launchApp()
        try waitForValue("Auto Detect", on: button("Source language"), "source selector")
        try click(button("Source language"), "source language selector")
        try waitForVisible(textField("Search languages..."), "language search field")
        try waitForVisible(button("__auto__"), "Auto Detect row")
        try click(button("de"), "German row in open popover")
        try waitForHidden(textField("Search languages..."), "language popover after German")
        try waitForValue("German", on: button("Source language"), "source selector")
        try pickLanguage(code: "__auto__", in: "Source language")
        try waitForValue("Auto Detect", on: button("Source language"), "source selector")
    }

    func testPickingCurrentTargetAsSourceDemotesTargetToPreviousCode() async throws {
        let server = try fakeServer()
        try await server.script(LibreTranslateFixtures.standardBootRoutes(detectedLanguage: "es"))
        try seedSettings(.libreTranslateEnabled(endpoint: try fakeOriginString()))
        try launchApp()
        try pickLanguage(code: "en", in: "Source language")
        try pickLanguage(code: "fr", in: "Target language")
        try waitForValue("French", on: button("Target language"), "target selector")
        try pickLanguage(code: "fr", in: "Source language")
        try waitForValue("French", on: button("Source language"), "source selector")
        try waitForValue("English", on: button("Target language"), "target selector demoted")
    }

    func testLanguageListSearchFiltersByNameOrCodeAndRestoresOnClear() async throws {
        let server = try fakeServer()
        try await server.script(LibreTranslateFixtures.standardBootRoutes(detectedLanguage: "es"))
        try seedSettings(.libreTranslateEnabled(endpoint: try fakeOriginString()))
        try launchApp()
        try click(button("Target language"), "target language selector")
        try waitForVisible(textField("Search languages..."), "language search field")
        try enterText("fr", into: textField("Search languages..."), "language search field")
        try waitForVisible(button("fr"), "French row")
        try waitForHidden(button("de"), "German row")
        try waitForHidden(button("es"), "Spanish row")
        try enterText("", into: textField("Search languages..."), "language search field")
        try waitForVisible(button("de"), "German row")
        try waitForVisible(button("es"), "Spanish row")
    }

    private static let emptyCatalogReasonText =
        "Active provider returned no languages \u{2014} pick another provider in Settings"

    func testProviderWithoutLanguagesShowsEmptyCatalogStateAndSendsNoTranslateRequest() async throws {
        let server = try fakeServer()
        try await server.script([
            LibreTranslateFixtures.catalogRoute(LibreTranslateFixtures.emptyCatalogJSON),
            LibreTranslateFixtures.frontendSettingsRoute,
        ])
        try seedSettings(.libreTranslateEnabled(endpoint: try fakeOriginString()))
        try launchApp()
        for selectorIdentifier in ["Source language", "Target language"] {
            try waitForValue("Provider has no languages", on: button(selectorIdentifier), "selector")
            try waitForEnabled(button(selectorIdentifier), false, "selector \(selectorIdentifier)")
        }
        try waitForHidden(textView("Source text"), "source pane")
        try waitForVisible(
            textElement(equalTo: Self.emptyCatalogReasonText),
            "empty-catalog reason"
        )
        let translateCalls = try await server.requestLog()
            .filter { entry in entry.path == "/translate" }
        XCTAssertEqual(translateCalls.count, 0, "empty catalog reached the provider")
    }

    func testExplicitPairAndHistoryRowPersistAcrossRestart() async throws {
        let server = try fakeServer()
        try await server.script(LibreTranslateFixtures.standardBootRoutes(detectedLanguage: "fr"))
        try seedSettings(.libreTranslateEnabled(endpoint: try fakeOriginString()))
        try launchApp()
        try pickLanguage(code: "fr", in: "Source language")
        try pickLanguage(code: "de", in: "Target language")
        try enterText("Bonjour", into: textView("Source text"), "source pane")
        try waitTranslatedValue("Hola mundo")
        try openHistoryWindow()
        try assertHistoryRowCount(1)
        try restartApp()
        try waitForVisible(textView("Source text"), "source text pane")
        try waitForValue("LibreTranslate", on: providerControl(), "provider control")
        try waitForValue("French", on: button("Source language"), "source selector")
        try waitForValue("German", on: button("Target language"), "target selector")
        try waitForVisible(textElement(equalTo: "Type or paste text here..."), "input placeholder")
        try waitForHidden(button("Clear input"), "Clear input button")
        try openHistoryWindow()
        try assertHistoryRowCount(1)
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
        try waitForValue("LibreTranslate", on: providerControl(), "provider control")
        try waitForValue("Auto Detect", on: button("Source language"), "source selector")
        try waitForValue("English", on: button("Target language"), "target selector")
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
        try waitForValue("English", on: button("Target language"), "target selector")
        try enterText("Hello", into: textView("Source text"), "source pane")
        try waitTranslatedValue("Hola mundo")
        try waitForValue("German", on: button("Target language"), "target selector after auto switch")
        try openHistoryWindow()
        try enterText("zzz", into: textField("Search history"), "history search field")
        try waitForVisible(
            textElement(equalTo: "No results for \"zzz\""),
            "no-results marker proving a reload ran"
        )
        try enterText(" ", into: textField("Search history"), "history search field")
        try assertHistoryRowCount(2)
        try waitForVisible(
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
