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

    private func openAdvancedTab() {
        openSettings()
        openSettingsTab("Advanced")
    }

    func testAdvancedTabNamesResetScopeAndRefusesZeroTimeout() throws {
        try seedSettings(.noProviders())
        try launchApp()
        openAdvancedTab()
        waitForVisible(textElement(equalTo: Self.resetHelperText), "reset helper text")
        waitForValue("15000", on: timeoutField, "request timeout field")
        settingsEnterText("0", into: timeoutField, "request timeout field")
        timeoutField.typeText("\r")
        waitForVisible(
            saveMessageContaining("Invalid settings update at app.advanced.requestTimeoutMs"),
            "zero timeout rejection"
        )
        try restartApp()
        openAdvancedTab()
        waitForValue("15000", on: timeoutField, "request timeout field after restart")
    }

    func testResetDialogCancelLeavesTheSettingsAlone() throws {
        try seedSettings(.noProviders())
        try launchApp()
        openSettings()
        selectOption("Dark", in: "Theme", "theme picker")
        waitSaved()
        openSettingsTab("Advanced")
        settingsClick(button("Reset all local data"), "reset button")
        let cancelBodyLine = textElement(equalTo: Self.resetDialogBodyText)
        waitForVisible(cancelBodyLine, "reset dialog body")
        click(labeledButton("Cancel"), "reset dialog cancel button")
        waitForHidden(cancelBodyLine, "reset dialog after cancel")
        openSettingsTab("General")
        waitForValue("Dark", on: popupButton("Theme"), "theme picker after cancelled reset")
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
        enterText("cat food", into: textView("Source text"), "source pane")
        waitTranslatedValue("Hola")
        openHistoryWindow()
        assertHistoryRowCount(1)
        closeHistoryWindow()
        openSettings()
        selectOption("Dark", in: "Theme", "theme picker")
        waitSaved()
        settingsEnterText("500", into: textField("Debounce milliseconds"), "debounce field")
        openSettingsTab("Providers")
        settingsEnterText(
            "test-libre-key",
            into: secureField("libretranslate.apiKey"),
            "LibreTranslate API key field"
        )
        openSettingsTab("Advanced")
        settingsClick(button("Reset all local data"), "reset button")
        let confirmBodyLine = textElement(equalTo: Self.resetDialogBodyText)
        waitForVisible(confirmBodyLine, "reset dialog body")
        click(labeledButton("Reset Settings"), "reset dialog confirm button")
        waitForHidden(confirmBodyLine, "reset dialog after confirm")
        waitForVisible(textElement(equalTo: Self.resetNoticeText), "reset status notice")
        openSettingsTab("General")
        waitForValue("System", on: popupButton("Theme"), "theme picker after reset")
        waitForValue("350", on: textField("Debounce milliseconds"), "debounce field after reset")
        waitForValue(
            "Keep forever",
            on: popupButton("History retention mode"),
            "retention picker after reset"
        )
        openSettingsTab("Providers")
        waitForVisible(
            anyElement(identifier: "libretranslate.stored"),
            "Stored badge after reset"
        )
        closeSettings()
        openHistoryWindow()
        assertHistoryRowCount(1)
    }
}
