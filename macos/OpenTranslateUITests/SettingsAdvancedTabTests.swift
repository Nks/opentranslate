import Foundation
import XCTest

@MainActor
final class SettingsAdvancedTabTests: OpenTranslateUITestCase {
    private static let resetHelperText =
        "Erases saved settings. Translation history and keys in the Keychain are kept."
    private static let resetNoticeText =
        "Settings reset. Settings cleared. History and Keychain keys were not affected."
    private static let resetDialogBodyText =
        "This erases the settings saved on this Mac, including cached languages and "
        + "the last-used provider. Translation history and keys in the Keychain are "
        + "not affected."

    private var timeoutField: XCUIElement {
        textField("Request timeout")
    }

    private func openAdvancedTab() throws {
        try openSettings()
        try openSettingsTab("Advanced")
    }

    func testAdvancedTabNamesResetScopeAndRefusesZeroTimeout() throws {
        try seedSettings(.noProviders())
        try launchApp()
        try openAdvancedTab()
        try waitForVisible(textElement(equalTo: Self.resetHelperText), "reset helper text")
        try waitForValue("15000", on: timeoutField, "request timeout field")
        try settingsEnterText("0", into: timeoutField, "request timeout field")
        timeoutField.typeText("\r")
        try waitForVisible(
            saveMessageContaining("Invalid settings update at app.advanced.requestTimeoutMs"),
            "zero timeout rejection"
        )
        try restartApp()
        try openAdvancedTab()
        try waitForValue("15000", on: timeoutField, "request timeout field after restart")
    }

    func testResetDialogCancelLeavesTheSettingsAlone() throws {
        try seedSettings(.noProviders())
        try launchApp()
        try openSettings()
        try selectOption("Dark", in: "Theme", "theme picker")
        try waitSaved()
        try openSettingsTab("Advanced")
        try settingsClick(button("Reset all local data"), "reset button")
        let cancelBodyLine = textElement(equalTo: Self.resetDialogBodyText)
        try waitForVisible(cancelBodyLine, "reset dialog body")
        try click(alertButton("Cancel"), "reset dialog cancel button")
        try waitForHidden(cancelBodyLine, "reset dialog after cancel")
        try openSettingsTab("General")
        try waitForValue("Dark", on: popupButton("Theme"), "theme picker after cancelled reset")
    }

    func testConfirmedResetRestoresDefaultsAndKeepsHistoryAndVault() async throws {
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
        try enterText("cat food", into: textView("Source text"), "source pane")
        try waitTranslatedValue("Hola")
        try openHistoryWindow()
        try assertHistoryRowCount(1)
        try closeHistoryWindow()
        try openSettings()
        try selectOption("Dark", in: "Theme", "theme picker")
        try waitSaved()
        try settingsEnterText("500", into: textField("Debounce milliseconds"), "debounce field")
        try openSettingsTab("Providers")
        try settingsEnterText(
            "test-libre-key",
            into: secureField("libretranslate.apiKey"),
            "LibreTranslate API key field"
        )
        try openSettingsTab("Advanced")
        try settingsClick(button("Reset all local data"), "reset button")
        let confirmBodyLine = textElement(equalTo: Self.resetDialogBodyText)
        try waitForVisible(confirmBodyLine, "reset dialog body")
        try click(alertButton("Reset Settings"), "reset dialog confirm button")
        try waitForHidden(confirmBodyLine, "reset dialog after confirm")
        try waitForVisible(textElement(equalTo: Self.resetNoticeText), "reset status notice")
        try openSettingsTab("General")
        try waitForValue("System", on: popupButton("Theme"), "theme picker after reset")
        try waitForValue("350", on: textField("Debounce milliseconds"), "debounce field after reset")
        try waitForValue(
            "Keep forever",
            on: popupButton("History retention mode"),
            "retention picker after reset"
        )
        try openSettingsTab("Providers")
        try waitForVisible(
            anyElement(identifier: "libretranslate.stored"),
            "Stored badge after reset"
        )
        try closeSettings()
        try openHistoryWindow()
        try assertHistoryRowCount(1)
    }
}
