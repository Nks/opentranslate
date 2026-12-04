import Foundation
import XCTest

@MainActor
final class SettingsGeneralTabTests: OpenTranslateUITestCase {
    func testSettingsOpensOnGeneralWithTabsAndSchemaDefaults() throws {
        try seedSettings(.noProviders())
        try launchApp()
        try openSettings()
        for title in Self.settingsTabTitles {
            try waitForVisible(anyElement(identifier: title), "settings tab \(title)")
        }
        try waitForValue("System", on: popupButton("Theme"), "theme picker")
        try waitForValue("350", on: textField("Debounce milliseconds"), "debounce field")
        try waitForValue(
            "Keep forever",
            on: popupButton("History retention mode"),
            "retention picker"
        )
        let historySwitch = toggleElement("Translation history")
        try waitForVisible(historySwitch, "translation history switch")
        XCTAssertTrue(historySwitch.isEnabled)
        try waitForHidden(textElement(equalTo: "Saved"), "Saved notice before any change")
    }

    func testThemeDarkSavesAtOnceAndSurvivesRestart() throws {
        try seedSettings(.noProviders())
        try launchApp()
        try openSettings()
        try selectOption("Dark", in: "Theme", "theme picker")
        try waitSaved()
        try restartApp()
        try openSettings()
        try waitForValue("Dark", on: popupButton("Theme"), "theme picker after restart")
    }

    func testDebounceAboveClampIsRefusedNamesThePathAndStoresNothing() throws {
        try seedSettings(.noProviders())
        try launchApp()
        try openSettings()
        let debounceField = textField("Debounce milliseconds")
        try settingsEnterText(
            "6000",
            into: debounceField,
            "debounce field"
        )
        debounceField.typeText("\r")
        try waitForVisible(
            saveMessageContaining("Invalid settings update at app.debounceMs"),
            "debounce rejection message"
        )
        try restartApp()
        try openSettings()
        try waitForValue(
            "350",
            on: textField("Debounce milliseconds"),
            "debounce field after restart"
        )
    }

    func testDebounceWithinClampSavesAndPersistsAcrossRestart() throws {
        try seedSettings(.noProviders())
        try launchApp()
        try openSettings()
        let debounceField = textField("Debounce milliseconds")
        try settingsEnterText("500", into: debounceField, "debounce field")
        debounceField.typeText("\r")
        try waitSaved()
        try assertSettingsFileDebounce(500)
        try restartApp()
        try openSettings()
        do {
            try waitForValue(
                "500",
                on: textField("Debounce milliseconds"),
                "debounce field after restart"
            )
        } catch let failure as UIStepFailure {
            throw UIStepFailure(
                message: "\(failure.message); \(settingsFileDebounceDiagnostic())"
            )
        }
    }

    private func settingsFileDebounceDiagnostic() -> String {
        let settingsURL = (try? testDataDirectory)?.appendingPathComponent("settings.json")
        guard let settingsURL, let data = try? Data(contentsOf: settingsURL) else {
            return "settings file after restart: no file"
        }
        do {
            let root = try JSONSerialization.jsonObject(with: data)
            guard let app = (root as? [String: Any])?["app"] as? [String: Any] else {
                return "settings file after restart: no app section"
            }
            guard let debounceMs = app["debounceMs"] else {
                return "settings file after restart: no debounceMs key"
            }
            return "settings file after restart: debounceMs \(debounceMs)"
        } catch {
            return "settings file after restart: parse error \(error)"
        }
    }

    func testHistoryRetentionChoicePersistsAcrossRestart() throws {
        try seedSettings(.noProviders())
        try launchApp()
        try openSettings()
        try selectOption("Last 100 entries", in: "History retention mode", "retention picker")
        try waitSaved()
        try restartApp()
        try openSettings()
        try waitForValue(
            "Last 100 entries",
            on: popupButton("History retention mode"),
            "retention picker after restart"
        )
        try selectOption("Last 30 days", in: "History retention mode", "retention picker")
        try waitForValue(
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
        try openSettings()
        try settingsClick(toggleElement("Translation history"), "translation history switch")
        try waitSaved()
        try closeSettings()
        try enterText("cat food", into: textView("Source text"), "source pane")
        try waitTranslatedValue("Hola")
        try openHistoryWindow()
        try assertHistoryRowCount(0)
        try waitForVisible(
            textElement(equalTo: "No translation history yet"),
            "history empty state"
        )
    }

    private func assertSettingsFileDebounce(
        _ expected: UInt64,
        file: StaticString = #filePath,
        line: UInt = #line
    ) throws {
        let settingsURL = try testDataDirectory.appendingPathComponent("settings.json")
        guard FileManager.default.fileExists(atPath: settingsURL.path) else {
            throw UIStepFailure(
                message: "settings.json missing from the test data directory after the Saved notice",
                file: file,
                line: line
            )
        }
        let root = try JSONSerialization.jsonObject(with: Data(contentsOf: settingsURL))
        guard let app = (root as? [String: Any])?["app"] as? [String: Any] else {
            throw UIStepFailure(
                message: "settings.json held no app section after the Saved notice",
                file: file,
                line: line
            )
        }
        let storedDebounce = app["debounceMs"] as? UInt64
        guard storedDebounce == expected else {
            throw UIStepFailure(
                message: "settings.json debounceMs after the Saved notice was "
                    + "\(String(describing: storedDebounce)), expected \(expected)",
                file: file,
                line: line
            )
        }
    }
}
