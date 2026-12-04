import Foundation
import XCTest

@MainActor
final class SettingsAboutTabTests: OpenTranslateUITestCase {
    func testAboutTabShowsProductNameSummaryStackAndLicense() throws {
        try seedSettings(.noProviders())
        try launchApp()
        try openSettings()
        try openSettingsTab("About")
        let nameElement = anyElement(identifier: "about.name")
        try waitForVisible(nameElement, "product name")
        try waitForValue("OpenTranslate Desktop", on: nameElement, "product name")
        let summaryElement = anyElement(identifier: "about.summary")
        try waitForVisible(summaryElement, "summary line")
        try waitForValue(
            "MIT-licensed desktop translator with a two-pane workflow.",
            on: summaryElement,
            "summary line"
        )
        let stackElement = anyElement(identifier: "about.stack")
        try waitForVisible(stackElement, "stack line")
        try waitForValue(
            "Built with Swift, SwiftUI, and the OpenTranslate Rust core.",
            on: stackElement,
            "stack line"
        )
        try waitForVisible(textElement(equalTo: "License"), "license label")
        try waitForVisible(textElement(equalTo: "MIT"), "license value")
    }
}
