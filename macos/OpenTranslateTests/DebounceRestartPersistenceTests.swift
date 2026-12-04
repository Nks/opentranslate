import XCTest

@MainActor
final class DebounceRestartPersistenceTests: XCTestCase {
    private func makePersistentCore() -> FakeCore {
        let core = FakeCore()
        var stored = makeSnapshot(debounceMs: 350)
        core.snapshotValue = stored
        core.settingsUpdateResponder = { patch in
            if let app = patch.app {
                if let value = app.theme {
                    stored.app.theme = value
                }
                if let value = app.debounceMs {
                    stored.app.debounceMs = value
                }
                if let value = app.historyEnabled {
                    stored.app.historyEnabled = value
                }
                if let value = app.historyRetentionMode {
                    stored.app.historyRetentionMode = value
                }
                if let value = app.closeBehavior {
                    stored.app.closeBehavior = value
                }
            }
            core.snapshotValue = stored
            return stored
        }
        return core
    }

    private func makeBridge(
        _ core: FakeCore
    ) -> (SettingsDataBridge, GeneralSettingsViewModel) {
        let bridge = SettingsDataBridge(
            core: core,
            picker: StubPicker(path: nil),
            session: ProviderSessionModel(core: core)
        )
        return (bridge, GeneralSettingsViewModel(bridge: bridge))
    }

    func testTypedDebounceCommitReachesAFreshLoadOfTheSameStore() async {
        let core = makePersistentCore()
        let (firstBridge, firstModel) = makeBridge(core)
        await firstBridge.loadIfNeeded()
        XCTAssertEqual(firstModel.debounceValue, 350)
        firstModel.beginDebounceEdit(value: 5)
        firstModel.beginDebounceEdit(value: 50)
        firstModel.beginDebounceEdit(value: 500)
        await firstModel.commitDebounceEdit()
        XCTAssertEqual(firstBridge.saveMessage, "Saved")
        let (secondBridge, secondModel) = makeBridge(core)
        await secondBridge.loadIfNeeded()
        XCTAssertEqual(secondModel.debounceValue, 500)
    }
}
