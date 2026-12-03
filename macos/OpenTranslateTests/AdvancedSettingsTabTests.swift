import XCTest

@MainActor
final class AdvancedSettingsTabTests: XCTestCase {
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

    private func advanced(of patch: SettingsPatch) -> AdvancedPatch? {
        patch.app?.advanced
    }

    func testStoredTimeoutIsShown() async {
        let (_, _, viewModel) = await makeSetup()
        XCTAssertEqual(viewModel.timeoutValue, 30_000)
    }

    func testTimeoutChangeSavesOnlyTheAdvancedKey() async {
        let (core, bridge, viewModel) = await makeSetup()
        await viewModel.changeTimeout(value: 2500)
        XCTAssertEqual(core.settingsPatches.count, 1)
        XCTAssertEqual(sentAppKeys(of: core.settingsPatches[0].app), [.advanced])
        XCTAssertEqual(advanced(of: core.settingsPatches[0]), AdvancedPatch(requestTimeoutMs: 2500))
        XCTAssertEqual(bridge.app.advanced.requestTimeoutMs, 2500)
        XCTAssertEqual(bridge.saveMessage, "Saved")
    }

    func testTimeoutStepperRangeMatchesTheCoreBounds() {
        XCTAssertEqual(AdvancedSettingsViewModel.timeoutRange.lowerBound, 1)
        XCTAssertEqual(AdvancedSettingsViewModel.timeoutRange.upperBound, UInt32.max)
        XCTAssertFalse(AdvancedSettingsViewModel.timeoutRange.contains(0))
        XCTAssertTrue(AdvancedSettingsViewModel.timeoutRange.contains(1))
    }

    func testResetDialogOpensAndCancels() async {
        let (core, _, viewModel) = await makeSetup()
        viewModel.openResetDialog()
        XCTAssertTrue(viewModel.resetDialogOpen)
        XCTAssertEqual(core.settingsResetCalls, 0)
        viewModel.cancelReset()
        XCTAssertFalse(viewModel.resetDialogOpen)
        XCTAssertEqual(core.settingsResetCalls, 0)
    }

    func testConfirmedResetReloadsSettingsAndNoticesSuccess() async {
        let (core, bridge, viewModel) = await makeSetup()
        viewModel.openResetDialog()
        await viewModel.confirmReset()
        XCTAssertEqual(core.settingsResetCalls, 1)
        XCTAssertFalse(viewModel.resetDialogOpen)
        XCTAssertFalse(viewModel.resetting)
        XCTAssertEqual(core.historyOps.clearCalls, 0)
        XCTAssertGreaterThan(core.settingsGetCalls, 1)
        XCTAssertEqual(
            bridge.statusNotice,
            "Settings reset. Settings cleared. History and Keychain keys were not affected."
        )
        XCTAssertNil(bridge.alertNotice)
    }

    func testRepeatedStatusNoticeKeepsItsFullLifetime() async {
        let core = FakeCore()
        let session = ProviderSessionModel(core: core)
        let sleeper = GatedCopySleep()
        let bridge = SettingsDataBridge(
            core: core,
            picker: StubPicker(path: nil),
            session: session,
            statusNoticeSleep: { duration in
                try await sleeper.sleep(duration)
            }
        )
        let viewModel = AdvancedSettingsViewModel(bridge: bridge)
        await viewModel.reload()
        viewModel.openResetDialog()
        await viewModel.confirmReset()
        XCTAssertNotNil(bridge.statusNotice)
        await waitUntil("the first clear task parked at the sleep") {
            sleeper.pendingSleeps == 1
        }
        guard let firstClearTask = bridge.statusNoticeClearTask else {
            XCTFail("the first notice must expose a clear task")
            return
        }
        viewModel.openResetDialog()
        await viewModel.confirmReset()
        XCTAssertTrue(firstClearTask.isCancelled)
        XCTAssertNotNil(bridge.statusNotice)
        await waitUntil("the restarted notice parked its own sleep") {
            sleeper.cancelReleases == 1 && sleeper.pendingSleeps == 1
        }
        XCTAssertNotNil(bridge.statusNotice)
        sleeper.releaseAll()
        await waitUntil("the released sleep cleared the notice") {
            bridge.statusNotice == nil
        }
    }

    func testFailedResetClosesDialogAndReportsMessage() async {
        let (core, bridge, viewModel) = await makeSetup()
        core.settingsResetError = makeCoreError(message: "settings.json is on a read-only volume")
        viewModel.openResetDialog()
        await viewModel.confirmReset()
        XCTAssertFalse(viewModel.resetDialogOpen)
        XCTAssertFalse(viewModel.resetting)
        XCTAssertEqual(
            bridge.alertNotice,
            SettingsNotice(
                title: "Reset failed",
                message: "settings.json is on a read-only volume"
            )
        )
        XCTAssertNil(bridge.statusNotice)
    }

    func testFailedResetCanBeReopenedAndRetried() async {
        let (core, bridge, viewModel) = await makeSetup()
        core.settingsResetError = makeCoreError(message: "settings reset rejected by the core")
        viewModel.openResetDialog()
        await viewModel.confirmReset()
        XCTAssertFalse(viewModel.resetDialogOpen)
        XCTAssertFalse(viewModel.resetting)
        viewModel.openResetDialog()
        XCTAssertTrue(viewModel.resetDialogOpen)
        await viewModel.confirmReset()
        XCTAssertEqual(core.settingsResetCalls, 2)
        XCTAssertFalse(viewModel.resetDialogOpen)
        viewModel.cancelReset()
        XCTAssertFalse(viewModel.resetDialogOpen)
        XCTAssertEqual(
            bridge.alertNotice,
            SettingsNotice(
                title: "Reset failed",
                message: "settings reset rejected by the core"
            )
        )
        bridge.dismissAlert()
        XCTAssertNil(bridge.alertNotice)
    }

    func testResetInFlightClosesDialogAndBlocksReopening() async {
        let (core, _, viewModel) = await makeSetup()
        core.settingsResetDelayNanoseconds = 250_000_000
        viewModel.openResetDialog()
        let reset = Task {
            await viewModel.confirmReset()
        }
        await waitUntil("the reset reached its in-flight state") { viewModel.resetting }
        XCTAssertFalse(viewModel.resetDialogOpen)
        viewModel.openResetDialog()
        XCTAssertFalse(viewModel.resetDialogOpen)
        viewModel.cancelReset()
        XCTAssertFalse(viewModel.resetDialogOpen)
        await reset.value
        XCTAssertFalse(viewModel.resetting)
        XCTAssertFalse(viewModel.resetDialogOpen)
        XCTAssertEqual(core.settingsResetCalls, 1)
    }

    func testResetFlowCallsSettingsResetOnly() async {
        let (core, _, viewModel) = await makeSetup()
        await viewModel.confirmReset()
        XCTAssertEqual(core.settingsResetCalls, 1)
        XCTAssertEqual(core.historyOps.clearCalls, 0)
        XCTAssertEqual(core.secretsSetCalls.count, 0)
    }

    func testAdvancedTabCopyFollowsMacWording() async {
        XCTAssertEqual(AdvancedSettingsViewModel.timeoutLabel, "Request timeout (ms)")
        XCTAssertEqual(AdvancedSettingsViewModel.timeoutName, "Request timeout")
        XCTAssertEqual(AdvancedSettingsViewModel.resetButtonLabel, "Reset Settings…")
        XCTAssertEqual(
            AdvancedSettingsViewModel.resetHelperText,
            "Erases saved settings. Translation history and keys in the Keychain are kept."
        )
        XCTAssertEqual(AdvancedSettingsViewModel.resetDialogTitle, "Reset settings?")
        XCTAssertEqual(
            AdvancedSettingsViewModel.resetDialogBody,
            "This erases the settings saved on this Mac, including cached languages and "
                + "the last-used provider. Translation history and keys in the Keychain are "
                + "not affected."
        )
        XCTAssertEqual(AdvancedSettingsViewModel.resetCancelLabel, "Cancel")
        XCTAssertEqual(AdvancedSettingsViewModel.resetConfirmLabel, "Reset Settings")
        XCTAssertEqual(AdvancedSettingsViewModel.resetSuccessTitle, "Settings reset")
        XCTAssertEqual(
            AdvancedSettingsViewModel.resetSuccessDescription,
            "Settings cleared. History and Keychain keys were not affected."
        )
        XCTAssertEqual(AdvancedSettingsViewModel.resetFailureTitle, "Reset failed")
    }

    func testResetControlIdentifiersAreStable() async {
        XCTAssertEqual(AdvancedSettingsViewModel.resetButtonIdentifier, "Reset all local data")
        XCTAssertEqual(AdvancedSettingsViewModel.resetHelperIdentifier, "advanced.reset.helper")
        XCTAssertEqual(AdvancedSettingsViewModel.resetDialogBodyIdentifier, "advanced.reset.body")
    }

    func testSuccessfulResetReloadsShortcutsTabToShowResetAccelerator() async {
        let core = FakeCore()
        core.snapshotValue.app.shortcuts = ShortcutsSettings(
            quickTranslate: "Meta+K+K",
            openMain: "CommandOrControl+Shift+T",
            quickTranslateEnabled: false
        )
        core.snapshotValue.app.advanced = AdvancedSettings(requestTimeoutMs: 9000)
        let session = ProviderSessionModel(core: core)
        let bridge = SettingsDataBridge(
            core: core,
            picker: StubPicker(path: nil),
            session: session
        )
        let model = SettingsWindowModel(bridge: bridge, keyMonitor: StubKeyMonitor())
        await model.reloadAllTabs()
        XCTAssertEqual(model.shortcuts.recorder.accelerator, "Meta+K+K")
        XCTAssertEqual(model.advanced.timeoutValue, 9000)

        core.snapshotValue.app.shortcuts = ShortcutsSettings(
            quickTranslate: "CommandOrControl+C+C",
            openMain: "CommandOrControl+Shift+T",
            quickTranslateEnabled: true
        )
        core.snapshotValue.app.advanced = AdvancedSettings(requestTimeoutMs: 30_000)
        await model.advanced.confirmReset()

        XCTAssertEqual(model.shortcuts.recorder.accelerator, "CommandOrControl+C+C")
        XCTAssertEqual(model.shortcuts.recorder.displayValue, "⌘+C+C")
        XCTAssertTrue(model.shortcuts.quickTranslateEnabled)
        XCTAssertEqual(model.advanced.timeoutValue, 30_000)
        XCTAssertFalse(model.advanced.resetDialogOpen)
        XCTAssertTrue(bridge.statusNotice?.hasPrefix("Settings reset") ?? false)
    }
}
