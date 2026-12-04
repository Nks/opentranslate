import Foundation
import XCTest

@MainActor
final class HistoryWindowBrowseTests: OpenTranslateUITestCase {
    func testEmptyHistoryShowsCopyHidesClearAllAndCloses() throws {
        try seedSettings(.noProviders())
        try launchApp()
        try openHistoryWindow()
        try waitForVisible(
            textElement(equalTo: "No translation history yet"),
            "history empty state"
        )
        try waitForHidden(button("Clear all history"), "Clear All button")
        try waitForVisible(textField("Search history"), "history search field")
        try closeHistoryWindow()
        try waitForVisible(mainWindow, "main window after closing history")
    }

    func testSuccessfulTranslationAppearsAsRowWithMetaLineAndControls() async throws {
        let server = try await bootHistorySession(sourceSelection: .auto)
        try await runTranslation(
            server: server,
            baseRoutes: LibreTranslateFixtures.wideBaseRoutes,
            bodyJSON: LibreTranslateFixtures.translatedHolaDetectedSpanish,
            text: "cat food"
        )
        try waitTranslatedValue("Hola")
        try openHistoryWindow()
        try assertHistoryRowCount(1)
        try waitForVisible(
            textElement(
                containing: LibreTranslateFixtures.historyMetaLine(
                    source: "es",
                    target: "ru",
                    provider: "libretranslate"
                )
            ),
            "history meta line"
        )
        try waitForVisible(textElement(equalTo: "cat food"), "entry source text")
        try waitForVisible(
            textElement(equalTo: "Hola", excludingIdentifier: "Translated text"),
            "entry translated text"
        )
        try waitForHidden(
            textElement(equalTo: "No translation history yet"),
            "history empty state"
        )
        let reopenButton = button("Reopen in editor")
        try waitForVisible(reopenButton, "Reopen in editor button")
        XCTAssertEqual(reopenButton.label, "Open")
        let deleteButton = button("Delete entry")
        try waitForVisible(deleteButton, "Delete entry button")
        XCTAssertEqual(deleteButton.label, "Delete")
        let clearButton = button("Clear all history")
        try waitForVisible(clearButton, "Clear all history button")
        XCTAssertEqual(clearButton.label, "Clear All")
    }

    func testSearchingAMatchingSubstringNarrowsTheListToOneRow() async throws {
        let server = try await bootHistorySession(sourceSelection: .auto)
        try await runTwoTranslations(server: server)
        try openHistoryWindow()
        try assertHistoryRowCount(2)
        try enterText("cat", into: textField("Search history"), "history search field")
        try assertHistoryRowCount(1)
        try waitForVisible(textElement(equalTo: "cat food"), "matching entry source text")
    }

    func testASearchWithNoMatchShowsQuotedNoResultsLineAndHidesClearAll() async throws {
        let server = try await bootHistorySession(sourceSelection: .auto)
        try await runTranslation(
            server: server,
            baseRoutes: LibreTranslateFixtures.wideBaseRoutes,
            bodyJSON: LibreTranslateFixtures.translatedHolaDetectedSpanish,
            text: "cat food"
        )
        try waitTranslatedValue("Hola")
        try openHistoryWindow()
        try assertHistoryRowCount(1)
        try enterText("zzz", into: textField("Search history"), "history search field")
        try waitForVisible(textElement(equalTo: "No results for \"zzz\""), "quoted no-results line")
        try assertHistoryRowCount(0)
        try waitForHidden(button("Clear all history"), "Clear All button")
    }

    func testAWhitespaceOnlyQueryReloadsTheFullList() async throws {
        let server = try await bootHistorySession(sourceSelection: .auto)
        try await runTwoTranslations(server: server)
        try openHistoryWindow()
        try enterText("zzz", into: textField("Search history"), "history search field")
        try waitForVisible(textElement(equalTo: "No results for \"zzz\""), "quoted no-results line")
        try assertHistoryRowCount(0)
        try enterText(" ", into: textField("Search history"), "history search field")
        try assertHistoryRowCount(2)
        try waitForHidden(textElement(containing: "No results for"), "quoted no-results line")
    }

    func testSearchMatchesTranslatedTextAndFoldsASCIICase() async throws {
        let server = try await bootHistorySession(sourceSelection: .auto)
        try await runTranslation(
            server: server,
            baseRoutes: LibreTranslateFixtures.wideBaseRoutes,
            bodyJSON: LibreTranslateFixtures.translatedHolaDetectedSpanish,
            text: "cat food"
        )
        try waitTranslatedValue("Hola")
        try openHistoryWindow()
        try assertHistoryRowCount(1)
        try enterText("zzz", into: textField("Search history"), "history search field")
        try waitForVisible(textElement(equalTo: "No results for \"zzz\""), "quoted no-results line")
        try assertHistoryRowCount(0)
        try enterText("hola", into: textField("Search history"), "history search field")
        try assertHistoryRowCount(1)
    }

    func testPercentAndUnderscoreInQueriesAreMatchedAsPlainCharacters() async throws {
        let server = try await bootHistorySession(sourceSelection: .auto)
        try await runTranslation(
            server: server,
            baseRoutes: LibreTranslateFixtures.wideBaseRoutes,
            bodyJSON: LibreTranslateFixtures.translatedDetected(text: "Descuento", language: "es"),
            text: "50% off"
        )
        try waitTranslatedValue("Descuento")
        try await runTranslation(
            server: server,
            baseRoutes: LibreTranslateFixtures.wideBaseRoutes,
            bodyJSON: LibreTranslateFixtures.translatedGuauDetectedSpanish,
            text: "dog"
        )
        try waitTranslatedValue("Guau")
        try openHistoryWindow()
        try assertHistoryRowCount(2)
        try enterText("zzz", into: textField("Search history"), "history search field")
        try waitForVisible(textElement(equalTo: "No results for \"zzz\""), "quoted no-results line")
        try assertHistoryRowCount(0)
        try enterText("%", into: textField("Search history"), "history search field")
        try assertHistoryRowCount(1)
        try waitForVisible(textElement(equalTo: "50% off"), "row whose source contains a percent sign")
        try waitForHidden(textElement(equalTo: "dog"), "row whose source lacks a percent sign")
        try enterText("_", into: textField("Search history"), "history search field")
        try waitForVisible(textElement(equalTo: "No results for \"_\""), "quoted no-results line")
        try assertHistoryRowCount(0)
    }

    private func bootHistorySession(
        sourceSelection: SettingsSeed.SourceSelection
    ) async throws -> FakeTranslationServer {
        let server = try fakeServer()
        try await server.script(LibreTranslateFixtures.wideBaseRoutes)
        let origin = try fakeOriginString()
        try seedSettings(.libreHistorySession(endpoint: origin, sourceSelection: sourceSelection))
        try launchApp()
        try waitForVisible(textView("Source text"), "source text pane")
        return server
    }

    private func runTwoTranslations(server: FakeTranslationServer) async throws {
        try await runTranslation(
            server: server,
            baseRoutes: LibreTranslateFixtures.wideBaseRoutes,
            bodyJSON: LibreTranslateFixtures.translatedHolaDetectedSpanish,
            text: "cat food"
        )
        try waitTranslatedValue("Hola")
        try await runTranslation(
            server: server,
            baseRoutes: LibreTranslateFixtures.wideBaseRoutes,
            bodyJSON: LibreTranslateFixtures.translatedGuauDetectedSpanish,
            text: "dog"
        )
        try waitTranslatedValue("Guau")
    }
}
