import XCTest

@MainActor
final class QuickTranslateAccessibilityPromptOnceTests: XCTestCase {
    private func makePromptStore(promptShown: Bool = false) -> StubPromptStore {
        StubPromptStore(promptShown: promptShown)
    }

    private func makeController(
        core: FakeCore,
        trust: StubTrust,
        promptStore: StubPromptStore,
        alerts: StubAlertPresenter,
        monitor: StubChordMonitor
    ) -> QuickTranslateController {
        QuickTranslateController(
            core: core,
            trust: trust,
            promptStore: promptStore,
            alerts: alerts,
            keys: monitor,
            platform: "darwin"
        )
    }

    private func makeSetup(
        trusted: Bool = false,
        promptShown: Bool = false
    ) -> (
        QuickTranslateController,
        FakeCore,
        StubChordMonitor,
        StubTrust,
        StubAlertPresenter,
        StubPromptStore
    ) {
        let core = FakeCore()
        let monitor = StubChordMonitor()
        let trust = StubTrust()
        trust.trusted = trusted
        let alerts = StubAlertPresenter()
        let promptStore = makePromptStore(promptShown: promptShown)
        let controller = makeController(
            core: core,
            trust: trust,
            promptStore: promptStore,
            alerts: alerts,
            monitor: monitor
        )
        return (controller, core, monitor, trust, alerts, promptStore)
    }

    func testAccessibilityAlertAppearsOnlyOnFirstTrustFailure() {
        let (controller, core, _, trust, alerts, promptStore) = makeSetup()
        controller.start(accelerator: "CommandOrControl+C+C", enabled: true)
        XCTAssertEqual(alerts.presented.count, 1)
        XCTAssertFalse(promptStore.promptShown)
        controller.applyFromSettings(accelerator: "CommandOrControl+C+C", enabled: true)
        controller.applyFromSettings(accelerator: "Meta+K+K", enabled: true)
        XCTAssertEqual(alerts.presented.count, 1)
        XCTAssertFalse(promptStore.promptShown)
        XCTAssertEqual(trust.checkCount, 3)
        XCTAssertTrue(core.quickTranslate.shortcutAttempts.isEmpty)
    }

    func testLaterChoiceStillNeverBringsTheAlertBack() {
        let (controller, _, _, trust, alerts, promptStore) = makeSetup()
        controller.start(accelerator: "CommandOrControl+C+C", enabled: true)
        alerts.presented.first?.onSelect?(1)
        XCTAssertTrue(promptStore.promptShown)
        controller.applyFromSettings(accelerator: "Meta+K+K", enabled: true)
        XCTAssertEqual(alerts.presented.count, 1)
        XCTAssertEqual(trust.promptCount, 0)
    }

    func testOpenSettingsChoiceStillNeverBringsTheAlertBack() {
        let (controller, _, _, trust, alerts, promptStore) = makeSetup()
        controller.start(accelerator: "CommandOrControl+C+C", enabled: true)
        alerts.presented.first?.onSelect?(0)
        XCTAssertTrue(promptStore.promptShown)
        XCTAssertEqual(trust.promptCount, 1)
        controller.applyFromSettings(accelerator: "Meta+K+K", enabled: true)
        XCTAssertEqual(alerts.presented.count, 1)
    }

    func testQuittingWithTheAlertOpenLeavesTheOneAlertForTheNextLaunch() {
        let core = FakeCore()
        let monitor = StubChordMonitor()
        let trust = StubTrust()
        trust.trusted = false
        let promptStore = makePromptStore()
        let firstRunAlerts = StubAlertPresenter()
        makeController(
            core: core,
            trust: trust,
            promptStore: promptStore,
            alerts: firstRunAlerts,
            monitor: monitor
        ).start(accelerator: "CommandOrControl+C+C", enabled: true)
        XCTAssertEqual(firstRunAlerts.presented.count, 1)
        XCTAssertFalse(promptStore.promptShown)
        let nextRunAlerts = StubAlertPresenter()
        makeController(
            core: core,
            trust: trust,
            promptStore: promptStore,
            alerts: nextRunAlerts,
            monitor: monitor
        ).start(accelerator: "CommandOrControl+C+C", enabled: true)
        XCTAssertEqual(nextRunAlerts.presented.count, 1)
    }

    func testAnsweredAlertStaysSilentInFutureLaunches() {
        let core = FakeCore()
        let monitor = StubChordMonitor()
        let trust = StubTrust()
        trust.trusted = false
        let promptStore = makePromptStore()
        let firstRunAlerts = StubAlertPresenter()
        makeController(
            core: core,
            trust: trust,
            promptStore: promptStore,
            alerts: firstRunAlerts,
            monitor: monitor
        ).start(accelerator: "CommandOrControl+C+C", enabled: true)
        firstRunAlerts.presented.first?.onSelect?(1)
        XCTAssertTrue(promptStore.promptShown)
        let nextRunAlerts = StubAlertPresenter()
        makeController(
            core: core,
            trust: trust,
            promptStore: promptStore,
            alerts: nextRunAlerts,
            monitor: monitor
        ).start(accelerator: "CommandOrControl+C+C", enabled: true)
        XCTAssertTrue(nextRunAlerts.presented.isEmpty)
    }

    func testRecordedPromptFromAnEarlierLaunchShowsNoAlert() {
        let (controller, core, monitor, _, alerts, _) = makeSetup(promptShown: true)
        controller.start(accelerator: "CommandOrControl+C+C", enabled: true)
        XCTAssertTrue(alerts.presented.isEmpty)
        XCTAssertTrue(core.quickTranslate.shortcutAttempts.isEmpty)
        XCTAssertFalse(monitor.isMonitoring)
    }

    func testRecheckRegistersPendingShortcutWhenTrustArrives() {
        let (controller, core, monitor, trust, alerts, _) = makeSetup()
        controller.start(accelerator: "CommandOrControl+C+C", enabled: true)
        trust.trusted = true
        controller.recheckTrustForQuickTranslate()
        XCTAssertEqual(core.quickTranslate.shortcutAttempts, [
            ShortcutAttempt(accelerator: "CommandOrControl+C+C", enabled: true),
        ])
        XCTAssertTrue(monitor.isMonitoring)
        XCTAssertEqual(alerts.presented.count, 1)
        controller.recheckTrustForQuickTranslate()
        XCTAssertEqual(core.quickTranslate.shortcutAttempts.count, 1)
        controller.applyFromSettings(accelerator: "CommandOrControl+C+C", enabled: true)
        XCTAssertEqual(core.quickTranslate.shortcutAttempts.count, 1)
    }

    func testRecheckStaysSilentWhileTrustIsStillMissing() {
        let (controller, core, monitor, trust, alerts, promptStore) = makeSetup()
        controller.start(accelerator: "CommandOrControl+C+C", enabled: true)
        controller.recheckTrustForQuickTranslate()
        XCTAssertEqual(trust.checkCount, 2)
        XCTAssertEqual(alerts.presented.count, 1)
        XCTAssertEqual(trust.promptCount, 0)
        XCTAssertFalse(promptStore.promptShown)
        XCTAssertTrue(core.quickTranslate.shortcutAttempts.isEmpty)
        XCTAssertFalse(monitor.isMonitoring)
    }

    func testRecheckWithNothingPendingNeverConsultsTrust() {
        let (registeredController, _, _, registeredTrust, _, _) = makeSetup(trusted: true)
        registeredController.start(accelerator: "CommandOrControl+C+C", enabled: true)
        registeredController.recheckTrustForQuickTranslate()
        XCTAssertEqual(registeredTrust.checkCount, 1)

        let (quietController, _, _, quietTrust, _, _) = makeSetup(trusted: true)
        quietController.start(accelerator: "Meta+K+K", enabled: false)
        quietController.recheckTrustForQuickTranslate()
        XCTAssertEqual(quietTrust.checkCount, 0)
    }

    func testDisableDropsThePendingRegistration() {
        let (controller, core, _, trust, _, _) = makeSetup()
        controller.start(accelerator: "CommandOrControl+C+C", enabled: true)
        controller.applyFromSettings(accelerator: "CommandOrControl+C+C", enabled: false)
        trust.trusted = true
        controller.recheckTrustForQuickTranslate()
        XCTAssertEqual(trust.checkCount, 1)
        XCTAssertTrue(core.quickTranslate.shortcutAttempts.isEmpty)
    }

    func testRecheckUsesTheLatestPendingAccelerator() {
        let (controller, core, monitor, trust, _, _) = makeSetup()
        controller.start(accelerator: "CommandOrControl+C+C", enabled: true)
        controller.applyFromSettings(accelerator: "Meta+K+K", enabled: true)
        trust.trusted = true
        controller.recheckTrustForQuickTranslate()
        XCTAssertEqual(core.quickTranslate.shortcutAttempts, [
            ShortcutAttempt(accelerator: "Meta+K+K", enabled: true),
        ])
        XCTAssertTrue(monitor.isMonitoring)
    }
}
