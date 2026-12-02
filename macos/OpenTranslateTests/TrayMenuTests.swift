import XCTest

@MainActor
final class StubTerminator: AppTerminating {
    private(set) var terminateCount = 0

    func terminateApplication() {
        terminateCount += 1
    }
}

@MainActor
final class TrayMenuTests: XCTestCase {
    private func makeSetup() -> (MenuBarController, FakeCore, StubFocus, StubTerminator) {
        let core = FakeCore()
        let focus = StubFocus()
        let terminator = StubTerminator()
        let controller = MenuBarController(
            focus: focus,
            core: core,
            gate: MainWindowCloseGate(),
            terminator: terminator
        )
        return (controller, core, focus, terminator)
    }

    func testOpenEntryReopensAndFocusesTheMainWindow() {
        let (controller, _, focus, terminator) = makeSetup()
        controller.openMainWindow()
        XCTAssertEqual(focus.focusCount, 1)
        XCTAssertEqual(terminator.terminateCount, 0)
    }

    func testQuickTranslateEntryBringsTheWindowForwardBeforeTheCoreRead() {
        let (controller, core, focus, _) = makeSetup()
        controller.triggerQuickTranslate()
        XCTAssertEqual(core.quickTranslate.quickTranslateNowCalls, 1)
        XCTAssertEqual(focus.focusCount, 1)
    }

    func testQuickTranslateEntryWithNonEmptyClipboardDeliversTextAfterTheFocus() {
        let steps = StepRecorder()
        let core = FakeCore()
        core.setClipboard(clipboard: TrayClipboardSpy(text: "  copied  ", steps: steps))
        core.setQuickTranslateEvents(events: TrayEventsSpy(steps: steps))
        let controller = MenuBarController(
            focus: TrayFocusSpy(steps: steps),
            core: core,
            gate: MainWindowCloseGate(),
            terminator: StubTerminator()
        )
        controller.triggerQuickTranslate()
        XCTAssertEqual(steps.steps, ["focus", "read", "emit:copied"])
    }

    func testQuickTranslateEntryWithEmptyClipboardStillBringsTheWindowForward() {
        let steps = StepRecorder()
        let core = FakeCore()
        core.setClipboard(clipboard: TrayClipboardSpy(text: "   ", steps: steps))
        core.setQuickTranslateEvents(events: TrayEventsSpy(steps: steps))
        let controller = MenuBarController(
            focus: TrayFocusSpy(steps: steps),
            core: core,
            gate: MainWindowCloseGate(),
            terminator: StubTerminator()
        )
        controller.triggerQuickTranslate()
        XCTAssertEqual(steps.steps, ["focus", "read"])
        XCTAssertEqual(core.quickTranslate.quickTranslateNowCalls, 1)
    }

    func testMenuEntriesMatchTodayOrderAndLabels() {
        XCTAssertEqual(TrayMenuEntry.allCases, [.openMain, .quickTranslate, .separator, .quit])
        XCTAssertEqual(TrayMenuEntry.openMain.label, "Open OpenTranslate")
        XCTAssertEqual(TrayMenuEntry.quickTranslate.label, "Quick Translate")
        XCTAssertEqual(TrayMenuEntry.separator.label, "")
        XCTAssertEqual(TrayMenuEntry.quit.label, "Quit")
        for entry in TrayMenuEntry.allCases {
            XCTAssertEqual(entry.accessibilityIdentifier, entry.label)
        }
    }

    func testQuitEntryTerminatesTheApplication() {
        let (controller, _, focus, terminator) = makeSetup()
        controller.quit()
        XCTAssertEqual(terminator.terminateCount, 1)
        XCTAssertEqual(focus.focusCount, 0)
    }

    func testQuitEntryMarksQuittingThroughTheGate() {
        let core = FakeCore()
        core.quickTranslate.closeDecisionValue = .ask
        let gate = MainWindowCloseGate()
        let terminator = StubTerminator()
        let coordinator = MainWindowCloseCoordinator(
            core: core,
            trayVisibility: TrayVisibility(),
            hider: StubWindowHider(),
            alerts: StubCloseChoicePresenter(),
            persister: StubCloseBehaviorPersister(),
            terminator: terminator
        )
        gate.coordinator = coordinator
        let controller = MenuBarController(
            focus: StubFocus(),
            core: core,
            gate: gate,
            terminator: terminator
        )
        controller.quit()
        XCTAssertEqual(core.quickTranslate.windowCloseQueries.count, 0)
        XCTAssertTrue(coordinator.isQuitting)
        XCTAssertEqual(terminator.terminateCount, 1)
    }

    func testTrayVisibilityStartsHidden() {
        XCTAssertFalse(TrayVisibility().visible)
    }

    func testApplyTrayDrivesVisibilityLive() async {
        let recorder = SettingsEventRecorder()
        let sink = CoreEventsSink(recorder: recorder)
        let visibility = TrayVisibility()
        sink.onTrayVisibilityChange = { [weak visibility] visible in
            visibility?.setVisible(visible)
        }
        sink.applyTray(showTray: true)
        await waitForPendingWork(nanoseconds: 60_000_000)
        XCTAssertTrue(visibility.visible)
        XCTAssertEqual(recorder.showTray, true)
        sink.applyTray(showTray: false)
        await waitForPendingWork(nanoseconds: 60_000_000)
        XCTAssertFalse(visibility.visible)
        XCTAssertEqual(recorder.showTray, false)
    }

    func testApplyTrayWithoutAVisibilityHookStaysRecorded() async {
        let recorder = SettingsEventRecorder()
        let sink = CoreEventsSink(recorder: recorder)
        sink.applyTray(showTray: true)
        await waitForPendingWork(nanoseconds: 60_000_000)
        XCTAssertEqual(recorder.showTray, true)
    }
}

@MainActor
final class TrayFocusSpy: MainWindowFocusing {
    private let steps: StepRecorder

    init(steps: StepRecorder) {
        self.steps = steps
    }

    func focusMainWindow() {
        steps.record("focus")
    }
}

final class TrayClipboardSpy: Clipboard, @unchecked Sendable {
    private let text: String
    nonisolated(unsafe) private let steps: StepRecorder

    init(text: String, steps: StepRecorder) {
        self.text = text
        self.steps = steps
    }

    func readText() -> String {
        MainActor.assumeIsolated {
            steps.record("read")
        }
        return text
    }
}

final class TrayEventsSpy: QuickTranslateEvents, @unchecked Sendable {
    nonisolated(unsafe) private let steps: StepRecorder

    init(steps: StepRecorder) {
        self.steps = steps
    }

    func onQuickTranslateText(text: String) {
        MainActor.assumeIsolated {
            steps.record("emit:\(text)")
        }
    }
}
