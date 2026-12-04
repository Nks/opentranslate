import Foundation
import XCTest

@MainActor
final class SettingsShortcutsTabTests: OpenTranslateUITestCase {
    private static let defaultChordText = "\u{2318}+C+C"
    private static let recordingPromptText = "Type the shortcut\u{2026} (Esc to cancel)"
    private static let committedChordText = "\u{2303}\u{21E7}K+K"
    private static let helpText =
        "Click the field, then press the key combination you want. "
        + "The shortcut is always the same key pressed twice."
    private static let missingModifierText =
        "Shortcut must include at least one modifier (\u{2318}, \u{2303}, \u{2325}, or \u{21E7})."
    private static let emptyShortcutText =
        "Shortcut can't be empty. Record a new shortcut or keep the current one."

    private var recorder: XCUIElement {
        anyElement(identifier: "Quick translate shortcut")
    }

    private func openShortcutsTab() throws {
        try seedSettings(.noProviders())
        try launchApp()
        openSettings()
        openSettingsTab("Shortcuts")
    }

    func testShortcutsTabShowsHelpTextDefaultChordClearAndEnableControls() throws {
        try openShortcutsTab()
        waitForVisible(textElement(equalTo: Self.helpText), "shortcuts help text")
        waitForValue(Self.defaultChordText, on: recorder, "recorder button")
        waitForVisible(anyElement(identifier: "Clear shortcut"), "Clear shortcut button")
        waitForVisible(
            anyElement(identifier: "Enable quick translate"),
            "quick translate switch"
        )
    }

    func testRecorderEntersRecordingModeAndEscapeCancelsWithoutSaving() throws {
        try openShortcutsTab()
        settingsClick(recorder, "recorder button")
        waitForValue(Self.recordingPromptText, on: recorder, "recorder button recording")
        waitForVisible(anyElement(identifier: "Cancel recording"), "Cancel recording button")
        app.typeKey(.escape, modifierFlags: [])
        waitForValue(Self.defaultChordText, on: recorder, "recorder button after Escape")
        waitForHidden(anyElement(identifier: "Cancel recording"), "Cancel recording button after Escape")
        waitForHidden(anyElement(identifier: "Save message"), "Saved notice after cancelled recording")
    }

    func testBareKeyDuringRecordingReportsModifierErrorAndControlShiftKTwiceCommits() throws {
        try openShortcutsTab()
        settingsClick(recorder, "recorder button")
        waitForValue(Self.recordingPromptText, on: recorder, "recorder button recording")
        app.typeKey(XCUIKeyboardKey(rawValue: "k"), modifierFlags: [])
        waitForVisible(textElement(equalTo: Self.missingModifierText), "missing modifier alert")
        click(labeledButton("OK"), "alert OK button")
        waitForValue(Self.recordingPromptText, on: recorder, "recorder button still recording")
        app.typeKey(XCUIKeyboardKey(rawValue: "k"), modifierFlags: [.control, .shift])
        app.typeKey(XCUIKeyboardKey(rawValue: "k"), modifierFlags: [.control, .shift])
        waitSaved()
        waitForValue(Self.committedChordText, on: recorder, "recorder button after commit")
    }

    func testClearShortcutCannotClearAndKeepsTheOldChord() throws {
        try openShortcutsTab()
        waitForValue(Self.defaultChordText, on: recorder, "recorder button before clearing")
        settingsClick(anyElement(identifier: "Clear shortcut"), "Clear shortcut button")
        waitForVisible(textElement(equalTo: Self.emptyShortcutText), "empty shortcut alert")
        click(labeledButton("OK"), "alert OK button")
        waitForValue(Self.defaultChordText, on: recorder, "recorder button after refused clear")
        waitForHidden(anyElement(identifier: "Save message"), "Saved notice after refused clear")
    }
}
