import XCTest

@MainActor
final class SettingsDebounceTeardownTests: XCTestCase {
    private func makeSetup() -> (
        GeneralSettingsViewModel,
        SettingsWindowModel,
        FakeCore,
        SettingsDataBridge
    ) {
        let core = FakeCore()
        let bridge = SettingsDataBridge(
            core: core,
            picker: StubPicker(path: nil),
            session: ProviderSessionModel(core: core)
        )
        let model = SettingsWindowModel(bridge: bridge, keyMonitor: StubKeyMonitor())
        return (model.general, model, core, bridge)
    }

    private func typeDebounce(
        _ viewModel: GeneralSettingsViewModel,
        values: [UInt32?]
    ) {
        for value in values {
            viewModel.beginDebounceEdit(value: value)
        }
    }

    func testCommittingTypedDebounceSendsOneKeyedPatchOfTheTypedValue() async {
        let (general, _, core, bridge) = makeSetup()
        await bridge.loadIfNeeded()
        typeDebounce(general, values: [5, 50, 500])
        await general.commitDebounceEdit()
        XCTAssertEqual(bridge.saveMessage, "Saved")
        XCTAssertEqual(core.settingsPatches.count, 1)
        let patch = core.settingsPatches.last?.app
        XCTAssertEqual(patch?.debounceMs, 500)
        XCTAssertEqual(sentAppKeys(of: patch), [.debounceMs])
        XCTAssertTrue(core.settingsPatches.last?.providers.isEmpty ?? false)
    }

    func testNilDraftAfterACommittedEditSendsNoFurtherPatch() async {
        let (general, model, core, bridge) = makeSetup()
        await bridge.loadIfNeeded()
        typeDebounce(general, values: [500])
        await general.commitDebounceEdit()
        general.beginDebounceEdit(value: nil)
        await model.commitPendingEdits()
        XCTAssertEqual(core.settingsPatches.count, 1)
    }

    func testStaleSameValueWriteAfterCommitSendsNoNewPatch() async {
        let (general, model, core, bridge) = makeSetup()
        await bridge.loadIfNeeded()
        typeDebounce(general, values: [500])
        await general.commitDebounceEdit()
        general.beginDebounceEdit(value: 500)
        await model.commitPendingEdits()
        XCTAssertEqual(core.settingsPatches.count, 1)
        let patch = core.settingsPatches.last?.app
        XCTAssertEqual(patch?.debounceMs, 500)
    }

    func testTeardownSteadyWritesCommitOnlyTheirOwnKeys() async {
        let (general, model, core, bridge) = makeSetup()
        await bridge.loadIfNeeded()
        typeDebounce(general, values: [500])
        await general.commitDebounceEdit()
        general.beginDebounceEdit(value: 500)
        await general.changeTheme(to: .dark)
        await model.commitPendingEdits()
        XCTAssertEqual(core.settingsPatches.count, 2)
        let debouncePatch = core.settingsPatches[0].app
        XCTAssertEqual(debouncePatch?.debounceMs, 500)
        let themePatch = core.settingsPatches[1].app
        XCTAssertEqual(themePatch?.theme, .dark)
        XCTAssertNil(
            themePatch?.debounceMs,
            "a theme save must never rewrite the debounce"
        )
    }

    func testUncommittedTypedDebounceIsSavedByTheCloseCommit() async {
        let (general, model, core, bridge) = makeSetup()
        await bridge.loadIfNeeded()
        general.beginDebounceEdit(value: 500)
        await model.commitPendingEdits()
        XCTAssertEqual(core.settingsPatches.count, 1)
        let patch = core.settingsPatches.last?.app
        XCTAssertEqual(patch?.debounceMs, 500)
        XCTAssertEqual(sentAppKeys(of: patch), [.debounceMs])
    }

    func testCloseCommitWithNoEditsSendsNoPatch() async {
        let (_, model, core, bridge) = makeSetup()
        await bridge.loadIfNeeded()
        await model.commitPendingEdits()
        XCTAssertTrue(core.settingsPatches.isEmpty)
    }
}
