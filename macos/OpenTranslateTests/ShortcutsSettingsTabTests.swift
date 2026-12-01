import XCTest

@MainActor
final class ShortcutsSettingsTabTests: XCTestCase {
    private func makeSetup(
        accelerator: String = "CommandOrControl+C+C",
        enabled: Bool = true
    ) async -> (
        FakeCore,
        SettingsDataBridge,
        ShortcutsSettingsViewModel,
        StubKeyMonitor
    ) {
        let core = FakeCore()
        core.snapshotValue.app.shortcuts = ShortcutsSettings(
            quickTranslate: accelerator,
            openMain: "CommandOrControl+Shift+T",
            quickTranslateEnabled: enabled,
            unknown: "{}"
        )
        let session = ProviderSessionModel(core: core)
        let bridge = SettingsDataBridge(
            core: core,
            picker: StubPicker(path: nil),
            session: session
        )
        let monitor = StubKeyMonitor()
        let viewModel = ShortcutsSettingsViewModel(
            bridge: bridge,
            monitor: monitor,
            platform: "darwin"
        )
        await viewModel.reload()
        return (core, bridge, viewModel, monitor)
    }

    private func shortcuts(of patch: SettingsPatch) -> [String: Any] {
        let decoded = SettingsSliceJSON.decodedObject(from: patch.app ?? "")
        return decoded?["shortcuts"] as? [String: Any] ?? [:]
    }

    func testReloadAdoptsStoredAccelerator() async {
        let (_, _, viewModel, _) = await makeSetup(accelerator: "Meta+K+K")
        XCTAssertEqual(viewModel.recorder.accelerator, "Meta+K+K")
        XCTAssertEqual(viewModel.recorder.displayValue, "⌘+K+K")
    }

    func testReloadAdoptsStoredEnabledFlag() async {
        let (_, _, viewModel, _) = await makeSetup(enabled: false)
        XCTAssertFalse(viewModel.quickTranslateEnabled)
    }

    func testRecordedComboSavesOnlyTheShortcutsKey() async {
        let (core, bridge, viewModel, monitor) = await makeSetup()
        viewModel.recorder.beginRecording()
        monitor.press(makeKeyEvent(key: "k", meta: true))
        await waitForPendingWork(nanoseconds: 120_000_000)
        XCTAssertEqual(core.settingsPatches.count, 1)
        let patch = SettingsSliceJSON.decodedObject(from: core.settingsPatches[0].app ?? "")
        XCTAssertEqual(Set((patch ?? [:]).keys), ["shortcuts"])
        let saved = shortcuts(of: core.settingsPatches[0])
        XCTAssertEqual(saved["quickTranslate"] as? String, "Meta+K+K")
        XCTAssertEqual(saved["quickTranslateEnabled"] as? Bool, true)
        XCTAssertEqual(saved["openMain"] as? String, "CommandOrControl+Shift+T")
        XCTAssertEqual(bridge.app.shortcuts.quickTranslate, "Meta+K+K")
        XCTAssertEqual(viewModel.recorder.displayValue, "⌘+K+K")
        XCTAssertEqual(bridge.saveMessage, "Saved")
        XCTAssertFalse(monitor.isMonitoring)
    }

    func testForeignWindowKeystrokeNeverTouchesTheShortcut() async {
        let (core, bridge, viewModel, monitor) = await makeSetup()
        viewModel.recorder.beginRecording()
        monitor.press(makeKeyEvent(key: "k", meta: true, inTargetWindow: false))
        await waitForPendingWork(nanoseconds: 60_000_000)
        XCTAssertEqual(core.settingsPatches.count, 0)
        XCTAssertEqual(bridge.toasts.count, 0)
        XCTAssertTrue(viewModel.recorder.recording)
        XCTAssertEqual(bridge.app.shortcuts.quickTranslate, "CommandOrControl+C+C")
    }

    func testEmptyCommitIsRefusedWithNativeToast() async {
        let (core, bridge, viewModel, _) = await makeSetup(accelerator: "Meta+K+K")
        viewModel.recorder.clearShortcut()
        await waitForPendingWork(nanoseconds: 120_000_000)
        XCTAssertEqual(core.settingsPatches.count, 0)
        XCTAssertEqual(bridge.toasts.map { toast in toast.title }, ["Error"])
        XCTAssertEqual(
            bridge.toasts.first?.description,
            "Shortcut can't be empty. Record a new shortcut or keep the current one."
        )
        XCTAssertEqual(viewModel.recorder.accelerator, "Meta+K+K")
        XCTAssertEqual(bridge.app.shortcuts.quickTranslate, "Meta+K+K")
    }

    func testRecorderRejectionBecomesErrorToast() async {
        let (_, bridge, viewModel, monitor) = await makeSetup()
        viewModel.recorder.beginRecording()
        monitor.press(makeKeyEvent(key: "k"))
        XCTAssertEqual(bridge.toasts.count, 1)
        XCTAssertEqual(bridge.toasts.first?.title, "Error")
        XCTAssertEqual(
            bridge.toasts.first?.description,
            ShortcutRecorderModel.missingModifierMessage
        )
        XCTAssertTrue(viewModel.recorder.recording)
    }

    func testTabKeystrokeLeavesEverythingAlone() async {
        let (core, bridge, viewModel, monitor) = await makeSetup()
        viewModel.recorder.beginRecording()
        XCTAssertTrue(monitor.press(makeCodedKeyEvent(keyCode: 0x30, characterValue: 0x09)))
        await waitForPendingWork(nanoseconds: 60_000_000)
        XCTAssertEqual(core.settingsPatches.count, 0)
        XCTAssertEqual(bridge.toasts.count, 0)
        XCTAssertTrue(viewModel.recorder.recording)
    }

    func testEnabledToggleSavesShortcutsSlice() async {
        let (core, bridge, viewModel, _) = await makeSetup()
        await viewModel.changeEnabled(false)
        XCTAssertEqual(core.settingsPatches.count, 1)
        let saved = shortcuts(of: core.settingsPatches[0])
        XCTAssertEqual(saved["quickTranslateEnabled"] as? Bool, false)
        XCTAssertEqual(bridge.app.shortcuts.quickTranslateEnabled, false)
        XCTAssertFalse(viewModel.quickTranslateEnabled)
    }

    func testShortcutSaveDoesNotAskTheMainWindowToReload() async {
        let (_, _, viewModel, _) = await makeSetup()
        let counter = NotificationCenterCounter()
        let token = NotificationCenter.default.addObserver(
            forName: .opentranslateSettingsChanged,
            object: nil,
            queue: nil
        ) { _ in
            counter.bump()
        }
        await viewModel.apply(accelerator: "Ctrl+Shift+C+C")
        XCTAssertEqual(counter.count, 0)
        NotificationCenter.default.removeObserver(token)
    }

    func testRejectedSaveKeepsTheRecordedComboDisplayed() async {
        let (core, bridge, viewModel, _) = await makeSetup()
        core.settingsUpdateError = CoreError.Unknown(ErrorParts(
            name: "Error",
            message: "Invalid settings update at app.shortcuts.quickTranslate: ",
            appText: "Invalid settings update at app.shortcuts.quickTranslate: ",
            detail: nil
        ))
        await viewModel.apply(accelerator: "Meta+K+K")
        XCTAssertEqual(bridge.app.shortcuts.quickTranslate, "Meta+K+K")
        XCTAssertEqual(viewModel.recorder.displayValue, "⌘+K+K")
        XCTAssertEqual(
            bridge.saveMessage,
            "Error: Invalid settings update at app.shortcuts.quickTranslate: "
        )
    }

    func testShortcutsTabCopyFollowsMacWording() async {
        XCTAssertEqual(
            ShortcutsSettingsViewModel.helpText,
            "Click the field, then press the key combination you want. "
                + "The shortcut is always the same key pressed twice."
        )
        XCTAssertEqual(
            ShortcutsSettingsViewModel.shortcutLabel,
            "Quick translate shortcut"
        )
        XCTAssertEqual(
            ShortcutsSettingsViewModel.emptyShortcutMessage,
            "Shortcut can't be empty. Record a new shortcut or keep the current one."
        )
        XCTAssertEqual(ShortcutsSettingsViewModel.enableLabel, "Enable quick translate")
        XCTAssertEqual(ShortcutRecorderModel.unsetPlaceholder, "Click to record")
    }
}
