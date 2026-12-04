import Foundation
import XCTest

@MainActor
final class HistoryWindowMaintenanceTests: OpenTranslateUITestCase {
    func testDeletingARowNeedsNoConfirmationAndEmptiesTheScreen() async throws {
        let server = try await bootHistorySession(sourceSelection: .auto)
        try await translateOne(server: server)
        try openHistoryWindow()
        try assertHistoryRowCount(1)
        try click(button("Delete entry"), "Delete entry button")
        try waitForVisible(
            textElement(equalTo: "No translation history yet"),
            "history empty state after delete"
        )
        try assertHistoryRowCount(0)
        try waitForHidden(button("Clear all history"), "Clear All button")
    }

    func testADeletedRowStaysDeletedAcrossAnAppRestart() async throws {
        let server = try await bootHistorySession(sourceSelection: .auto)
        try await translateOne(server: server)
        try openHistoryWindow()
        try assertHistoryRowCount(1)
        try click(button("Delete entry"), "Delete entry button")
        try waitForVisible(
            textElement(equalTo: "No translation history yet"),
            "history empty state after delete"
        )
        try assertHistoryRowCount(0)
        try restartApp()
        try openHistoryWindow()
        try waitForVisible(
            textElement(equalTo: "No translation history yet"),
            "history empty state after restart"
        )
        try assertHistoryRowCount(0)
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
        try waitTranslatedValue("Guau")
        try openHistoryWindow()
        try assertHistoryRowCount(2)
        try click(button("Clear all history"), "Clear All button")
        try waitForVisible(
            textElement(equalTo: "No translation history yet"),
            "history empty state after Clear All"
        )
        try assertHistoryRowCount(0)
        try waitForHidden(button("Clear all history"), "Clear All button")
        try restartApp()
        try openHistoryWindow()
        try waitForVisible(
            textElement(equalTo: "No translation history yet"),
            "history empty state after restart"
        )
        try assertHistoryRowCount(0)
    }

    func testReopenInEditorLoadsAnExplicitSourceRowIntoThePanesAndThePair() async throws {
        let server = try await bootHistorySession(sourceSelection: .explicit(code: "en"))
        try await runTranslation(
            server: server,
            baseRoutes: LibreTranslateFixtures.wideBaseRoutes,
            bodyJSON: LibreTranslateFixtures.translatedHolaWithoutDetection,
            text: "Hello"
        )
        try waitTranslatedValue("Hola")
        try click(button("Clear input"), "Clear input button")
        try waitForHidden(translatedValueElement("Hola"), "output after clear")
        try pickLanguage(code: "es", in: "Target language")
        try await runTranslation(
            server: server,
            baseRoutes: LibreTranslateFixtures.wideBaseRoutes,
            bodyJSON: LibreTranslateFixtures.translatedHolaWithoutDetection,
            text: "Hello"
        )
        try waitTranslatedValue("Hola")
        try await runTranslation(
            server: server,
            baseRoutes: LibreTranslateFixtures.wideBaseRoutes,
            bodyJSON: LibreTranslateFixtures.translatedGuauWithoutDetection,
            text: "Cat"
        )
        try waitTranslatedValue("Guau")
        try openHistoryWindow()
        try assertHistoryRowCount(3)
        try waitForVisible(
            textElement(
                containing: LibreTranslateFixtures.historyMetaLine(
                    source: "en",
                    target: "ru",
                    provider: "libretranslate"
                )
            ),
            "oldest row meta line"
        )
        try click(
            rowButton(boundBy: 2, identifier: "Reopen in editor"),
            "Reopen in editor button of the oldest row"
        )
        try waitForHidden(historyWindow, "History window after reopen")
        try waitForValue("Hello", on: textView("Source text"), "source pane after reopen")
        try waitTranslatedValue("Hola")
        try waitForValue("English", on: button("Source language"), "source selector after reopen")
        try waitForValue("Russian", on: button("Target language"), "target selector after reopen")
    }

    func testAnAutoDetectedRowWithoutDetectionStillReopensItsTexts() async throws {
        let server = try await bootHistorySession(sourceSelection: .auto)
        try await runTranslation(
            server: server,
            baseRoutes: LibreTranslateFixtures.wideBaseRoutes,
            bodyJSON: LibreTranslateFixtures.translatedHolaWithoutDetection,
            text: "Hello"
        )
        try waitTranslatedValue("Hola")
        try await runTranslation(
            server: server,
            baseRoutes: LibreTranslateFixtures.wideBaseRoutes,
            bodyJSON: LibreTranslateFixtures.translatedGuauWithoutDetection,
            text: "Cat"
        )
        try waitTranslatedValue("Guau")
        try openHistoryWindow()
        try assertHistoryRowCount(2)
        try waitForVisible(
            textElement(
                containing: LibreTranslateFixtures.historyMetaLine(
                    source: "auto",
                    target: "ru",
                    provider: "libretranslate"
                )
            ),
            "auto source meta line"
        )
        try click(
            rowButton(boundBy: 1, identifier: "Reopen in editor"),
            "Reopen in editor button of the older row"
        )
        try waitForHidden(historyWindow, "History window after reopen")
        try waitForValue("Hello", on: textView("Source text"), "source pane after reopen")
        try waitTranslatedValue("Hola")
    }

    func testRowsSurviveAnAppRestartAndTheRowControlsComeBack() async throws {
        let server = try await bootHistorySession(sourceSelection: .auto)
        try await translateOne(server: server)
        try restartApp()
        try openHistoryWindow()
        try assertHistoryRowCount(1)
        try waitForVisible(button("Clear all history"), "Clear All button")
        try waitForVisible(button("Reopen in editor"), "Reopen in editor button")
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
        try waitTranslatedValue("Guau")
        try openHistoryWindow()
        try assertHistoryRowCount(2)
        try enterText("zzz", into: textField("Search history"), "history search field")
        try waitForVisible(textElement(equalTo: "No results for \"zzz\""), "quoted no-results line")
        try restartApp()
        try openHistoryWindow()
        try assertHistoryRowCount(2)
        try waitForEmptyValue(on: textField("Search history"), "history search field")
        try waitForHidden(textElement(containing: "No results for"), "quoted no-results line")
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

    private func translateOne(server: FakeTranslationServer) async throws {
        try await runTranslation(
            server: server,
            baseRoutes: LibreTranslateFixtures.wideBaseRoutes,
            bodyJSON: LibreTranslateFixtures.translatedHolaDetectedSpanish,
            text: "cat food"
        )
        try waitTranslatedValue("Hola")
    }
}
