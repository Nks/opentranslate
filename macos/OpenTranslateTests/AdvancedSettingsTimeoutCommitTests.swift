import XCTest

@MainActor
final class AdvancedSettingsTimeoutCommitTests: XCTestCase {
    private func makeSetup() async -> (
        FakeCore,
        SettingsDataBridge,
        AdvancedSettingsViewModel
    ) {
        let core = FakeCore()
        let session = ProviderSessionModel(core: core)
        let bridge = SettingsDataBridge(
            core: core,
            picker: StubPicker(path: nil),
            session: session
        )
        let viewModel = AdvancedSettingsViewModel(bridge: bridge)
        await viewModel.reload()
        return (core, bridge, viewModel)
    }

    func testTypingTimeoutDoesNotSave() async {
        let (core, _, viewModel) = await makeSetup()
        viewModel.beginTimeoutEdit(value: 2)
        viewModel.beginTimeoutEdit(value: 25)
        XCTAssertTrue(core.settingsPatches.isEmpty)
        XCTAssertEqual(viewModel.displayedTimeoutValue, 25)
        XCTAssertEqual(viewModel.timeoutValue, 30_000)
    }

    func testCommittingTimeoutSavesOnce() async {
        let (core, bridge, viewModel) = await makeSetup()
        viewModel.beginTimeoutEdit(value: 2)
        viewModel.beginTimeoutEdit(value: 25)
        await viewModel.commitTimeoutEdit()
        XCTAssertEqual(core.settingsPatches.count, 1)
        XCTAssertEqual(core.settingsPatches[0].app?.advanced?.requestTimeoutMs, 25)
        XCTAssertEqual(viewModel.timeoutValue, 25)
        XCTAssertEqual(bridge.saveMessage, "Saved")
    }

    func testCommittingEmptyTimeoutKeepsStoredValue() async {
        let (core, _, viewModel) = await makeSetup()
        viewModel.beginTimeoutEdit(value: nil)
        await viewModel.commitTimeoutEdit()
        XCTAssertTrue(core.settingsPatches.isEmpty)
        XCTAssertEqual(viewModel.timeoutValue, 30_000)
        XCTAssertEqual(viewModel.displayedTimeoutValue, 30_000)
    }

    func testStepperChangeClearsPendingTimeoutDraft() async {
        let (core, _, viewModel) = await makeSetup()
        viewModel.beginTimeoutEdit(value: 25)
        await viewModel.changeTimeout(value: 24)
        XCTAssertEqual(core.settingsPatches.count, 1)
        XCTAssertEqual(core.settingsPatches[0].app?.advanced?.requestTimeoutMs, 24)
        await viewModel.commitTimeoutEdit()
        XCTAssertEqual(core.settingsPatches.count, 1)
        XCTAssertEqual(viewModel.timeoutValue, 24)
        XCTAssertEqual(viewModel.displayedTimeoutValue, 24)
    }

    func testFieldFocusedBeforeTheSnapshotLoadsShowsTheLoadedValueAndSavesNothing() async {
        let core = FakeCore()
        var stored = core.snapshotValue
        stored.app.advanced = AdvancedSettings(requestTimeoutMs: 25_000)
        core.snapshotValue = stored
        let bridge = SettingsDataBridge(
            core: core,
            picker: StubPicker(path: nil),
            session: ProviderSessionModel(core: core)
        )
        let viewModel = AdvancedSettingsViewModel(bridge: bridge)
        viewModel.beginTimeoutEdit(value: 15_000)
        XCTAssertEqual(viewModel.displayedTimeoutValue, 15_000)
        await viewModel.reload()
        XCTAssertEqual(viewModel.displayedTimeoutValue, 25_000)
        await viewModel.commitTimeoutEdit()
        XCTAssertTrue(core.settingsPatches.isEmpty)
    }

    func testCommittingRefusedTimeoutShowsCoreMessageAndKeepsStoredValue() async {
        let (core, bridge, viewModel) = await makeSetup()
        core.settingsUpdateError = makeCoreError(
            message: "Invalid settings update at app.advanced.requestTimeoutMs: must be a whole number of milliseconds from 1 to 4294967295"
        )
        viewModel.beginTimeoutEdit(value: 0)
        await viewModel.commitTimeoutEdit()
        XCTAssertEqual(core.settingsPatches.count, 1)
        XCTAssertEqual(
            bridge.saveMessage,
            "Error: Invalid settings update at app.advanced.requestTimeoutMs: must be a whole number of milliseconds from 1 to 4294967295"
        )
        XCTAssertEqual(viewModel.timeoutValue, 30_000)
        XCTAssertEqual(viewModel.displayedTimeoutValue, 30_000)
    }
}
