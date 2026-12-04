import Foundation
import XCTest

@MainActor
final class SettingsAboutTabTests: OpenTranslateUITestCase {
    func testAboutTabShowsProductNameSummaryStackAndLicense() throws {
        try seedSettings(.noProviders())
        try launchApp()
        openSettings()
        openSettingsTab("About")
        let nameElement = anyElement(identifier: "about.name")
        waitForVisible(nameElement, "product name")
        XCTAssertEqual(nameElement.label, "OpenTranslate Desktop")
        let summaryElement = anyElement(identifier: "about.summary")
        waitForVisible(summaryElement, "summary line")
        XCTAssertEqual(
            summaryElement.label,
            "MIT-licensed desktop translator with a two-pane workflow."
        )
        let stackElement = anyElement(identifier: "about.stack")
        waitForVisible(stackElement, "stack line")
        XCTAssertEqual(
            stackElement.label,
            "Built with Swift, SwiftUI, and the OpenTranslate Rust core."
        )
        waitForVisible(textElement(equalTo: "License"), "license label")
        waitForVisible(textElement(equalTo: "MIT"), "license value")
    }
}
