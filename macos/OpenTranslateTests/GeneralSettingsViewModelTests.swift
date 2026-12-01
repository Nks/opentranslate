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

    private func lastAppSlice(_ core: FakeCore) -> [String: Any]? {
        core.settingsPatches.last?.app.flatMap { text in
            SettingsSliceJSON.decodedObject(from: text)
        }
    }

    func testThemeChangeSavesWholeAppSlice() async {
        let (viewModel, core, _) = makeSetup()
        await viewModel.changeTheme(to: .dark)
        let slice = lastAppSlice(core)
        XCTAssertEqual(slice?["theme"] as? String, "dark")
        XCTAssertEqual(slice?["debounceMs"] as? Double, 350)
        XCTAssertNotNil(slice?["shortcuts"])
        XCTAssertNil(core.settingsPatches.last?.providers)
        XCTAssertEqual(viewModel.theme, .dark)
    }

    func testHistoryToggleSavesBoolean() async {
        let (viewModel, core, bridge) = makeSetup()
        await viewModel.changeHistoryEnabled(false)
        XCTAssertEqual(lastAppSlice(core)?["historyEnabled"] as? Bool, false)
        XCTAssertFalse(bridge.app.historyEnabled)
        XCTAssertEqual(viewModel.historyEnabled, false)
        XCTAssertEqual(core.settingsPatches.count, 1)
        XCTAssertNil(core.settingsPatches.last?.providers)
        XCTAssertTrue(core.historyOps.toggleCalls.isEmpty)
    }

    func testRetentionUsesWireValues() async {
        let (viewModel, core, _) = makeSetup()
        await viewModel.changeRetention(to: .last30Days)
        XCTAssertEqual(
            lastAppSlice(core)?["historyRetentionMode"] as? String,
            "last-30-days"
        )
        await viewModel.changeRetention(to: .last100Entries)
        XCTAssertEqual(
            lastAppSlice(core)?["historyRetentionMode"] as? String,
            "last-100-entries"
        )
    }

    func testDebounceNumberSavesAndUpdatesValue() async {
        let (viewModel, core, _) = makeSetup()
        await viewModel.changeDebounce(value: 600)
        XCTAssertEqual(lastAppSlice(core)?["debounceMs"] as? Double, 600)
        XCTAssertEqual(viewModel.debounceValue, 600)
    }

    func testDebounceClearedFieldSavesZero() async {
        let (viewModel, core, _) = makeSetup()
        await viewModel.changeDebounce(value: nil)
        XCTAssertEqual(lastAppSlice(core)?["debounceMs"] as? Double, 0)
        XCTAssertEqual(viewModel.debounceValue, 0)
    }

    func testDebounceValueExposesRawNumber() {
        let (viewModel, _, _) = makeSetup()
        XCTAssertEqual(viewModel.debounceValue, 350)
    }

    func testReadOnlyNoteClearsOnSuccessfulRetry() async {
        let (viewModel, core, bridge) = makeSetup()
        core.settingsUpdateError = makeBlockError(unreadable: true)
        await viewModel.changeTheme(to: .dark)
        XCTAssertTrue(bridge.isReadOnly)
        core.settingsUpdateError = nil
        await viewModel.changeDebounce(value: 900)
        XCTAssertNil(bridge.readOnlyNote)
        XCTAssertEqual(lastAppSlice(core)?["debounceMs"] as? Double, 900)
        XCTAssertEqual(core.settingsPatches.count, 2)
        XCTAssertEqual(viewModel.theme, .dark)
    }

    func testDebounceChangePostsAndThemeChangeDoesNot() async {
        let (viewModel, _, _) = makeSetup()
        let counter = NotificationCenterCounter()
        let token = NotificationCenter.default.addObserver(
            forName: .opentranslateSettingsChanged,
            object: nil,
            queue: nil
        ) { _ in
            counter.bump()
        }
        await viewModel.changeTheme(to: .dark)
        await viewModel.changeHistoryEnabled(false)
        await viewModel.changeRetention(to: .last30Days)
        XCTAssertEqual(counter.count, 0)
        await viewModel.changeDebounce(value: 600)
        XCTAssertEqual(counter.count, 1)
        NotificationCenter.default.removeObserver(token)
    }
}
