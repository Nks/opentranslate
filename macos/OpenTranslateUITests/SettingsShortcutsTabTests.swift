import Foundation
import XCTest

@MainActor
final class SettingsShortcutsTabTests: OpenTranslateUITestCase {
    private static let defaultChordText = "\u{2318}+C+C"
    private static let recordingPromptText = "Type the shortcut\u{2026} (Esc to cancel)"
    private static let committedChordText = "\u{2303}+\u{21E7}+K+K"
    private static let helpText =
        "Click the field, then press the key combination you want. "
        + "The shortcut is always the same key pressed twice."
    private static let missingModifierText =
        "Shortcut must include at least one modifier (\u{2318}, \u{2303}, \u{2325}, or \u{21E7})."
    private static let emptyShortcutText =
        "Shortcut can't be empty. Record a new shortcut or keep the current one."

    private var recorder: XCUIElement {
        button("Quick translate shortcut")
    }

    private func openShortcutsTab() throws {
        try seedSettings(.noProviders())
        try launchApp()
        try openSettings()
        try openSettingsTab("Shortcuts")
    }

    func testShortcutsTabShowsHelpTextDefaultChordClearAndEnableControls() throws {
        try openShortcutsTab()
        try waitForVisible(textElement(equalTo: Self.helpText), "shortcuts help text")
        try waitForValue(Self.defaultChordText, on: recorder, "recorder button")
        try waitForVisible(button("Clear shortcut"), "Clear shortcut button")
        try waitForVisible(
            toggleElement("Enable quick translate"),
            "quick translate switch"
        )
    }

    func testRecorderEntersRecordingModeAndEscapeCancelsWithoutSaving() throws {
        try openShortcutsTab()
        try settingsClick(recorder, "recorder button")
        try waitForValue(Self.recordingPromptText, on: recorder, "recorder button recording")
        try waitForVisible(button("Cancel recording"), "Cancel recording button")
        app.typeKey(.escape, modifierFlags: [])
        try waitForValue(Self.defaultChordText, on: recorder, "recorder button after Escape")
        try waitForHidden(button("Cancel recording"), "Cancel recording button after Escape")
        try waitForHidden(anyElement(identifier: "Save message"), "Saved notice after cancelled recording")
    }

    func testBareKeyDuringRecordingReportsModifierErrorAndControlShiftKTwiceCommits() throws {
        try openShortcutsTab()
        try settingsClick(recorder, "recorder button")
        try waitForValue(Self.recordingPromptText, on: recorder, "recorder button recording")
        app.typeKey(XCUIKeyboardKey(rawValue: "k"), modifierFlags: [])
        try waitForVisible(textElement(equalTo: Self.missingModifierText), "missing modifier alert")
        try click(alertButton("OK"), "alert OK button")
        try waitForValue(Self.recordingPromptText, on: recorder, "recorder button still recording")
        app.typeKey(XCUIKeyboardKey(rawValue: "k"), modifierFlags: [.control, .shift])
        app.typeKey(XCUIKeyboardKey(rawValue: "k"), modifierFlags: [.control, .shift])
        try waitSaved()
        try waitForValue(Self.committedChordText, on: recorder, "recorder button after commit")
    }

    func testClearShortcutCannotClearAndKeepsTheOldChord() throws {
        try openShortcutsTab()
        try waitForValue(Self.defaultChordText, on: recorder, "recorder button before clearing")
        try settingsClick(button("Clear shortcut"), "Clear shortcut button")
        try waitForVisible(textElement(equalTo: Self.emptyShortcutText), "empty shortcut alert")
        try click(alertButton("OK"), "alert OK button")
        try waitForValue(Self.defaultChordText, on: recorder, "recorder button after refused clear")
        try waitForHidden(anyElement(identifier: "Save message"), "Saved notice after refused clear")
    }
}
