import Foundation
import XCTest

@MainActor
final class HistoryWindowMaintenanceTests: OpenTranslateUITestCase {
    func testDeletingARowNeedsNoConfirmationAndEmptiesTheScreen() async throws {
        let server = try await bootHistorySession(sourceSelection: .auto)
        try await translateOne(server: server)
        openHistoryWindow()
        assertHistoryRowCount(1)
        click(button("Delete entry"), "Delete entry button")
        waitForVisible(
            textElement(equalTo: "No translation history yet"),
            "history empty state after delete"
        )
        assertHistoryRowCount(0)
        waitForHidden(button("Clear all history"), "Clear All button")
    }

    func testADeletedRowStaysDeletedAcrossAnAppRestart() async throws {
        let server = try await bootHistorySession(sourceSelection: .auto)
        try await translateOne(server: server)
        openHistoryWindow()
        assertHistoryRowCount(1)
        click(button("Delete entry"), "Delete entry button")
        waitForVisible(
            textElement(equalTo: "No translation history yet"),
            "history empty state after delete"
        )
        assertHistoryRowCount(0)
        try restartApp()
        openHistoryWindow()
        waitForVisible(
            textElement(equalTo: "No translation history yet"),
            "history empty state after restart"
        )
        assertHistoryRowCount(0)
    }

    func testClearAllWipesEveryRowAtOnceAndTheEmptyStateSurvivesRestart() async throws {
        let server = try await bootHistorySession(sourceSelection: .auto)
        try await translateOne(server: server)
        try await runTranslation(
            server: server,
            baseRoutes: LibreTranslateFixtures.wideBaseRoutes,
            bodyJSON: LibreTranslateFixtures.translatedGuauDetectedSpanish,
            text: "dog"
        )
        waitTranslatedValue("Guau")
        openHistoryWindow()
        assertHistoryRowCount(2)
        click(button("Clear all history"), "Clear All button")
        waitForVisible(
            textElement(equalTo: "No translation history yet"),
            "history empty state after Clear All"
        )
        assertHistoryRowCount(0)
        waitForHidden(button("Clear all history"), "Clear All button")
        try restartApp()
        openHistoryWindow()
        waitForVisible(
            textElement(equalTo: "No translation history yet"),
            "history empty state after restart"
        )
        assertHistoryRowCount(0)
    }

    func testReopenInEditorLoadsAnExplicitSourceRowIntoThePanesAndThePair() async throws {
        let server = try await bootHistorySession(sourceSelection: .explicit(code: "en"))
        try await runTranslation(
            server: server,
            baseRoutes: LibreTranslateFixtures.wideBaseRoutes,
            bodyJSON: LibreTranslateFixtures.translatedHolaWithoutDetection,
            text: "Hello"
        )
        waitTranslatedValue("Hola")
        click(button("Clear input"), "Clear input button")
        waitForHidden(translatedValueElement("Hola"), "output after clear")
        pickLanguage(code: "es", in: "Target language")
        try await runTranslation(
            server: server,
            baseRoutes: LibreTranslateFixtures.wideBaseRoutes,
            bodyJSON: LibreTranslateFixtures.translatedHolaWithoutDetection,
            text: "Hello"
        )
        waitTranslatedValue("Hola")
        try await runTranslation(
            server: server,
            baseRoutes: LibreTranslateFixtures.wideBaseRoutes,
            bodyJSON: LibreTranslateFixtures.translatedGuauWithoutDetection,
            text: "Cat"
        )
        waitTranslatedValue("Guau")
        openHistoryWindow()
        assertHistoryRowCount(3)
        waitForVisible(
            textElement(
                containing: LibreTranslateFixtures.historyMetaLine(
                    source: "en",
                    target: "ru",
                    provider: "libretranslate"
                )
            ),
            "oldest row meta line"
        )
        click(
            rowButton(boundBy: 2, identifier: "Reopen in editor"),
            "Reopen in editor button of the oldest row"
        )
        waitForHidden(historyWindow, "History window after reopen")
        waitForValue("Hello", on: textView("Source text"), "source pane after reopen")
        waitTranslatedValue("Hola")
        waitForValue("English", on: button("Source language"), "source selector after reopen")
        waitForValue("Russian", on: button("Target language"), "target selector after reopen")
    }

    func testAnAutoDetectedRowWithoutDetectionStillReopensItsTexts() async throws {
        let server = try await bootHistorySession(sourceSelection: .auto)
        try await runTranslation(
            server: server,
            baseRoutes: LibreTranslateFixtures.wideBaseRoutes,
            bodyJSON: LibreTranslateFixtures.translatedHolaWithoutDetection,
            text: "Hello"
        )
        waitTranslatedValue("Hola")
        try await runTranslation(
            server: server,
            baseRoutes: LibreTranslateFixtures.wideBaseRoutes,
            bodyJSON: LibreTranslateFixtures.translatedGuauWithoutDetection,
            text: "Cat"
        )
        waitTranslatedValue("Guau")
        openHistoryWindow()
        assertHistoryRowCount(2)
        waitForVisible(
            textElement(
                containing: LibreTranslateFixtures.historyMetaLine(
                    source: "auto",
                    target: "ru",
                    provider: "libretranslate"
                )
            ),
            "auto source meta line"
        )
        click(
            rowButton(boundBy: 1, identifier: "Reopen in editor"),
            "Reopen in editor button of the older row"
        )
        waitForHidden(historyWindow, "History window after reopen")
        waitForValue("Hello", on: textView("Source text"), "source pane after reopen")
        waitTranslatedValue("Hola")
    }

    func testRowsSurviveAnAppRestartAndTheRowControlsComeBack() async throws {
        let server = try await bootHistorySession(sourceSelection: .auto)
        try await translateOne(server: server)
        try restartApp()
        openHistoryWindow()
        assertHistoryRowCount(1)
        waitForVisible(button("Clear all history"), "Clear All button")
        waitForVisible(button("Reopen in editor"), "Reopen in editor button")
    }

    func testTheSearchQueryIsViewStateOnlyAndIsGoneAfterARestart() async throws {
        let server = try await bootHistorySession(sourceSelection: .auto)
        try await translateOne(server: server)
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
        try restartApp()
        openHistoryWindow()
        assertHistoryRowCount(2)
        waitForEmptyValue(on: textField("Search history"), "history search field")
        waitForHidden(textElement(containing: "No results for"), "quoted no-results line")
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

    private func translateOne(server: FakeTranslationServer) async throws {
        try await runTranslation(
            server: server,
            baseRoutes: LibreTranslateFixtures.wideBaseRoutes,
            bodyJSON: LibreTranslateFixtures.translatedHolaDetectedSpanish,
            text: "cat food"
        )
        waitTranslatedValue("Hola")
    }
}
