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

    func testTerminateMarksQuittingAndLetsTheCloseProceed() {
        let core = FakeCore()
        core.quickTranslate.closeDecisionValue = .hide
        let trayVisibility = TrayVisibility()
        trayVisibility.setVisible(true)
        let coordinator = MainWindowCloseCoordinator(
            core: core,
            trayVisibility: trayVisibility,
            hider: StubWindowHider(),
            alerts: StubCloseChoicePresenter(),
            persister: StubCloseBehaviorPersister(),
            terminator: StubTerminator()
        )
        let gate = MainWindowCloseGate()
        gate.coordinator = coordinator
        let delegate = OpenTranslateAppDelegate()
        delegate.closeGate = gate
        XCTAssertEqual(delegate.handleShouldTerminate(), .terminateNow)
        XCTAssertTrue(coordinator.isQuitting)
        XCTAssertTrue(coordinator.decideClose())
    }

    func testTerminateWithoutAGateStillProceeds() {
        let delegate = OpenTranslateAppDelegate()
        XCTAssertEqual(delegate.handleShouldTerminate(), .terminateNow)
    }
}
