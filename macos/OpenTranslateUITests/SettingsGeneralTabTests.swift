import Foundation
import XCTest

@MainActor
final class SettingsGeneralTabTests: OpenTranslateUITestCase {
    func testSettingsOpensOnGeneralWithTabsAndSchemaDefaults() throws {
        try seedSettings(.noProviders())
        try launchApp()
        openSettings()
        for title in Self.settingsTabTitles {
            waitForVisible(anyElement(identifier: title), "settings tab \(title)")
        }
        waitForValue("System", on: popupButton("Theme"), "theme picker")
        waitForValue("350", on: textField("Debounce milliseconds"), "debounce field")
        waitForValue("Keep forever", on: popupButton("History retention mode"), "retention picker")
        let historySwitch = toggleElement("Translation history")
        waitForVisible(historySwitch, "translation history switch")
        XCTAssertTrue(historySwitch.isEnabled)
        waitForHidden(textElement(equalTo: "Saved"), "Saved notice before any change")
    }

    func testThemeDarkSavesAtOnceAndSurvivesRestart() throws {
        try seedSettings(.noProviders())
        try launchApp()
        openSettings()
        selectOption("Dark", in: "Theme", "theme picker")
        waitSaved()
        try restartApp()
        openSettings()
        waitForValue("Dark", on: popupButton("Theme"), "theme picker after restart")
    }

    func testDebounceAboveClampIsRefusedNamesThePathAndStoresNothing() throws {
        try seedSettings(.noProviders())
        try launchApp()
        openSettings()
        let debounceField = textField("Debounce milliseconds")
        settingsEnterText(
            "6000",
            into: debounceField,
            "debounce field"
        )
        debounceField.typeText("\r")
        waitForVisible(
            saveMessageContaining("Invalid settings update at app.debounceMs"),
            "debounce rejection message"
        )
        try restartApp()
        openSettings()
        waitForValue("350", on: textField("Debounce milliseconds"), "debounce field after restart")
    }

    func testDebounceWithinClampSavesAndPersistsAcrossRestart() throws {
        try seedSettings(.noProviders())
        try launchApp()
        openSettings()
        let debounceField = textField("Debounce milliseconds")
        settingsEnterText("500", into: debounceField, "debounce field")
        debounceField.typeText("\r")
        waitSaved()
        try assertSettingsFileDebounce(500)
        try restartApp()
        openSettings()
        waitForValue("500", on: textField("Debounce milliseconds"), "debounce field after restart")
    }

    func testHistoryRetentionChoicePersistsAcrossRestart() throws {
        try seedSettings(.noProviders())
        try launchApp()
        openSettings()
        selectOption("Last 100 entries", in: "History retention mode", "retention picker")
        waitSaved()
        try restartApp()
        openSettings()
        waitForValue(
            "Last 100 entries",
            on: popupButton("History retention mode"),
            "retention picker after restart"
        )
        selectOption("Last 30 days", in: "History retention mode", "retention picker")
        waitForValue(
            "Last 30 days",
            on: popupButton("History retention mode"),
            "retention picker after second change"
        )
    }

    func testDisablingHistoryStopsLaterSuccessfulTranslationsWritingRows() async throws {
        let server = try fakeServer()
        try await server.script(
            LibreTranslateFixtures.wideBaseRoutes + [
                LibreTranslateFixtures.translateRoute(
                    bodyJSON: LibreTranslateFixtures.translatedHolaDetectedSpanish
                ),
            ]
        )
        try seedSettings(.libreTranslateActive(
            endpoint: try fakeOriginString(),
            providerId: "libretranslate",
            sourceSelection: .auto,
            targetLanguage: "ru"
        ))
        try launchApp()
        openSettings()
        settingsClick(toggleElement("Translation history"), "translation history switch")
        waitSaved()
        closeSettings()
        enterText("cat food", into: textView("Source text"), "source pane")
        waitTranslatedValue("Hola")
        openHistoryWindow()
        assertHistoryRowCount(0)
        waitForVisible(textElement(equalTo: "No translation history yet"), "history empty state")
    }

    private func assertSettingsFileDebounce(
        _ expected: UInt64,
        file: StaticString = #filePath,
        line: UInt = #line
    ) throws {
        let settingsURL = try testDataDirectory.appendingPathComponent("settings.json")
        guard FileManager.default.fileExists(atPath: settingsURL.path) else {
            XCTFail(
                "settings.json missing from the test data directory after the Saved notice",
                file: file,
                line: line
            )
            return
        }
        let root = try JSONSerialization.jsonObject(with: Data(contentsOf: settingsURL))
        guard let app = (root as? [String: Any])?["app"] as? [String: Any] else {
            XCTFail(
                "settings.json held no app section after the Saved notice",
                file: file,
                line: line
            )
            return
        }
        XCTAssertEqual(
            app["debounceMs"] as? UInt64,
            expected,
            "settings.json debounceMs in the test data directory after the Saved notice",
            file: file,
            line: line
        )
    }
}
