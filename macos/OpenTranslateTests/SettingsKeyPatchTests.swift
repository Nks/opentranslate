import XCTest

@MainActor
final class SettingsKeyPatchTests: XCTestCase {
    private func makeBridge(core: FakeCore) -> SettingsDataBridge {
        SettingsDataBridge(
            core: core,
            picker: StubPicker(path: nil),
            session: ProviderSessionModel(core: core)
        )
    }

    func testMainWindowSelectionChangeSurvivesLaterSettingsSave() async {
        let core = FakeCore()
        core.descriptorsValue = [makeDescriptor(id: "libretranslate")]
        core.snapshotValue = makeSnapshot(
            enabled: ["libretranslate": true],
            active: makeSelection(providerId: "libretranslate", target: "de")
        )
        let session = ProviderSessionModel(core: core)
        let bridge = makeBridge(core: core)
        await bridge.loadIfNeeded()
        await session.switchProvider("libretranslate")
        await session.changeTarget("fr")
        await bridge.saveAppKeys([.theme])

        let selectionPatches = core.settingsPatches.filter { patch in
            patch.app?.activeProvider != nil
        }
        XCTAssertFalse(selectionPatches.isEmpty)
        let savedPatch = core.settingsPatches.last?.app
        XCTAssertEqual(sentAppKeys(of: savedPatch), [.theme])
        XCTAssertNil(savedPatch?.activeProvider)
        XCTAssertNil(savedPatch?.targetHistory)
    }

    func testShortcutsKeySendsTheWholeShortcutsSlice() async {
        let core = FakeCore()
        var snapshot = makeSnapshot()
        snapshot.app.shortcuts = ShortcutsSettings(
            quickTranslate: "CommandOrControl+C+C",
            openMain: "CommandOrControl+Shift+T",
            quickTranslateEnabled: true
        )
        core.snapshotValue = snapshot
        let bridge = makeBridge(core: core)
        await bridge.loadIfNeeded()
        await bridge.saveAppKeys([.shortcuts])

        let patch = core.settingsPatches.last?.app
        XCTAssertEqual(sentAppKeys(of: patch), [.shortcuts])
        XCTAssertEqual(patch?.shortcuts, ShortcutsPatch(
            quickTranslate: "CommandOrControl+C+C",
            openMain: "CommandOrControl+Shift+T",
            quickTranslateEnabled: true
        ))
    }

    func testShortcutsChangeKeepsTheUntouchedOpenMainCombo() async {
        let core = FakeCore()
        let bridge = makeBridge(core: core)
        await bridge.loadIfNeeded()
        var updated = bridge.app
        updated.shortcuts.quickTranslate = "Meta+K+K"
        bridge.replaceApp(updated)
        await bridge.saveAppKeys([.shortcuts])

        let patch = core.settingsPatches.last?.app
        XCTAssertEqual(patch?.shortcuts?.quickTranslate, "Meta+K+K")
        XCTAssertEqual(patch?.shortcuts?.openMain, "CommandOrControl+Shift+T")
        XCTAssertEqual(patch?.shortcuts?.quickTranslateEnabled, true)
    }

    func testAdvancedKeySendsTheWholeAdvancedSlice() async {
        let core = FakeCore()
        var snapshot = makeSnapshot()
        snapshot.app.advanced = AdvancedSettings(requestTimeoutMs: 20_000)
        core.snapshotValue = snapshot
        let bridge = makeBridge(core: core)
        await bridge.loadIfNeeded()
        await bridge.saveAppKeys([.advanced])

        let patch = core.settingsPatches.last?.app
        XCTAssertEqual(sentAppKeys(of: patch), [.advanced])
        XCTAssertEqual(patch?.advanced, AdvancedPatch(requestTimeoutMs: 20_000))
    }

    func testDebounceAndHistoryKeysAreSavedSeparately() async {
        let core = FakeCore()
        let bridge = makeBridge(core: core)
        await bridge.loadIfNeeded()
        await bridge.saveAppKeys([.debounceMs])
        await bridge.saveAppKeys([.historyEnabled, .historyRetentionMode])

        XCTAssertEqual(
            sentAppKeys(of: core.settingsPatches[0].app),
            [.debounceMs]
        )
        XCTAssertEqual(
            sentAppKeys(of: core.settingsPatches[1].app),
            [.historyEnabled, .historyRetentionMode]
        )
    }
}
