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
    private func makeSetup() -> (
        MenuBarController,
        FakeCore,
        StubFocus,
        MainWindowRequestPresenter,
        StubTerminator
    ) {
        let core = FakeCore()
        let focus = StubFocus()
        let request = MainWindowRequestPresenter()
        let terminator = StubTerminator()
        let controller = MenuBarController(
            focus: focus,
            core: core,
            request: request,
            terminator: terminator
        )
        return (controller, core, focus, request, terminator)
    }

    func testOpenEntryReopensAndFocusesTheMainWindow() {
        let (controller, _, focus, request, terminator) = makeSetup()
        controller.openMainWindow()
        XCTAssertEqual(request.requestCount, 1)
        XCTAssertEqual(focus.focusCount, 1)
        XCTAssertEqual(terminator.terminateCount, 0)
    }

    func testSecondOpenEntryRaisesAgainAndStillFocusesTheOneWindow() {
        let (controller, _, focus, request, _) = makeSetup()
        controller.openMainWindow()
        controller.openMainWindow()
        XCTAssertEqual(request.requestCount, 2)
        XCTAssertEqual(focus.focusCount, 2)
    }

    func testQuickTranslateEntryBringsTheWindowForwardBeforeTheCoreRead() {
        let (controller, core, focus, request, _) = makeSetup()
        controller.triggerQuickTranslate()
        XCTAssertEqual(request.requestCount, 1)
        XCTAssertEqual(core.quickTranslate.quickTranslateNowCalls, 1)
        XCTAssertEqual(focus.focusCount, 1)
    }

    func testQuickTranslateEntryWithNonEmptyClipboardDeliversTextAfterTheFocus() {
        let steps = StepRecorder()
        let core = FakeCore()
        core.setClipboard(clipboard: TrayClipboardSpy(text: "  copied  ", steps: steps))
        core.setQuickTranslateEvents(events: TrayEventsSpy(steps: steps))
        let request = MainWindowRequestPresenter()
        let controller = MenuBarController(
            focus: TrayFocusSpy(steps: steps),
            core: core,
            request: request,
            terminator: StubTerminator()
        )
        controller.triggerQuickTranslate()
        XCTAssertEqual(steps.steps, ["focus", "read", "emit:copied"])
        XCTAssertEqual(request.requestCount, 1)
    }

    func testQuickTranslateEntryWithEmptyClipboardStillBringsTheWindowForward() {
        let steps = StepRecorder()
        let core = FakeCore()
        core.setClipboard(clipboard: TrayClipboardSpy(text: "   ", steps: steps))
        core.setQuickTranslateEvents(events: TrayEventsSpy(steps: steps))
        let request = MainWindowRequestPresenter()
        let controller = MenuBarController(
            focus: TrayFocusSpy(steps: steps),
            core: core,
            request: request,
            terminator: StubTerminator()
        )
        controller.triggerQuickTranslate()
        XCTAssertEqual(steps.steps, ["focus", "read"])
        XCTAssertEqual(core.quickTranslate.quickTranslateNowCalls, 1)
        XCTAssertEqual(request.requestCount, 1)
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
        let (controller, _, focus, _, terminator) = makeSetup()
        controller.quit()
        XCTAssertEqual(terminator.terminateCount, 1)
        XCTAssertEqual(focus.focusCount, 0)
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
        await waitUntil("tray shown") { visibility.visible }
        XCTAssertTrue(visibility.visible)
        XCTAssertEqual(recorder.showTray, true)
        sink.applyTray(showTray: false)
        await waitUntil("tray hidden") { !visibility.visible }
        XCTAssertFalse(visibility.visible)
        XCTAssertEqual(recorder.showTray, false)
    }

    func testApplyTrayWithoutAVisibilityHookStaysRecorded() async {
        let recorder = SettingsEventRecorder()
        let sink = CoreEventsSink(recorder: recorder)
        sink.applyTray(showTray: true)
        await waitUntil("tray event recorded without a hook") { recorder.showTray == true }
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
