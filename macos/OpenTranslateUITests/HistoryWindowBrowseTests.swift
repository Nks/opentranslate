import Foundation
import XCTest

@MainActor
final class HistoryWindowBrowseTests: OpenTranslateUITestCase {
    func testEmptyHistoryShowsCopyHidesClearAllAndCloses() throws {
        try seedSettings(.noProviders())
        try launchApp()
        openHistoryWindow()
        waitForVisible(
            textElement(equalTo: "No translation history yet"),
            "history empty state"
        )
        waitForHidden(button("Clear all history"), "Clear All button")
        waitForVisible(textField("Search history"), "history search field")
        closeHistoryWindow()
        waitForVisible(mainWindow, "main window after closing history")
    }

    func testSuccessfulTranslationAppearsAsRowWithMetaLineAndControls() async throws {
        let server = try await bootHistorySession(sourceSelection: .auto)
        try await runTranslation(
            server: server,
            baseRoutes: LibreTranslateFixtures.wideBaseRoutes,
            bodyJSON: LibreTranslateFixtures.translatedHolaDetectedSpanish,
            text: "cat food"
        )
        waitTranslatedValue("Hola")
        openHistoryWindow()
        assertHistoryRowCount(1)
        waitForVisible(
            textElement(
                containing: LibreTranslateFixtures.historyMetaLine(
                    source: "es",
                    target: "ru",
                    provider: "libretranslate"
                )
            ),
            "history meta line"
        )
        waitForVisible(textElement(equalTo: "cat food"), "entry source text")
        waitForVisible(
            textElement(equalTo: "Hola", excludingIdentifier: "Translated text"),
            "entry translated text"
        )
        waitForHidden(
            textElement(equalTo: "No translation history yet"),
            "history empty state"
        )
        let reopenButton = button("Reopen in editor")
        waitForVisible(reopenButton, "Reopen in editor button")
        XCTAssertEqual(reopenButton.title, "Open")
        let deleteButton = button("Delete entry")
        waitForVisible(deleteButton, "Delete entry button")
        XCTAssertEqual(deleteButton.title, "Delete")
        let clearButton = button("Clear all history")
        waitForVisible(clearButton, "Clear all history button")
        XCTAssertEqual(clearButton.title, "Clear All")
    }

    func testSearchingAMatchingSubstringNarrowsTheListToOneRow() async throws {
        let server = try await bootHistorySession(sourceSelection: .auto)
        try await runTwoTranslations(server: server)
        openHistoryWindow()
        assertHistoryRowCount(2)
        enterText("cat", into: textField("Search history"), "history search field")
        assertHistoryRowCount(1)
        waitForVisible(textElement(equalTo: "cat food"), "matching entry source text")
    }

    func testASearchWithNoMatchShowsQuotedNoResultsLineAndHidesClearAll() async throws {
        let server = try await bootHistorySession(sourceSelection: .auto)
        try await runTranslation(
            server: server,
            baseRoutes: LibreTranslateFixtures.wideBaseRoutes,
            bodyJSON: LibreTranslateFixtures.translatedHolaDetectedSpanish,
            text: "cat food"
        )
        waitTranslatedValue("Hola")
        openHistoryWindow()
        assertHistoryRowCount(1)
        enterText("zzz", into: textField("Search history"), "history search field")
        waitForVisible(textElement(equalTo: "No results for \"zzz\""), "quoted no-results line")
        assertHistoryRowCount(0)
        waitForHidden(button("Clear all history"), "Clear All button")
    }

    func testAWhitespaceOnlyQueryReloadsTheFullList() async throws {
        let server = try await bootHistorySession(sourceSelection: .auto)
        try await runTwoTranslations(server: server)
        openHistoryWindow()
        enterText("zzz", into: textField("Search history"), "history search field")
        waitForVisible(textElement(equalTo: "No results for \"zzz\""), "quoted no-results line")
        assertHistoryRowCount(0)
        enterText(" ", into: textField("Search history"), "history search field")
        assertHistoryRowCount(2)
        waitForHidden(textElement(containing: "No results for"), "quoted no-results line")
    }

    func testSearchMatchesTranslatedTextAndFoldsASCIICase() async throws {
        let server = try await bootHistorySession(sourceSelection: .auto)
        try await runTranslation(
            server: server,
            baseRoutes: LibreTranslateFixtures.wideBaseRoutes,
            bodyJSON: LibreTranslateFixtures.translatedHolaDetectedSpanish,
            text: "cat food"
        )
        waitTranslatedValue("Hola")
        openHistoryWindow()
        assertHistoryRowCount(1)
        enterText("zzz", into: textField("Search history"), "history search field")
        waitForVisible(textElement(equalTo: "No results for \"zzz\""), "quoted no-results line")
        assertHistoryRowCount(0)
        enterText("hola", into: textField("Search history"), "history search field")
        assertHistoryRowCount(1)
    }

    func testPercentAndUnderscoreInQueriesAreMatchedAsPlainCharacters() async throws {
        let server = try await bootHistorySession(sourceSelection: .auto)
        try await runTranslation(
            server: server,
            baseRoutes: LibreTranslateFixtures.wideBaseRoutes,
            bodyJSON: LibreTranslateFixtures.translatedDetected(text: "Descuento", language: "es"),
            text: "50% off"
        )
        waitTranslatedValue("Descuento")
        try await runTranslation(
            server: server,
            baseRoutes: LibreTranslateFixtures.wideBaseRoutes,
            bodyJSON: LibreTranslateFixtures.translatedGuauDetectedSpanish,
            text: "dog"
        )
        waitTranslatedValue("Guau")
        openHistoryWindow()
        assertHistoryRowCount(2)
        enterText("zzz", into: textField("Search history"), "history search field")
        waitForVisible(textElement(equalTo: "No results for \"zzz\""), "quoted no-results line")
        assertHistoryRowCount(0)
        enterText("%", into: textField("Search history"), "history search field")
        assertHistoryRowCount(1)
        waitForVisible(textElement(equalTo: "50% off"), "row whose source contains a percent sign")
        waitForHidden(textElement(equalTo: "dog"), "row whose source lacks a percent sign")
        enterText("_", into: textField("Search history"), "history search field")
        waitForVisible(textElement(equalTo: "No results for \"_\""), "quoted no-results line")
        assertHistoryRowCount(0)
    }

    private func bootHistorySession(
        sourceSelection: SettingsSeed.SourceSelection
    ) async throws -> FakeTranslationServer {
        let server = try fakeServer()
        try await server.script(LibreTranslateFixtures.wideBaseRoutes)
        let origin = try fakeOriginString()
        try seedSettings(.libreHistorySession(endpoint: origin, sourceSelection: sourceSelection))
        try launchApp()
        waitForVisible(textView("Source text"), "source text pane")
        return server
    }

    private func runTwoTranslations(server: FakeTranslationServer) async throws {
        try await runTranslation(
            server: server,
            baseRoutes: LibreTranslateFixtures.wideBaseRoutes,
            bodyJSON: LibreTranslateFixtures.translatedHolaDetectedSpanish,
            text: "cat food"
        )
        waitTranslatedValue("Hola")
        try await runTranslation(
            server: server,
            baseRoutes: LibreTranslateFixtures.wideBaseRoutes,
            bodyJSON: LibreTranslateFixtures.translatedGuauDetectedSpanish,
            text: "dog"
        )
        waitTranslatedValue("Guau")
    }
}
