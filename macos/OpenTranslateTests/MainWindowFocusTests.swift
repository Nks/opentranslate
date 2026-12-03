import XCTest

@MainActor
final class StepRecorder {
    var steps: [String] = []

    func record(_ step: String) {
        steps.append(step)
    }
}

@MainActor
final class MainWindowFocusTests: XCTestCase {
    func testFocusOrdersTheMainWindowFront() {
        let order = StepRecorder()
        let focus = AppKitMainWindowFocus(
            orderFront: {
                order.record("orderFront")
            }
        )
        focus.focusMainWindow()
        XCTAssertEqual(order.steps, ["orderFront"])
    }
}
