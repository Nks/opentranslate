import XCTest

@MainActor
final class StubWindowHider: MainWindowHiding {
    private(set) var hideCount = 0

    func hideMainWindow() {
        hideCount += 1
    }
}

@MainActor
final class StubCloseChoicePresenter: CloseChoicePresenting {
    private(set) var presentCount = 0
    var responseHandler: (@MainActor (MainWindowCloseChoice, Bool) -> Void)?

    func presentChoices(onResponse: @escaping @MainActor (MainWindowCloseChoice, Bool) -> Void) {
        presentCount += 1
        responseHandler = onResponse
    }

    func answer(_ choice: MainWindowCloseChoice, remember: Bool) {
        responseHandler?(choice, remember)
    }
}

@MainActor
final class StubCloseBehaviorPersister: CloseBehaviorPersisting {
    private(set) var savedBehaviors: [CloseBehavior] = []

    func persistCloseBehavior(_ behavior: CloseBehavior) async {
        savedBehaviors.append(behavior)
    }
}

@MainActor
final class MainWindowCloseCoordinatorTests: XCTestCase {
    private func makeSetup(
        decision: CloseDecision = .ask,
        trayVisible: Bool = true
    ) -> (
        MainWindowCloseCoordinator,
        FakeCore,
        TrayVisibility,
        StubWindowHider,
        StubCloseChoicePresenter,
        StubCloseBehaviorPersister,
        StubTerminator
    ) {
        let core = FakeCore()
        core.quickTranslate.closeDecisionValue = decision
        let trayVisibility = TrayVisibility()
        trayVisibility.setVisible(trayVisible)
        let hider = StubWindowHider()
        let alerts = StubCloseChoicePresenter()
        let persister = StubCloseBehaviorPersister()
        let terminator = StubTerminator()
        let coordinator = MainWindowCloseCoordinator(
            core: core,
            trayVisibility: trayVisibility,
            hider: hider,
            alerts: alerts,
            persister: persister,
            terminator: terminator
        )
        return (coordinator, core, trayVisibility, hider, alerts, persister, terminator)
    }

    func testAllowDecisionLetsTheWindowCloseWithoutAppActions() {
        let (coordinator, _, _, hider, alerts, persister, terminator) = makeSetup(decision: .allow)
        XCTAssertTrue(coordinator.decideClose())
        XCTAssertEqual(hider.hideCount, 0)
        XCTAssertEqual(alerts.presentCount, 0)
        XCTAssertTrue(persister.savedBehaviors.isEmpty)
        XCTAssertEqual(terminator.terminateCount, 0)
    }

    func testHideDecisionHidesAndPreventsTheClose() {
        let (coordinator, _, _, hider, alerts, _, terminator) = makeSetup(decision: .hide)
        XCTAssertFalse(coordinator.decideClose())
        XCTAssertEqual(hider.hideCount, 1)
        XCTAssertEqual(alerts.presentCount, 0)
        XCTAssertEqual(terminator.terminateCount, 0)
    }

    func testAskDecisionPresentsTheChoicesAndPreventsTheClose() {
        let (coordinator, core, _, hider, alerts, _, _) = makeSetup(decision: .ask)
        XCTAssertFalse(coordinator.decideClose())
        XCTAssertEqual(alerts.presentCount, 1)
        XCTAssertEqual(hider.hideCount, 0)
        XCTAssertEqual(core.quickTranslate.windowCloseQueries, [
            WindowCloseQuery(isQuitting: false, trayActive: true),
        ])
    }

    func testAskDecisionPassesTheTrayAndQuittingStateToTheCore() {
        let (coordinator, core, trayVisibility, _, alerts, _, terminator) =
            makeSetup(decision: .ask, trayVisible: false)
        coordinator.markQuitting()
        XCTAssertTrue(coordinator.decideClose())
        trayVisibility.setVisible(true)
        coordinator.markQuitting()
        XCTAssertTrue(coordinator.decideClose())
        XCTAssertEqual(core.quickTranslate.windowCloseQueries, [
            WindowCloseQuery(isQuitting: true, trayActive: false),
            WindowCloseQuery(isQuitting: true, trayActive: true),
        ])
        XCTAssertEqual(alerts.presentCount, 0)
        XCTAssertEqual(terminator.terminateCount, 0)
    }

    func testHideChoiceWithoutRememberHidesAndNeverPersists() async {
        let (coordinator, _, _, hider, _, persister, terminator) = makeSetup(decision: .ask)
        coordinator.decideClose()
        await coordinator.respond(choice: .hide, remember: false)
        XCTAssertEqual(hider.hideCount, 1)
        XCTAssertTrue(persister.savedBehaviors.isEmpty)
        XCTAssertEqual(terminator.terminateCount, 0)
    }

    func testHideChoiceWithRememberPersistsBeforeHiding() async {
        let (coordinator, _, _, hider, _, persister, _) = makeSetup(decision: .ask)
        coordinator.decideClose()
        await coordinator.respond(choice: .hide, remember: true)
        XCTAssertEqual(persister.savedBehaviors, [.hide])
        XCTAssertEqual(hider.hideCount, 1)
    }

    func testQuitChoiceWithRememberPersistsAndTerminatesWithQuittingState() async {
        let (coordinator, core, _, hider, _, persister, terminator) = makeSetup(decision: .ask)
        coordinator.decideClose()
        await coordinator.respond(choice: .quit, remember: true)
        XCTAssertEqual(persister.savedBehaviors, [.quit])
        XCTAssertEqual(terminator.terminateCount, 1)
        XCTAssertEqual(hider.hideCount, 0)
        XCTAssertTrue(coordinator.isQuitting)
        coordinator.decideClose()
        XCTAssertEqual(core.quickTranslate.windowCloseQueries.last?.isQuitting, true)
    }

    func testCancelChoiceActsOnNothing() async {
        let (coordinator, _, _, hider, _, persister, terminator) = makeSetup(decision: .ask)
        coordinator.decideClose()
        await coordinator.respond(choice: .cancel, remember: false)
        XCTAssertEqual(hider.hideCount, 0)
        XCTAssertTrue(persister.savedBehaviors.isEmpty)
        XCTAssertEqual(terminator.terminateCount, 0)
        XCTAssertFalse(coordinator.isQuitting)
    }

    func testDismissedChoiceReportsCancelSemantics() async {
        let (coordinator, _, _, hider, alerts, persister, terminator) = makeSetup(decision: .ask)
        coordinator.decideClose()
        alerts.answer(.cancel, remember: false)
        await waitForPendingWork(nanoseconds: 60_000_000)
        XCTAssertEqual(hider.hideCount, 0)
        XCTAssertTrue(persister.savedBehaviors.isEmpty)
        XCTAssertEqual(terminator.terminateCount, 0)
    }

    func testQuitChoiceActsEvenWhenPersistingTheBehaviorFailed() async {
        let core = FakeCore()
        core.quickTranslate.closeDecisionValue = .ask
        core.settingsUpdateError = makeCoreError(message: "settings are read-only")
        let bridge = SettingsDataBridge(
            core: core,
            picker: StubPicker(path: nil),
            session: ProviderSessionModel(core: core)
        )
        let trayVisibility = TrayVisibility()
        trayVisibility.setVisible(true)
        let hider = StubWindowHider()
        let alerts = StubCloseChoicePresenter()
        let terminator = StubTerminator()
        let coordinator = MainWindowCloseCoordinator(
            core: core,
            trayVisibility: trayVisibility,
            hider: hider,
            alerts: alerts,
            persister: bridge,
            terminator: terminator
        )
        coordinator.decideClose()
        alerts.answer(.quit, remember: true)
        await waitForPendingWork(nanoseconds: 60_000_000)
        XCTAssertEqual(terminator.terminateCount, 1)
        XCTAssertTrue(coordinator.isQuitting)
    }
}
