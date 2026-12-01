import XCTest

@MainActor
final class SettingsWriteBlockNoteTests: XCTestCase {
    private func makeBridge(core: FakeCore) -> SettingsDataBridge {
        SettingsDataBridge(
            core: core,
            picker: StubPicker(path: nil),
            session: ProviderSessionModel(core: core)
        )
    }

    private func unreadableBlock() -> SettingsWriteBlock {
        SettingsWriteBlock(
            reason: .unreadable,
            path: "/data/settings.json",
            detail: "/data/settings.json: PermissionDenied"
        )
    }

    private func newerVersionBlock() -> SettingsWriteBlock {
        SettingsWriteBlock(
            reason: .newerVersion,
            path: "/data/settings.json",
            detail: "schemaVersion 2"
        )
    }

    func testUnreadableBlockShowsNoteAtOnce() {
        let core = FakeCore()
        core.settingsWriteBlockValue = unreadableBlock()
        let bridge = makeBridge(core: core)
        bridge.syncReadOnlyNote()
        XCTAssertTrue(bridge.isReadOnly)
        XCTAssertEqual(
            bridge.readOnlyNote,
            "Settings can't be saved: the settings file could not be read. "
                + "/data/settings.json: PermissionDenied"
        )
        XCTAssertEqual(core.settingsPatches.count, 0)
    }

    func testNewerVersionBlockShowsItsOwnNote() {
        let core = FakeCore()
        core.settingsWriteBlockValue = newerVersionBlock()
        let bridge = makeBridge(core: core)
        bridge.syncReadOnlyNote()
        XCTAssertEqual(
            bridge.readOnlyNote,
            "Settings can't be saved: they were written by a newer version of OpenTranslate. "
                + "schemaVersion 2"
        )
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
        core.settingsWriteBlockValue = newerVersionBlock()
        bridge.markStale()
        await bridge.loadIfNeeded()
        XCTAssertTrue(bridge.isReadOnly)
        XCTAssertTrue(
            bridge.readOnlyNote?.hasPrefix(
                "Settings can't be saved: they were written by a newer version of OpenTranslate."
            ) ?? false
        )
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
        XCTAssertEqual(
            SettingsWriteNote.unreadableAppText,
            "Settings can't be saved: the settings file could not be read."
        )
        XCTAssertEqual(
            SettingsWriteNote.newerVersionAppText,
            "Settings can't be saved: they were written by a newer version of OpenTranslate."
        )
    }

    func testWriteBlockCarriesOnlyKindPathAndDetailSoTheDetailIsAppended() {
        let block = SettingsWriteBlock(
            reason: .newerVersion,
            path: "/data/settings.json",
            detail: "schemaVersion 2"
        )
        XCTAssertEqual(
            SettingsWriteNote.text(for: block),
            SettingsWriteNote.newerVersionAppText + " " + block.detail
        )
    }

    func testNoteTextComesFromTheCoreBlock() {
        XCTAssertEqual(
            SettingsWriteNote.text(for: unreadableBlock()),
            "Settings can't be saved: the settings file could not be read. "
                + "/data/settings.json: PermissionDenied"
        )
        XCTAssertTrue(
            SettingsWriteNote.isWriteBlock(
                "Settings can't be saved: they were written by a newer version of OpenTranslate."
            )
        )
        XCTAssertFalse(SettingsWriteNote.isWriteBlock("Invalid settings update at app.debounceMs: "))
    }
}
