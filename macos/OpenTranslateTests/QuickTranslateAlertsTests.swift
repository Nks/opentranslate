import AppKit
import XCTest

@MainActor
final class ModalCollector {
    var presented: [QuickTranslateAlert] = []
}

@MainActor
final class QuickTranslateAlertsTests: XCTestCase {
    private func makeAlert() -> QuickTranslateAlert {
        QuickTranslateAlert(
            style: .warning,
            title: "Quick Translate unavailable",
            message: "Quick translate shortcut could not be registered",
            detail: "some detail",
            buttons: ["OK"],
            onSelect: nil
        )
    }

    func testAlertWithoutAWindowIsPresentedAfterTheCallerReturns() async {
        let collector = ModalCollector()
        let alerts = AppKitQuickTranslateAlerts(
            keyWindowProvider: {
                nil
            },
            activate: {
            },
            modalPresenter: { alert in
                collector.presented.append(alert)
            }
        )
        alerts.present(makeAlert())
        XCTAssertTrue(collector.presented.isEmpty)
        await waitUntil("the alert reached the modal presenter") {
            collector.presented.count == 1
        }
        XCTAssertEqual(collector.presented.count, 1)
        XCTAssertEqual(collector.presented.first?.title, "Quick Translate unavailable")
    }
}
