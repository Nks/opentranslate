import XCTest

@MainActor
final class SettingsWriteBlockNoteTests: XCTestCase {
    private let unreadableAppText = "Settings can't be saved: the settings file could not be read."
    private let newerVersionAppText =
        "Settings can't be saved: they were written by a newer version of OpenTranslate."

    private func makeBridge(core: FakeCore) -> SettingsDataBridge {
        SettingsDataBridge(
            core: core,
            picker: StubPicker(path: nil),
            session: ProviderSessionModel(core: core)
        )
    }

    private func unreadableBlock() -> SettingsWriteBlock {
        let detail = "/data/settings.json: PermissionDenied"
        return SettingsWriteBlock(
            reason: .unreadable,
            path: "/data/settings.json",
            detail: detail,
            appText: unreadableAppText,
            message: "\(unreadableAppText) \(detail)"
        )
    }

    private func newerVersionBlock() -> SettingsWriteBlock {
        let detail = "schemaVersion 2"
        return SettingsWriteBlock(
            reason: .newerVersion,
            path: "/data/settings.json",
            detail: detail,
            appText: newerVersionAppText,
            message: "\(newerVersionAppText) \(detail)"
        )
    }

    func testUnreadableBlockShowsNoteAtOnce() {
        let core = FakeCore()
        let block = unreadableBlock()
        core.settingsWriteBlockValue = block
        let bridge = makeBridge(core: core)
        bridge.syncReadOnlyNote()
        XCTAssertTrue(bridge.isReadOnly)
        XCTAssertEqual(bridge.readOnlyNote, block.message)
        XCTAssertEqual(core.settingsPatches.count, 0)
    }

    func testNewerVersionBlockShowsItsOwnNote() {
        let core = FakeCore()
        let block = newerVersionBlock()
        core.settingsWriteBlockValue = block
        let bridge = makeBridge(core: core)
        bridge.syncReadOnlyNote()
        XCTAssertEqual(bridge.readOnlyNote, block.message)
        XCTAssertNotEqual(bridge.readOnlyNote, unreadableBlock().message)
    }

    func testOpenTimeNoteMatchesTheNoteASaveRefusalShows() async {
        let blockedCore = FakeCore()
        blockedCore.settingsWriteBlockValue = unreadableBlock()
        let openBridge = makeBridge(core: blockedCore)
        openBridge.syncReadOnlyNote()

        let refusingCore = FakeCore()
        refusingCore.settingsUpdateError = makeBlockError(unreadable: true)
        let saveBridge = makeBridge(core: refusingCore)
        await saveBridge.saveAppKeys([.theme])

        XCTAssertEqual(openBridge.readOnlyNote, saveBridge.readOnlyNote)
    }

    func testLoadRefreshesTheNoteFromTheCore() async {
        let core = FakeCore()
        let bridge = makeBridge(core: core)
        await bridge.loadIfNeeded()
        XCTAssertNil(bridge.readOnlyNote)
        let block = newerVersionBlock()
        core.settingsWriteBlockValue = block
        bridge.markStale()
        await bridge.loadIfNeeded()
        XCTAssertTrue(bridge.isReadOnly)
        XCTAssertEqual(bridge.readOnlyNote, block.message)
    }

    func testNoBlockClearsAStaleNote() {
        let core = FakeCore()
        let bridge = makeBridge(core: core)
        core.settingsWriteBlockValue = unreadableBlock()
        bridge.syncReadOnlyNote()
        XCTAssertTrue(bridge.isReadOnly)
        core.settingsWriteBlockValue = nil
        bridge.syncReadOnlyNote()
        XCTAssertNil(bridge.readOnlyNote)
        XCTAssertFalse(bridge.isReadOnly)
    }

    func testSavesKeepRetryingWhileTheNoteIsShown() async {
        let core = FakeCore()
        core.settingsWriteBlockValue = unreadableBlock()
        core.settingsUpdateError = makeBlockError(unreadable: true)
        let bridge = makeBridge(core: core)
        bridge.syncReadOnlyNote()
        await bridge.saveAppKeys([.theme])
        XCTAssertTrue(bridge.isReadOnly)
        await bridge.saveAppKeys([.theme])
        XCTAssertEqual(core.settingsPatches.count, 2)
        core.settingsUpdateError = nil
        core.settingsWriteBlockValue = nil
        await bridge.saveAppKeys([.theme])
        XCTAssertEqual(core.settingsPatches.count, 3)
        XCTAssertNil(bridge.readOnlyNote)
        XCTAssertEqual(bridge.saveMessage, "Saved")
    }

    func testNoteSentencesAreTheCoreAuthoredTexts() {
        let core = FakeCore()
        let block = SettingsWriteBlock(
            reason: .unreadable,
            path: "/data/settings.json",
            detail: "core detail",
            appText: "core app text",
            message: "core composed message"
        )
        core.settingsWriteBlockValue = block
        let bridge = makeBridge(core: core)
        bridge.syncReadOnlyNote()
        XCTAssertEqual(bridge.readOnlyNote, block.message)
    }

    func testNoteShowsTheRecordMessageAsTheCoreComposedIt() {
        let core = FakeCore()
        let block = newerVersionBlock()
        core.settingsWriteBlockValue = block
        let bridge = makeBridge(core: core)
        bridge.syncReadOnlyNote()
        XCTAssertEqual(bridge.readOnlyNote, "\(block.appText) \(block.detail)")
        XCTAssertEqual(bridge.readOnlyNote, block.message)
    }

    func testNoteTextComesFromTheCoreBlock() {
        XCTAssertTrue(SettingsWriteNote.isWriteBlock(unreadableBlock().appText))
        XCTAssertTrue(SettingsWriteNote.isWriteBlock(newerVersionBlock().appText))
        XCTAssertFalse(SettingsWriteNote.isWriteBlock("Invalid settings update at app.debounceMs: "))
    }
}
