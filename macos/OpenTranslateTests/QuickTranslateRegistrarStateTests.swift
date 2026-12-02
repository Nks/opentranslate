import XCTest

@MainActor
final class QuickTranslateRegistrarStateTests: XCTestCase {
    private func makeSetup(trusted: Bool = true) -> (
        QuickTranslateController,
        FakeCore,
        StubChordMonitor,
        StubTrust,
        StubAlertPresenter
    ) {
        let core = FakeCore()
        let monitor = StubChordMonitor()
        let trust = StubTrust()
        trust.trusted = trusted
        let alerts = StubAlertPresenter()
        let controller = QuickTranslateController(
            core: core,
            trust: trust,
            promptStore: StubPromptStore(),
            alerts: alerts,
            keys: monitor,
            platform: "darwin"
        )
        return (controller, core, monitor, trust, alerts)
    }

    func testSettingsFailureAfterKeyRejectedStartShowsNotAppliedWithNoPrevious() {
        let (controller, core, monitor, _, alerts) = makeSetup()
        controller.start(accelerator: "Meta+ArrowLeft+ArrowLeft", enabled: true)
        XCTAssertEqual(alerts.presented.first?.title, "Quick Translate unavailable")
        controller.applyFromSettings(accelerator: "Meta+ArrowDown+ArrowDown", enabled: true)
        XCTAssertEqual(
            alerts.presented.last?.title,
            "Quick Translate shortcut not applied"
        )
        XCTAssertEqual(
            alerts.presented.last?.detail,
            "The previous shortcut \"(none)\" remains active.\n\nDetails: "
                + "Unsupported key \"Arrowdown\" for global shortcut"
        )
        XCTAssertTrue(core.quickTranslate.shortcutAttempts.isEmpty)
        XCTAssertFalse(monitor.isMonitoring)
    }

    func testKeyRejectedAtStartupNeverAsksAccessibilityAgain() {
        let (controller, core, monitor, trust, alerts) = makeSetup()
        controller.start(accelerator: "Meta+ArrowLeft+ArrowLeft", enabled: true)
        XCTAssertEqual(trust.checkCount, 1)
        controller.applyFromSettings(accelerator: "Meta+K+K", enabled: true)
        XCTAssertEqual(trust.checkCount, 1)
        XCTAssertEqual(core.quickTranslate.shortcutAttempts, [
            ShortcutAttempt(accelerator: "Meta+K+K", enabled: true),
        ])
        XCTAssertTrue(monitor.isMonitoring)
        XCTAssertTrue(alerts.presented.count == 1)
    }

    func testAccessibilityFailureAtStartupStillAsksAgainOnLaterSettingsChange() {
        let (controller, core, monitor, trust, alerts) = makeSetup(trusted: false)
        controller.start(accelerator: "Meta+K+K", enabled: true)
        XCTAssertEqual(alerts.presented.first?.title, "Accessibility permission required")
        XCTAssertTrue(core.quickTranslate.shortcutAttempts.isEmpty)
        trust.trusted = true
        controller.applyFromSettings(accelerator: "Meta+K+K", enabled: true)
        XCTAssertEqual(trust.checkCount, 2)
        XCTAssertEqual(core.quickTranslate.shortcutAttempts.count, 1)
        XCTAssertTrue(monitor.isMonitoring)
    }

    func testDisableThenEnableAfterRejectedStartReRunsTheGate() {
        let (controller, _, monitor, trust, _) = makeSetup()
        controller.start(accelerator: "Meta+ArrowLeft+ArrowLeft", enabled: true)
        controller.applyFromSettings(accelerator: "Meta+K+K", enabled: false)
        controller.applyFromSettings(accelerator: "Meta+K+K", enabled: true)
        XCTAssertEqual(trust.checkCount, 2)
        XCTAssertTrue(monitor.isMonitoring)
    }
}
