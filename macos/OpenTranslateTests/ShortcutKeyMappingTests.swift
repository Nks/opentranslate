import XCTest

@MainActor
final class ShortcutKeyMappingTests: XCTestCase {
    private static let ansiA: UInt16 = 0x00
    private static let ansiC: UInt16 = 0x08
    private static let comma: UInt16 = 0x2B
    private static let space: UInt16 = 0x31
    private static let tab: UInt16 = 0x30
    private static let returnKey: UInt16 = 0x24
    private static let keypadEnter: UInt16 = 0x4C
    private static let backspace: UInt16 = 0x33
    private static let escapeKey: UInt16 = 0x35
    private static let forwardDelete: UInt16 = 0x75
    private static let upArrow: UInt16 = 0x7E
    private static let functionF1: UInt16 = 0x7A
    private static let functionF12: UInt16 = 0x6F
    private static let functionF20: UInt16 = 0x5A

    private func mapped(_ keyCode: UInt16, _ characterValue: UInt32?) -> String {
        ShortcutKeyName.name(keyCode: keyCode, characters: characterValue.map(keyText))
    }

    func testControlCodesFoldToTheirOwnLetters() {
        XCTAssertEqual(mapped(Self.ansiA, 0x01), "a")
        XCTAssertEqual(mapped(Self.ansiC, 0x03), "c")
        XCTAssertEqual(mapped(Self.ansiA, 0x41), "A")
        XCTAssertEqual(mapped(Self.ansiA, 0x61), "a")
        XCTAssertEqual(mapped(Self.ansiA, nil), "")
    }

    func testKeysWithTheirOwnNamesBeatTheirControlCharacters() {
        XCTAssertEqual(mapped(Self.tab, 0x09), "Tab")
        XCTAssertEqual(mapped(Self.returnKey, 0x0D), "Return")
        XCTAssertEqual(mapped(Self.keypadEnter, 0x03), "Enter")
        XCTAssertEqual(mapped(Self.backspace, 0x08), "Delete")
        XCTAssertEqual(mapped(Self.escapeKey, 0x1B), "Escape")
        XCTAssertEqual(mapped(Self.forwardDelete, 0x0B), "ForwardDelete")
    }

    func testFunctionKeyGlyphsMapInOrder() {
        XCTAssertEqual(mapped(Self.functionF1, 0xF704), "F1")
        XCTAssertEqual(mapped(Self.functionF12, 0xF70F), "F12")
        XCTAssertEqual(mapped(Self.functionF20, 0xF71B), "F24")
        XCTAssertFalse(mapped(Self.functionF20, 0xF71C).hasPrefix("F"))
    }

    func testKeysThatAreNeverTriggersCarryTheirOwnText() {
        XCTAssertEqual(mapped(Self.upArrow, 0xF700), keyText(0xF700))
        XCTAssertEqual(mapped(Self.space, 0x20), " ")
        XCTAssertEqual(mapped(Self.comma, 0x2C), ",")
    }

    func testCoreValidationRejectsKeepTheirVerbatimText() {
        XCTAssertEqual(
            validateQuickTranslateShortcut(accelerator: "", platform: "darwin"),
            ["Shortcut accelerator must be a non-empty string"]
        )
        XCTAssertEqual(
            validateQuickTranslateShortcut(accelerator: "K", platform: "darwin"),
            ["Shortcut must include at least one modifier and one key"]
        )
        XCTAssertEqual(
            validateQuickTranslateShortcut(accelerator: "K+K", platform: "darwin"),
            ["Shortcut must include at least one modifier"]
        )
        XCTAssertEqual(
            validateQuickTranslateShortcut(accelerator: "Meta+Shift", platform: "darwin"),
            ["Shortcut must include a non-modifier key"]
        )
        XCTAssertEqual(
            validateQuickTranslateShortcut(accelerator: "Meta+C+C+C", platform: "darwin"),
            ["Shortcut supports at most two trailing key presses"]
        )
        XCTAssertEqual(
            validateQuickTranslateShortcut(accelerator: "Meta+C+D", platform: "darwin"),
            ["Chord shortcut must repeat the same key twice (e.g. C+C)"]
        )
        XCTAssertEqual(
            validateQuickTranslateShortcut(accelerator: "Hyper+C+C", platform: "darwin"),
            ["Shortcut must include at least one modifier"]
        )
        XCTAssertEqual(
            validateQuickTranslateShortcut(accelerator: "Meta+C+C", platform: "darwin"),
            []
        )
    }
}
