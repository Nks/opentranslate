import AppKit
import XCTest

@MainActor
final class AppActivationTests: XCTestCase {
    private func makeSettingsSetup() async -> (
        SettingsWindowModel,
        StubTrust,
        AppActivationRelay
    ) {
        let core = FakeCore()
        core.snapshotValue.app.shortcuts = ShortcutsSettings(
            quickTranslate: "CommandOrControl+C+C",
            openMain: "CommandOrControl+Shift+T",
            quickTranslateEnabled: true,
            unknown: "{}"
        )
        let session = ProviderSessionModel(core: core)
        let bridge = SettingsDataBridge(
            core: core,
            picker: StubPicker(path: nil),
            session: session
        )
        let trust = StubTrust()
        trust.trusted = false
        let relay = AppActivationRelay()
        let model = SettingsWindowModel(
            bridge: bridge,
            keyMonitor: StubKeyMonitor(),
            trust: trust,
            activationRelay: relay
        )
        await model.reloadAllTabs()
        model.registerActivationRefresh()
        XCTAssertTrue(model.shortcuts.accessibilityPermissionMissing)
        return (model, trust, relay)
    }

    func testActivationRefreshDropsTheNoteWhenTrustArrivesWhileWindowIsOpen() async {
        let (model, trust, relay) = await makeSettingsSetup()
        relay.appDidBecomeActive()
        XCTAssertTrue(model.shortcuts.accessibilityPermissionMissing)
        trust.trusted = true
        relay.appDidBecomeActive()
        XCTAssertFalse(model.shortcuts.accessibilityPermissionMissing)
    }

    func testActivationRefreshStopsAfterTheWindowCloses() async {
        let (model, trust, relay) = await makeSettingsSetup()
        model.unregisterActivationRefresh()
        trust.trusted = true
        relay.appDidBecomeActive()
        XCTAssertTrue(model.shortcuts.accessibilityPermissionMissing)
    }

    func testAppBecomingActiveStartsPendingShortcutAndClearsTheNote() async {
        let core = FakeCore()
        core.snapshotValue.app.shortcuts = ShortcutsSettings(
            quickTranslate: "CommandOrControl+C+C",
            openMain: "CommandOrControl+Shift+T",
            quickTranslateEnabled: true,
            unknown: "{}"
        )
        let session = ProviderSessionModel(core: core)
        let bridge = SettingsDataBridge(
            core: core,
            picker: StubPicker(path: nil),
            session: session
        )
        let trust = StubTrust()
        trust.trusted = false
        let relay = AppActivationRelay()
        let controller = QuickTranslateController(
            core: core,
            trust: trust,
            promptStore: StubPromptStore(),
            alerts: StubAlertPresenter(),
            keys: StubChordMonitor(),
            platform: "darwin"
        )
        controller.start(accelerator: "CommandOrControl+C+C", enabled: true)
        XCTAssertTrue(core.quickTranslate.shortcutAttempts.isEmpty)
        let model = SettingsWindowModel(
            bridge: bridge,
            keyMonitor: StubKeyMonitor(),
            trust: trust,
            activationRelay: relay
        )
        await model.reloadAllTabs()
        model.registerActivationRefresh()
        XCTAssertTrue(model.shortcuts.accessibilityPermissionMissing)
        let (main, mainSession) = makeMainFlow(core: core)
        let runtime = QuickTranslateRuntime(
            core: core,
            clipboard: PasteboardQuickTranslateClipboard(pasteboard: StubPasteboard(text: "")),
            controller: controller,
            delivery: QuickTranslateDelivery(
                focus: StubFocus(),
                request: MainWindowRequestPresenter(),
                mainModel: main
            ),
            activationRelay: relay
        )
        _ = mainSession
        trust.trusted = true
        NotificationCenter.default.post(
            name: NSApplication.didBecomeActiveNotification,
            object: nil
        )
        await waitUntil("the activation refresh registered the pending shortcut") {
            core.quickTranslate.shortcutAttempts.count == 1
        }
        XCTAssertEqual(core.quickTranslate.shortcutAttempts, [
            ShortcutAttempt(accelerator: "CommandOrControl+C+C", enabled: true),
        ])
        XCTAssertFalse(model.shortcuts.accessibilityPermissionMissing)
    }
}
