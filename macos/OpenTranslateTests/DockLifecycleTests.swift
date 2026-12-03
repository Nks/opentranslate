import XCTest

@MainActor
final class DockLifecycleTests: XCTestCase {
    func testReopenAlwaysBringsTheMainWindowForward() {
        let delegate = OpenTranslateAppDelegate()
        let focus = StubFocus()
        delegate.mainFocus = focus
        XCTAssertTrue(delegate.handleReopen())
        XCTAssertEqual(focus.focusCount, 1)
    }

    func testReopenRaisesOneMainWindowOpenRequest() {
        let delegate = OpenTranslateAppDelegate()
        let focus = StubFocus()
        let request = MainWindowRequestPresenter()
        delegate.mainFocus = focus
        delegate.mainRequest = request
        XCTAssertTrue(delegate.handleReopen())
        XCTAssertEqual(request.requestCount, 1)
        XCTAssertEqual(focus.focusCount, 1)
    }

    func testReopenWithoutAPresenterStillFocuses() {
        let delegate = OpenTranslateAppDelegate()
        let focus = StubFocus()
        delegate.mainFocus = focus
        XCTAssertTrue(delegate.handleReopen())
        XCTAssertEqual(focus.focusCount, 1)
    }

    func testStartOnceRunsTheHandlerOnlyOncePerProcess() async {
        let delegate = OpenTranslateAppDelegate()
        let counter = StartHandlerCounter()
        let start: @MainActor () async -> Void = {
            counter.runs += 1
        }
        delegate.startOnce(start)
        delegate.startOnce(start)
        await waitUntil("the one start handler started") { delegate.startupTask != nil }
        await delegate.startupTask?.value
        XCTAssertEqual(counter.runs, 1)
        XCTAssertNotNil(delegate.startupTask)
    }

    @MainActor
    private final class StartHandlerCounter {
        var runs = 0
    }

    func testQuitBehaviorTerminatesAfterTheLastWindowCloses() {
        let delegate = OpenTranslateAppDelegate()
        delegate.closeBehavior = .quit
        XCTAssertTrue(delegate.handleShouldTerminateAfterLastWindowClosed())
    }

    func testHideBehaviorKeepsTheAppRunningAfterTheLastWindowCloses() {
        let delegate = OpenTranslateAppDelegate()
        delegate.closeBehavior = .hide
        XCTAssertFalse(delegate.handleShouldTerminateAfterLastWindowClosed())
    }

    func testAskBehaviorKeepsTheAppRunningAfterTheLastWindowCloses() {
        let delegate = OpenTranslateAppDelegate()
        delegate.closeBehavior = .ask
        XCTAssertFalse(delegate.handleShouldTerminateAfterLastWindowClosed())
    }

    func testDefaultCloseBehaviorKeepsTheAppRunningAfterTheLastWindowCloses() {
        XCTAssertFalse(OpenTranslateAppDelegate().handleShouldTerminateAfterLastWindowClosed())
    }

    func testCloseBehaviorWireTextRoundTrips() {
        for behavior in [CloseBehavior.ask, .hide, .quit] {
            XCTAssertEqual(
                CloseBehavior(wireText: SettingsSliceJSON.closeBehaviorText(behavior)),
                behavior
            )
        }
    }

    func testUnknownCloseBehaviorWireTextFallsBackToAsk() {
        XCTAssertEqual(CloseBehavior(wireText: "nonsense"), .ask)
    }

    func testCoreCloseBehaviorEventUpdatesTheTerminationDecision() async {
        let recorder = SettingsEventRecorder()
        let sink = CoreEventsSink(recorder: recorder)
        let delegate = OpenTranslateAppDelegate()
        sink.onCloseBehaviorChange = { [weak delegate] text in
            delegate?.closeBehavior = CloseBehavior(wireText: text)
        }
        sink.applyCloseBehavior(behavior: "quit")
        await waitUntil("the quit behavior reached the delegate") { delegate.closeBehavior == .quit }
        XCTAssertTrue(delegate.handleShouldTerminateAfterLastWindowClosed())
        XCTAssertEqual(recorder.closeBehavior, "quit")
        sink.applyCloseBehavior(behavior: "ask")
        await waitUntil("the ask behavior reached the delegate") { delegate.closeBehavior == .ask }
        XCTAssertFalse(delegate.handleShouldTerminateAfterLastWindowClosed())
    }

    func testCoreCloseBehaviorEventWithoutAListenerStaysRecorded() async {
        let recorder = SettingsEventRecorder()
        let sink = CoreEventsSink(recorder: recorder)
        sink.applyCloseBehavior(behavior: "quit")
        await waitUntil("the close behavior reached the recorder") {
            recorder.closeBehavior == "quit"
        }
        XCTAssertEqual(recorder.closeBehavior, "quit")
    }
}
