import Observation
import SwiftUI
import XCTest

@MainActor
final class TrayVisibilityObservationTests: XCTestCase {
    func testChangedWriteThroughSetVisibleNotifiesObserversOnce() {
        let visibility = TrayVisibility()
        nonisolated(unsafe) var notifications = 0
        withObservationTracking {
            MainActor.assumeIsolated {
                _ = visibility.visible
            }
        } onChange: {
            MainActor.assumeIsolated {
                notifications += 1
            }
        }
        visibility.setVisible(true)
        XCTAssertEqual(notifications, 1)
        XCTAssertTrue(visibility.visible)
    }

    func testEqualWriteThroughSetVisibleNotifiesNoObservers() {
        let visibility = TrayVisibility()
        nonisolated(unsafe) var notifications = 0
        withObservationTracking {
            MainActor.assumeIsolated {
                _ = visibility.visible
            }
        } onChange: {
            MainActor.assumeIsolated {
                notifications += 1
            }
        }
        visibility.setVisible(false)
        XCTAssertEqual(notifications, 0)
        XCTAssertFalse(visibility.visible)
    }

    func testChangedWriteThroughInsertionBindingNotifiesObserversOnce() {
        let visibility = TrayVisibility()
        nonisolated(unsafe) var notifications = 0
        let insertion = visibility.insertionBinding
        withObservationTracking {
            MainActor.assumeIsolated {
                _ = insertion.wrappedValue
            }
        } onChange: {
            MainActor.assumeIsolated {
                notifications += 1
            }
        }
        insertion.wrappedValue = true
        XCTAssertEqual(notifications, 1)
        XCTAssertTrue(visibility.visible)
    }

    func testEqualWriteThroughInsertionBindingNotifiesNoObservers() {
        let visibility = TrayVisibility()
        nonisolated(unsafe) var notifications = 0
        let insertion = visibility.insertionBinding
        withObservationTracking {
            MainActor.assumeIsolated {
                _ = insertion.wrappedValue
            }
        } onChange: {
            MainActor.assumeIsolated {
                notifications += 1
            }
        }
        insertion.wrappedValue = false
        XCTAssertEqual(notifications, 0)
        XCTAssertFalse(visibility.visible)
    }

    func testMenuBarStyleEchoOfCurrentInsertedValueNotifiesNoObservers() {
        let visibility = TrayVisibility()
        visibility.setVisible(true)
        nonisolated(unsafe) var notifications = 0
        let insertion = visibility.insertionBinding
        withObservationTracking {
            MainActor.assumeIsolated {
                _ = insertion.wrappedValue
            }
        } onChange: {
            MainActor.assumeIsolated {
                notifications += 1
            }
        }
        insertion.wrappedValue = insertion.wrappedValue
        XCTAssertEqual(notifications, 0)
        XCTAssertTrue(visibility.visible)
    }

    func testInsertionBindingGetForwardsCurrentVisibility() {
        let visibility = TrayVisibility()
        let insertion = visibility.insertionBinding
        XCTAssertFalse(insertion.wrappedValue)
        visibility.setVisible(true)
        XCTAssertTrue(insertion.wrappedValue)
    }

    func testInsertionBindingSetForwardsChangedValueToVisible() {
        let visibility = TrayVisibility()
        let insertion = visibility.insertionBinding
        insertion.wrappedValue = true
        XCTAssertTrue(visibility.visible)
        insertion.wrappedValue = false
        XCTAssertFalse(visibility.visible)
    }

    func testVisibleStartsHidden() {
        XCTAssertFalse(TrayVisibility().visible)
    }
}
