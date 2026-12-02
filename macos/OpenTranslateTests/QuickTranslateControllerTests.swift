import XCTest

@MainActor
final class QuickTranslateControllerTests: XCTestCase {
    private func makeSetup(
        trusted: Bool = true
    ) -> (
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

    private func setShortcutError(_ reason: String) -> CoreError {
        CoreError.Unknown(ErrorParts(
            name: "Error",
            message: reason,
            appText: reason,
            detail: nil
        ))
    }

    func testStartEnabledRegistersShortcutAndBeginsKeyMonitor() {
        let (controller, core, monitor, trust, alerts) = makeSetup()
        controller.start(accelerator: "CommandOrControl+C+C", enabled: true)
        XCTAssertEqual(core.quickTranslate.shortcutAttempts, [
            ShortcutAttempt(accelerator: "CommandOrControl+C+C", enabled: true),
        ])
        XCTAssertEqual(trust.checkCount, 1)
        XCTAssertTrue(monitor.isMonitoring)
        XCTAssertEqual(monitor.beginCount, 1)
        XCTAssertTrue(alerts.presented.isEmpty)
    }

    func testDisabledStartTouchesTrustRegistrationAndMonitorNever() {
        let (controller, core, monitor, trust, alerts) = makeSetup()
        controller.start(accelerator: "Meta+K+K", enabled: false)
        XCTAssertEqual(trust.checkCount, 0)
        XCTAssertTrue(core.quickTranslate.shortcutAttempts.isEmpty)
        XCTAssertFalse(monitor.isMonitoring)
        XCTAssertTrue(alerts.presented.isEmpty)
        controller.applyFromSettings(accelerator: "Meta+K+K", enabled: false)
        XCTAssertTrue(core.quickTranslate.shortcutAttempts.isEmpty)
        XCTAssertEqual(monitor.endCount, 0)
    }

    func testTrustMissingShowsAccessibilityDialogAndRegistersNothing() {
        let (controller, core, monitor, trust, alerts) = makeSetup(trusted: false)
        controller.start(accelerator: "CommandOrControl+C+C", enabled: true)
        XCTAssertEqual(trust.checkCount, 1)
        XCTAssertTrue(core.quickTranslate.shortcutAttempts.isEmpty)
        XCTAssertFalse(monitor.isMonitoring)
        let alert = alerts.presented.first
        XCTAssertEqual(alert?.style, .informational)
        XCTAssertEqual(alert?.title, "Accessibility permission required")
        XCTAssertEqual(alert?.message, "Enable the quick translate shortcut")
        XCTAssertEqual(alert?.detail, QuickTranslateCopy.accessibilityDetail)
        XCTAssertEqual(alert?.buttons, ["Open System Settings", "Later"])
        alert?.onSelect?(0)
        XCTAssertEqual(trust.promptCount, 1)
        alert?.onSelect?(1)
        XCTAssertEqual(trust.promptCount, 1)
    }

    func testRegistrationFailureShowsUnavailableWithReason() {
        let (controller, core, monitor, _, alerts) = makeSetup()
        core.quickTranslate.setShortcutError = setShortcutError(
            "Primary modifier \"alt\" is not supported for the global quick-translate shortcut"
        )
        controller.start(accelerator: "Alt+K+K", enabled: true)
        let alert = alerts.presented.first
        XCTAssertEqual(alert?.style, .warning)
        XCTAssertEqual(alert?.title, "Quick Translate unavailable")
        XCTAssertEqual(alert?.message, "Quick translate shortcut could not be registered")
        XCTAssertEqual(alert?.detail, QuickTranslateCopy.unavailableDetail + "\n\nDetails: "
            + "Primary modifier \"alt\" is not supported for the global quick-translate shortcut")
        XCTAssertEqual(alert?.buttons, ["OK"])
        XCTAssertFalse(monitor.isMonitoring)
    }

    func testUnchangedSettingsChangeIsNoOp() {
        let (controller, core, monitor, trust, alerts) = makeSetup()
        controller.start(accelerator: "CommandOrControl+C+C", enabled: true)
        controller.applyFromSettings(accelerator: "CommandOrControl+C+C", enabled: true)
        XCTAssertEqual(core.quickTranslate.shortcutAttempts.count, 1)
        XCTAssertEqual(trust.checkCount, 1)
        XCTAssertEqual(monitor.beginCount, 1)
        XCTAssertTrue(alerts.presented.isEmpty)
    }

    func testDisableStopsKeyMonitorWithoutRegistering() {
        let (controller, core, monitor, _, _) = makeSetup()
        controller.start(accelerator: "CommandOrControl+C+C", enabled: true)
        controller.applyFromSettings(accelerator: "CommandOrControl+C+C", enabled: false)
        XCTAssertFalse(monitor.isMonitoring)
        XCTAssertEqual(monitor.endCount, 1)
        XCTAssertEqual(core.quickTranslate.shortcutAttempts.count, 1)
    }

    func testReEnableAfterDisableReRunsGate() {
        let (controller, core, monitor, trust, alerts) = makeSetup()
        controller.start(accelerator: "CommandOrControl+C+C", enabled: true)
        controller.applyFromSettings(accelerator: "CommandOrControl+C+C", enabled: false)
        trust.trusted = false
        controller.applyFromSettings(accelerator: "CommandOrControl+C+C", enabled: true)
        XCTAssertEqual(trust.checkCount, 2)
        XCTAssertFalse(monitor.isMonitoring)
        XCTAssertEqual(alerts.presented.count, 1)
        trust.trusted = true
        controller.applyFromSettings(accelerator: "Meta+K+K", enabled: true)
        XCTAssertEqual(trust.checkCount, 3)
        XCTAssertTrue(monitor.isMonitoring)
        XCTAssertEqual(core.quickTranslate.shortcutAttempts.last, ShortcutAttempt(
            accelerator: "Meta+K+K",
            enabled: true
        ))
    }

    func testReRegisterFailureKeepsPreviousAndShowsNotApplied() {
        let (controller, core, monitor, _, alerts) = makeSetup()
        controller.start(accelerator: "CommandOrControl+C+C", enabled: true)
        core.quickTranslate.setShortcutError = setShortcutError("boom")
        controller.applyFromSettings(accelerator: "Meta+X+X", enabled: true)
        let alert = alerts.presented.first
        XCTAssertEqual(alert?.title, "Quick Translate shortcut not applied")
        XCTAssertEqual(alert?.message, "The new quick-translate shortcut could not be registered")
        XCTAssertEqual(
            alert?.detail,
            "The previous shortcut \"⌘+C+C\" remains active.\n\nDetails: boom"
        )
        XCTAssertTrue(monitor.isMonitoring)
        core.quickTranslate.setShortcutError = nil
        controller.applyFromSettings(accelerator: "Meta+Y+Y", enabled: true)
        XCTAssertEqual(core.quickTranslate.shortcutAttempts.last, ShortcutAttempt(
            accelerator: "Meta+Y+Y",
            enabled: true
        ))
        XCTAssertEqual(monitor.beginCount, 1)
        XCTAssertEqual(alerts.presented.count, 1)
    }

    func testNotAppliedAfterFailedFirstRegistrationNamesNoPrevious() {
        let (controller, core, _, _, alerts) = makeSetup()
        core.quickTranslate.setShortcutError = setShortcutError("hook start failed")
        controller.start(accelerator: "CommandOrControl+C+C", enabled: true)
        XCTAssertEqual(alerts.presented.first?.title, "Quick Translate unavailable")
        controller.applyFromSettings(accelerator: "Meta+K+K", enabled: true)
        XCTAssertEqual(
            alerts.presented.last?.detail,
            "The previous shortcut \"(none)\" remains active.\n\nDetails: hook start failed"
        )
    }

    func testKeydownsForwardToCoreInArrivalOrder() {
        let (controller, core, monitor, _, _) = makeSetup()
        controller.start(accelerator: "CommandOrControl+C+C", enabled: true)
        monitor.press(KeyEvent(key: "C", meta: true, ctrl: false, alt: false, shift: false))
        monitor.press(KeyEvent(key: "X", meta: false, ctrl: false, alt: false, shift: false))
        XCTAssertEqual(core.quickTranslate.chordKeyEvents, [
            KeyEvent(key: "C", meta: true, ctrl: false, alt: false, shift: false),
            KeyEvent(key: "X", meta: false, ctrl: false, alt: false, shift: false),
        ])
    }

    func testChordForwardingFailureStopsMonitorAndAlertsUnavailableOnce() async {
        let (controller, core, monitor, _, alerts) = makeSetup()
        core.quickTranslate.chordKeyError = setShortcutError("core runtime unavailable")
        controller.start(accelerator: "CommandOrControl+C+C", enabled: true)
        monitor.press(KeyEvent(key: "C", meta: true, ctrl: false, alt: false, shift: false))
        await waitForPendingWork(nanoseconds: 60_000_000)
        XCTAssertEqual(core.quickTranslate.chordKeyEvents.count, 1)
        XCTAssertFalse(monitor.isMonitoring)
        XCTAssertEqual(monitor.endCount, 1)
        XCTAssertEqual(alerts.presented.count, 1)
        let alert = alerts.presented.first
        XCTAssertEqual(alert?.title, "Quick Translate unavailable")
        XCTAssertEqual(alert?.message, "Quick translate shortcut could not be registered")
        XCTAssertEqual(
            alert?.detail,
            QuickTranslateCopy.unavailableDetail + "\n\nDetails: core runtime unavailable"
        )
        monitor.press(KeyEvent(key: "C", meta: true, ctrl: false, alt: false, shift: false))
        await waitForPendingWork(nanoseconds: 60_000_000)
        XCTAssertEqual(alerts.presented.count, 1)
        XCTAssertEqual(core.quickTranslate.chordKeyEvents.count, 1)
    }

    func testRepeatKeyDownNeverReachesCoreWhileFreshPressDoes() {
        let (controller, core, monitor, _, alerts) = makeSetup()
        controller.start(accelerator: "CommandOrControl+C+C", enabled: true)
        guard let repeatEvent = makeKeyDownEvent(
            keyCode: 8,
            characters: "c",
            modifiers: [.command],
            isRepeat: true
        ), let freshEvent = makeKeyDownEvent(
            keyCode: 8,
            characters: "c",
            modifiers: [.command],
            isRepeat: false
        ) else {
            XCTFail("could not construct a synthetic key-down event")
            return
        }
        monitor.forward(repeatEvent)
        XCTAssertTrue(core.quickTranslate.chordKeyEvents.isEmpty)
        monitor.forward(freshEvent)
        XCTAssertEqual(core.quickTranslate.chordKeyEvents.count, 1)
        XCTAssertEqual(core.quickTranslate.chordKeyEvents.first?.key, "C")
        XCTAssertTrue(alerts.presented.isEmpty)
        XCTAssertTrue(monitor.isMonitoring)
    }

    func testStartWithUnsupportedKeyFailsRegistrationWithRegistrarReason() {
        let (controller, core, monitor, _, alerts) = makeSetup()
        controller.start(accelerator: "Meta+ArrowLeft+ArrowLeft", enabled: true)
        XCTAssertTrue(core.quickTranslate.shortcutAttempts.isEmpty)
        XCTAssertFalse(monitor.isMonitoring)
        XCTAssertEqual(alerts.presented.first?.title, "Quick Translate unavailable")
        XCTAssertEqual(
            alerts.presented.first?.detail,
            QuickTranslateCopy.unavailableDetail
                + "\n\nDetails: Unsupported key \"Arrowleft\" for global shortcut"
        )
    }

    func testReRegisterWithUnsupportedKeyKeepsPreviousShortcut() {
        let (controller, core, monitor, _, alerts) = makeSetup()
        controller.start(accelerator: "CommandOrControl+C+C", enabled: true)
        controller.applyFromSettings(accelerator: "Meta+ArrowLeft+ArrowLeft", enabled: true)
        XCTAssertEqual(core.quickTranslate.shortcutAttempts.count, 1)
        XCTAssertTrue(monitor.isMonitoring)
        XCTAssertEqual(alerts.presented.first?.title, "Quick Translate shortcut not applied")
        XCTAssertEqual(
            alerts.presented.first?.detail,
            "The previous shortcut \"⌘+C+C\" remains active.\n\nDetails: "
                + "Unsupported key \"Arrowleft\" for global shortcut"
        )
        controller.applyFromSettings(accelerator: "Meta+K+K", enabled: true)
        XCTAssertEqual(core.quickTranslate.shortcutAttempts.last, ShortcutAttempt(
            accelerator: "Meta+K+K",
            enabled: true
        ))
        XCTAssertTrue(monitor.isMonitoring)
    }

    func testFailedStartThenChangeStartsMonitors() {
        let (controller, core, monitor, _, alerts) = makeSetup()
        core.quickTranslate.setShortcutError = setShortcutError("hook start failed")
        controller.start(accelerator: "CommandOrControl+C+C", enabled: true)
        XCTAssertFalse(monitor.isMonitoring)
        XCTAssertEqual(alerts.presented.count, 1)
        core.quickTranslate.setShortcutError = nil
        controller.applyFromSettings(accelerator: "Meta+K+K", enabled: true)
        XCTAssertTrue(monitor.isMonitoring)
        XCTAssertEqual(monitor.beginCount, 1)
        XCTAssertEqual(alerts.presented.count, 1)
        XCTAssertEqual(core.quickTranslate.shortcutAttempts.last, ShortcutAttempt(
            accelerator: "Meta+K+K",
            enabled: true
        ))
    }

    func testStopEndsMonitorOnlyWhileActive() {
        let (controller, _, monitor, _, _) = makeSetup()
        controller.stop()
        XCTAssertEqual(monitor.endCount, 0)
        controller.start(accelerator: "CommandOrControl+C+C", enabled: true)
        controller.stop()
        XCTAssertEqual(monitor.endCount, 1)
        controller.stop()
        XCTAssertEqual(monitor.endCount, 1)
    }
}
