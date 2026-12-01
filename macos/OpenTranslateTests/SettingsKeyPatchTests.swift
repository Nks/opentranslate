import XCTest

@MainActor
final class SettingsKeyPatchTests: XCTestCase {
    private func decodedApp(of patch: SettingsPatch) -> [String: Any] {
        SettingsSliceJSON.decodedObject(from: patch.app ?? "") ?? [:]
    }

    private func makeBridge(core: FakeCore) -> SettingsDataBridge {
        SettingsDataBridge(
            core: core,
            picker: StubPicker(path: nil),
            session: ProviderSessionModel(core: core)
        )
    }

    func testMainWindowSelectionChangeSurvivesLaterSettingsSave() async {
        let core = FakeCore()
        core.descriptorsValue = [makeDescriptor(id: "libre")]
        core.snapshotValue = makeSnapshot(
            enabled: ["libre": true],
            active: makeSelection(providerId: "libre", target: "de")
        )
        let session = ProviderSessionModel(core: core)
        let bridge = makeBridge(core: core)
        await bridge.loadIfNeeded()
        await session.switchProvider("libre")
        await session.changeTarget("fr")
        await bridge.saveAppKeys([.theme])

        let selectionPatches = core.settingsPatches.filter { patch in
            decodedApp(of: patch)["activeProvider"] != nil
        }
        XCTAssertFalse(selectionPatches.isEmpty)
        let savedSlice = decodedApp(of: core.settingsPatches.last ?? SettingsPatch(
            app: nil,
            providers: nil
        ))
        XCTAssertEqual(Set(savedSlice.keys), ["theme"])
        XCTAssertNil(savedSlice["activeProvider"])
        XCTAssertNil(savedSlice["targetHistory"])
    }

    func testShortcutsKeyKeepsSiblingsAndUnknownFields() async {
        let core = FakeCore()
        var snapshot = makeSnapshot()
        snapshot.app.shortcuts = ShortcutsSettings(
            quickTranslate: "CommandOrControl+C+C",
            openMain: "CommandOrControl+Shift+T",
            quickTranslateEnabled: true,
            unknown: "{\"legacyCombo\":\"Meta+D+D\"}"
        )
        core.snapshotValue = snapshot
        let bridge = makeBridge(core: core)
        await bridge.loadIfNeeded()
        await bridge.saveAppKeys([.shortcuts])

        let patch = decodedApp(of: core.settingsPatches.last ?? SettingsPatch(
            app: nil,
            providers: nil
        ))
        XCTAssertEqual(Set(patch.keys), ["shortcuts"])
        let shortcuts = patch["shortcuts"] as? [String: Any] ?? [:]
        XCTAssertEqual(Set(shortcuts.keys), [
            "quickTranslate",
            "openMain",
            "quickTranslateEnabled",
            "legacyCombo",
        ])
        XCTAssertEqual(shortcuts["openMain"] as? String, "CommandOrControl+Shift+T")
        XCTAssertEqual(shortcuts["legacyCombo"] as? String, "Meta+D+D")
    }

    func testAdvancedKeyKeepsUnknownFields() async {
        let core = FakeCore()
        var snapshot = makeSnapshot()
        snapshot.app.advanced = AdvancedSettings(requestTimeoutMs: 20_000, unknown: "{\"extra\":1}")
        core.snapshotValue = snapshot
        let bridge = makeBridge(core: core)
        await bridge.loadIfNeeded()
        await bridge.saveAppKeys([.advanced])

        let patch = decodedApp(of: core.settingsPatches.last ?? SettingsPatch(
            app: nil,
            providers: nil
        ))
        XCTAssertEqual(Set(patch.keys), ["advanced"])
        let advanced = patch["advanced"] as? [String: Any] ?? [:]
        XCTAssertEqual(advanced["requestTimeoutMs"] as? Double, 20_000)
        XCTAssertEqual(advanced["extra"] as? Double, 1)
    }

    func testDebounceAndHistoryKeysAreSavedSeparately() async {
        let core = FakeCore()
        let bridge = makeBridge(core: core)
        await bridge.loadIfNeeded()
        await bridge.saveAppKeys([.debounceMs])
        await bridge.saveAppKeys([.historyEnabled, .historyRetentionMode])

        XCTAssertEqual(Set(decodedApp(of: core.settingsPatches[0]).keys), ["debounceMs"])
        XCTAssertEqual(
            Set(decodedApp(of: core.settingsPatches[1]).keys),
            ["historyEnabled", "historyRetentionMode"]
        )
    }
}
