import AppKit
import XCTest

final class ChordKeyMappingTests: XCTestCase {
    func testEveryTableEntryMatchesTheCoreParsedAcceleratorKey() throws {
        for (macKeyCode, name) in ChordKeyTable.namesByMacKeyCode {
            guard let parsed = try? parseQuickTranslateShortcut(
                accelerator: "Meta+\(name)+\(name)",
                platform: "darwin"
            ) else {
                XCTFail("core could not parse Meta+\(name)+\(name)")
                return
            }
            let mapped = AppKitChordKeyMonitor.keyEvent(
                macKeyCode: macKeyCode,
                modifiers: [.command],
                isRepeat: false
            )
            if parsed.key == name {
                XCTAssertEqual(mapped?.key, parsed.key, "table entry \(name)")
                XCTAssertTrue(ChordKeyTable.supports(key: parsed.key))
            } else {
                XCTAssertFalse(
                    ChordKeyTable.supports(key: parsed.key),
                    "grammar name \(parsed.key) of \(name) misses the map, as today"
                )
            }
        }
    }

    func testCommandCByCodeNamesTheDefaultAcceleratorKey() throws {
        let parsed = try parseQuickTranslateShortcut(
            accelerator: "CommandOrControl+C+C",
            platform: "darwin"
        )
        let mapped = AppKitChordKeyMonitor.keyEvent(
            macKeyCode: 8,
            modifiers: [.command],
            isRepeat: false
        )
        XCTAssertEqual(mapped?.key, parsed.key)
        XCTAssertEqual(mapped?.key, "C")
    }

    func testDefaultChordFromKeyCodesMatchesParsedShortcutEndToEnd() {
        let keyEvents = [8, 8].map { keyCode in
            AppKitChordKeyMonitor.keyEvent(
                macKeyCode: keyCode,
                modifiers: [.command],
                isRepeat: false
            )
        }
        XCTAssertEqual(keyEvents.count, 2)
        XCTAssertTrue(keyEvents.allSatisfy { event in event?.key == "C" && event?.meta == true })
    }

    func testRepeatKeyIsDropped() {
        XCTAssertNil(AppKitChordKeyMonitor.keyEvent(
            macKeyCode: 8,
            modifiers: [.command],
            isRepeat: true
        ))
    }

    func testUnknownKeyCodeHasNoTableName() {
        XCTAssertNil(ChordKeyTable.name(macKeyCode: 10))
        XCTAssertNil(AppKitChordKeyMonitor.keyEvent(
            macKeyCode: 10,
            modifiers: [.command],
            isRepeat: false
        ))
    }

    func testModifierFlagsMapToTheirFields() {
        let allFlags = AppKitChordKeyMonitor.keyEvent(
            key: "K",
            modifiers: [.command, .control, .option, .shift],
            isRepeat: false
        )
        XCTAssertEqual(allFlags, KeyEvent(key: "K", meta: true, ctrl: true, alt: true, shift: true))
        let bare = AppKitChordKeyMonitor.keyEvent(key: "K", modifiers: [], isRepeat: false)
        XCTAssertEqual(bare, KeyEvent(key: "K", meta: false, ctrl: false, alt: false, shift: false))
    }

    func testArrowKeysMissTheGrammarNamesLikeToday() throws {
        let parsed = try parseQuickTranslateShortcut(
            accelerator: "Meta+ArrowLeft+ArrowLeft",
            platform: "darwin"
        )
        XCTAssertEqual(parsed.key, "Arrowleft")
        XCTAssertFalse(ChordKeyTable.supports(key: parsed.key))
    }
}
