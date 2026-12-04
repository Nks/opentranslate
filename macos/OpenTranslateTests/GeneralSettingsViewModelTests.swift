import XCTest

@MainActor
final class GeneralSettingsViewModelTests: XCTestCase {
    private func makeSetup() -> (GeneralSettingsViewModel, FakeCore, SettingsDataBridge) {
        let core = FakeCore()
        let bridge = SettingsDataBridge(
            core: core,
            picker: StubPicker(path: nil),
            session: ProviderSessionModel(core: core)
        )
        return (GeneralSettingsViewModel(bridge: bridge), core, bridge)
    }

    private func lastAppPatch(_ core: FakeCore) -> AppSettingsPatch? {
        core.settingsPatches.last?.app
    }

    func testThemeChangeSavesOnlyTheThemeKey() async {
        let (viewModel, core, _) = makeSetup()
        await viewModel.changeTheme(to: .dark)
        XCTAssertEqual(lastAppPatch(core)?.theme, .dark)
        XCTAssertEqual(sentAppKeys(of: lastAppPatch(core)), [.theme])
        XCTAssertTrue(core.settingsPatches.last?.providers.isEmpty ?? false)
        XCTAssertEqual(viewModel.theme, .dark)
    }

    func testHistoryToggleSavesBoolean() async {
        let (viewModel, core, bridge) = makeSetup()
        await viewModel.changeHistoryEnabled(false)
        XCTAssertEqual(lastAppPatch(core)?.historyEnabled, false)
        XCTAssertFalse(bridge.app.historyEnabled)
        XCTAssertEqual(viewModel.historyEnabled, false)
        XCTAssertEqual(core.settingsPatches.count, 1)
        XCTAssertTrue(core.settingsPatches.last?.providers.isEmpty ?? false)
        XCTAssertTrue(core.historyOps.toggleCalls.isEmpty)
    }

    func testRetentionSavesTheTypedMode() async {
        let (viewModel, core, _) = makeSetup()
        await viewModel.changeRetention(to: .last30Days)
        XCTAssertEqual(lastAppPatch(core)?.historyRetentionMode, .last30Days)
        await viewModel.changeRetention(to: .last100Entries)
        XCTAssertEqual(lastAppPatch(core)?.historyRetentionMode, .last100Entries)
    }

    func testStoredAskBehaviorDisplaysAsKeepRunning() {
        let (viewModel, _, bridge) = makeSetup()
        var stored = bridge.app
        stored.closeBehavior = .ask
        bridge.replaceApp(stored)
        XCTAssertEqual(viewModel.closeBehaviorChoice, .hide)
    }

    func testStoredHideAndQuitBehaviorsDisplayDirectly() {
        let (viewModel, _, bridge) = makeSetup()
        var stored = bridge.app
        stored.closeBehavior = .hide
        bridge.replaceApp(stored)
        XCTAssertEqual(viewModel.closeBehaviorChoice, .hide)
        stored.closeBehavior = .quit
        bridge.replaceApp(stored)
        XCTAssertEqual(viewModel.closeBehaviorChoice, .quit)
    }

    func testCloseBehaviorQuitSavesOnlyTheChosenBehavior() async {
        let (viewModel, core, bridge) = makeSetup()
        await viewModel.changeCloseBehavior(to: .quit)
        XCTAssertEqual(lastAppPatch(core)?.closeBehavior, .quit)
        XCTAssertEqual(sentAppKeys(of: lastAppPatch(core)), [.closeBehavior])
        XCTAssertEqual(bridge.app.closeBehavior, .quit)
        XCTAssertEqual(viewModel.closeBehaviorChoice, .quit)
    }

    func testCloseBehaviorKeepRunningWritesHide() async {
        let (viewModel, core, bridge) = makeSetup()
        await viewModel.changeCloseBehavior(to: .hide)
        XCTAssertEqual(lastAppPatch(core)?.closeBehavior, .hide)
        XCTAssertEqual(bridge.app.closeBehavior, .hide)
        XCTAssertEqual(core.settingsPatches.count, 1)
    }

    func testCloseBehaviorReadsWriteNothing() {
        let (viewModel, core, _) = makeSetup()
        XCTAssertEqual(viewModel.closeBehaviorChoice, .hide)
        XCTAssertTrue(core.settingsPatches.isEmpty)
    }

    func testDebounceNumberSavesAndUpdatesValue() async {
        let (viewModel, core, _) = makeSetup()
        await viewModel.changeDebounce(value: 600)
        XCTAssertEqual(lastAppPatch(core)?.debounceMs, 600)
        XCTAssertEqual(viewModel.debounceValue, 600)
    }

    func testTypingDebounceDoesNotSave() {
        let (viewModel, core, _) = makeSetup()
        viewModel.beginDebounceEdit(value: 6)
        viewModel.beginDebounceEdit(value: 60)
        viewModel.beginDebounceEdit(value: 600)
        XCTAssertTrue(core.settingsPatches.isEmpty)
        XCTAssertEqual(viewModel.displayedDebounceValue, 600)
        XCTAssertEqual(viewModel.debounceValue, 350)
    }

    func testCommittingDebounceSavesOnce() async {
        let (viewModel, core, _) = makeSetup()
        viewModel.beginDebounceEdit(value: 6)
        viewModel.beginDebounceEdit(value: 600)
        await viewModel.commitDebounceEdit()
        XCTAssertEqual(core.settingsPatches.count, 1)
        XCTAssertEqual(lastAppPatch(core)?.debounceMs, 600)
        XCTAssertEqual(viewModel.debounceValue, 600)
        XCTAssertEqual(viewModel.displayedDebounceValue, 600)
    }

    func testCommittingEmptyDebounceKeepsStoredValue() async {
        let (viewModel, core, _) = makeSetup()
        viewModel.beginDebounceEdit(value: nil)
        await viewModel.commitDebounceEdit()
        XCTAssertTrue(core.settingsPatches.isEmpty)
        XCTAssertEqual(viewModel.debounceValue, 350)
        XCTAssertEqual(viewModel.displayedDebounceValue, 350)
    }

    func testCommittingUnchangedDebounceSavesNothing() async {
        let (viewModel, core, _) = makeSetup()
        viewModel.beginDebounceEdit(value: 350)
        await viewModel.commitDebounceEdit()
        XCTAssertTrue(core.settingsPatches.isEmpty)
        XCTAssertEqual(viewModel.displayedDebounceValue, 350)
    }

    func testCommittingRefusedDebounceShowsCoreMessageAndKeepsStoredValue() async {
        let (viewModel, core, bridge) = makeSetup()
        core.settingsUpdateError = makeCoreError(
            message: "Invalid settings update at app.debounceMs: must be a whole number of milliseconds from 0 to 5000"
        )
        viewModel.beginDebounceEdit(value: 6000)
        await viewModel.commitDebounceEdit()
        XCTAssertEqual(core.settingsPatches.count, 1)
        XCTAssertEqual(
            bridge.saveMessage,
            "Error: Invalid settings update at app.debounceMs: must be a whole number of milliseconds from 0 to 5000"
        )
        XCTAssertEqual(viewModel.debounceValue, 350)
        XCTAssertEqual(viewModel.displayedDebounceValue, 350)
    }

    func testCommitWithoutEditSavesNothing() async {
        let (viewModel, core, _) = makeSetup()
        await viewModel.commitDebounceEdit()
        XCTAssertTrue(core.settingsPatches.isEmpty)
    }

    func testCommittingDebounceSendsOnlyTheDebounceKeyCarryingTheDraft() async {
        let (viewModel, core, bridge) = makeSetup()
        viewModel.beginDebounceEdit(value: 500)
        await viewModel.commitDebounceEdit()
        XCTAssertEqual(core.settingsPatches.count, 1)
        XCTAssertEqual(lastAppPatch(core)?.debounceMs, 500)
        XCTAssertEqual(sentAppKeys(of: lastAppPatch(core)), [.debounceMs])
        XCTAssertEqual(bridge.saveMessage, "Saved")
    }

    func testCommitWithoutDraftSendsNoPatchAndNeverShowsSaved() async {
        let (viewModel, core, bridge) = makeSetup()
        viewModel.beginDebounceEdit(value: nil)
        await viewModel.commitDebounceEdit()
        await viewModel.commitDebounceEdit()
        XCTAssertTrue(core.settingsPatches.isEmpty)
        XCTAssertNil(bridge.saveMessage)
    }

    func testStepperChangeClearsPendingDebounceDraft() async {
        let (viewModel, core, _) = makeSetup()
        viewModel.beginDebounceEdit(value: 600)
        await viewModel.changeDebounce(value: 400)
        XCTAssertEqual(core.settingsPatches.count, 1)
        XCTAssertEqual(lastAppPatch(core)?.debounceMs, 400)
        await viewModel.commitDebounceEdit()
        XCTAssertEqual(core.settingsPatches.count, 1)
        XCTAssertEqual(viewModel.debounceValue, 400)
        XCTAssertEqual(viewModel.displayedDebounceValue, 400)
    }

    func testDebounceValueExposesRawNumber() {
        let (viewModel, _, _) = makeSetup()
        XCTAssertEqual(viewModel.debounceValue, 350)
    }

    func testFieldFocusedBeforeTheSnapshotLoadsShowsTheLoadedValueAndSavesNothing() async {
        let (viewModel, core, _) = makeSetup()
        var stored = core.snapshotValue
        stored.app.debounceMs = 500
        core.snapshotValue = stored
        viewModel.beginDebounceEdit(value: 350)
        XCTAssertEqual(viewModel.displayedDebounceValue, 350)
        await viewModel.reload()
        XCTAssertEqual(viewModel.displayedDebounceValue, 500)
        await viewModel.commitDebounceEdit()
        XCTAssertTrue(core.settingsPatches.isEmpty)
    }

    func testTypedDebounceStillLatchesAndSavesAfterAFocusWritebackWasIgnored() async {
        let (viewModel, core, _) = makeSetup()
        viewModel.beginDebounceEdit(value: 350)
        viewModel.beginDebounceEdit(value: 500)
        XCTAssertEqual(viewModel.displayedDebounceValue, 500)
        await viewModel.commitDebounceEdit()
        XCTAssertEqual(core.settingsPatches.count, 1)
        XCTAssertEqual(lastAppPatch(core)?.debounceMs, 500)
    }

    func testDebounceStepperValueMapsIntoTheCoreRange() {
        let range = GeneralSettingsViewModel.debounceRange
        XCTAssertEqual(range.stepperValue(for: nil), 0)
        XCTAssertEqual(range.stepperValue(for: 0), 0)
        XCTAssertEqual(range.stepperValue(for: 350), 350)
        XCTAssertEqual(range.stepperValue(for: 5000), 5000)
        XCTAssertEqual(range.stepperValue(for: 5001), 5000)
    }

    func testReadOnlyNoteClearsOnSuccessfulRetry() async {
        let (viewModel, core, bridge) = makeSetup()
        core.settingsUpdateError = makeBlockError(unreadable: true)
        await viewModel.changeTheme(to: .dark)
        XCTAssertTrue(bridge.isReadOnly)
        core.settingsUpdateError = nil
        await viewModel.changeDebounce(value: 900)
        XCTAssertNil(bridge.readOnlyNote)
        XCTAssertEqual(lastAppPatch(core)?.debounceMs, 900)
        XCTAssertEqual(core.settingsPatches.count, 2)
        XCTAssertEqual(viewModel.theme, .dark)
    }

    func testEverySettingSaveAdoptsTheSavedSnapshotWithoutReloading() async {
        let (viewModel, core, bridge) = makeSetup()
        core.snapshotValue.app.debounceMs = 600
        await viewModel.changeTheme(to: .dark)
        XCTAssertEqual(bridge.session.debounceNanoseconds, 600_000_000)
        await viewModel.changeHistoryEnabled(false)
        await viewModel.changeRetention(to: .last30Days)
        await viewModel.changeDebounce(value: 600)
        XCTAssertEqual(bridge.session.debounceNanoseconds, 600_000_000)
        XCTAssertEqual(core.settingsGetCalls, 0)
    }
}
