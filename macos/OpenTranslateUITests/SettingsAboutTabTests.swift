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
        waitForValue("OpenTranslate Desktop", on: nameElement, "product name")
        let summaryElement = anyElement(identifier: "about.summary")
        waitForVisible(summaryElement, "summary line")
        waitForValue(
            "MIT-licensed desktop translator with a two-pane workflow.",
            on: summaryElement,
            "summary line"
        )
        let stackElement = anyElement(identifier: "about.stack")
        waitForVisible(stackElement, "stack line")
        waitForValue(
            "Built with Swift, SwiftUI, and the OpenTranslate Rust core.",
            on: stackElement,
            "stack line"
        )
        waitForVisible(textElement(equalTo: "License"), "license label")
        waitForVisible(textElement(equalTo: "MIT"), "license value")
    }
}
