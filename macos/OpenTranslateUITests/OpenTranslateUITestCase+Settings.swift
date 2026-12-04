import Foundation
import XCTest

@MainActor
extension OpenTranslateUITestCase {
    static var settingsTabTitles: [String] {
        ["General", "Providers", "Shortcuts", "Advanced", "About"]
    }

    var settingsWindow: XCUIElement {
        app.windows.matching(identifier: "com_apple_SwiftUI_Settings_window").firstMatch
    }

    var settingsScrollArea: XCUIElement {
        settingsWindow.scrollViews.firstMatch
    }

    func openSettings() throws {
        app.activate()
        app.typeKey(XCUIKeyboardKey(rawValue: ","), modifierFlags: [.command])
        try waitForVisible(anyElement(identifier: "General"), "Settings window General tab")
    }

    func openSettingsTab(_ title: String) throws {
        try click(anyElement(identifier: title), "\(title) tab")
    }

    func closeSettings() throws {
        try openSettingsTab("General")
        app.typeKey(XCUIKeyboardKey(rawValue: "w"), modifierFlags: [.command])
        try waitForHidden(anyElement(identifier: "General"), "Settings window after close")
    }

    func revealInSettings(_ element: XCUIElement, _ label: String) throws {
        try waitForVisible(element, label)
        let scrollArea = settingsScrollArea
        var scrollTries = 0
        while !element.isHittable && scrollTries < 6, scrollArea.exists {
            scrollArea.swipeUp()
            scrollTries += 1
        }
    }

    func settingsClick(_ element: XCUIElement, _ label: String) throws {
        try revealInSettings(element, label)
        try click(element, label)
    }

    func settingsEnterText(_ text: String, into element: XCUIElement, _ label: String) throws {
        try revealInSettings(element, label)
        try enterText(text, into: element, label)
    }

    func popupButton(_ identifier: String) -> XCUIElement {
        let roles = NSPredicate(
            format: "elementType == %@ OR elementType == %@",
            NSNumber(value: XCUIElement.ElementType.popUpButton.rawValue),
            NSNumber(value: XCUIElement.ElementType.menuButton.rawValue)
        )
        return app.descendants(matching: .any)
            .matching(identifier: identifier)
            .matching(roles)
            .firstMatch
    }

    func menuOption(_ title: String, in popup: XCUIElement) -> XCUIElement {
        popup.descendants(matching: .menuItem).matching(
            NSPredicate(format: "title == %@ OR label == %@", title, title)
        ).firstMatch
    }

    func selectOption(
        _ option: String,
        in identifier: String,
        _ label: String,
        file: StaticString = #filePath,
        line: UInt = #line
    ) throws {
        let control = popupButton(identifier)
        try revealInSettings(control, label)
        try click(control, label)
        let optionItem = menuOption(option, in: control)
        guard optionItem.waitForExistence(timeout: stepTimeout) else {
            app.typeKey(.escape, modifierFlags: [])
            throw UIStepFailure(
                message: "expected menu option \(option); "
                    + "state after waiting: \(elementState(optionItem))",
                file: file,
                line: line
            )
        }
        optionItem.click()
    }

    func secureField(_ identifier: String) -> XCUIElement {
        app.secureTextFields.matching(identifier: identifier).firstMatch
    }

    func alertButton(_ title: String) -> XCUIElement {
        settingsWindow.sheets.firstMatch.buttons.matching(
            NSPredicate(format: "label == %@ OR title == %@", title, title)
        ).firstMatch
    }

    func waitSaved() throws {
        try waitForVisible(textElement(equalTo: "Saved"), "Saved notice")
    }

    func saveMessageContaining(_ fragment: String) -> XCUIElement {
        app.staticTexts.matching(
            NSPredicate(
                format: "identifier == %@ AND (label CONTAINS %@ OR value CONTAINS %@)",
                "Save message",
                fragment,
                fragment
            )
        ).firstMatch
    }

    func pickFixtureThroughOpenPanel(named fileName: String, contents: String) throws {
        let fileURL = try stageFixtureFile(named: fileName, contents: contents)
        try selectStagedFileThroughOpenPanel(
            browseButton: button("google.credentialsJsonPath.browse"),
            browseLabel: "credentials Browse button",
            fileURL: fileURL,
            revealTypeFilter: false
        )
    }
}
