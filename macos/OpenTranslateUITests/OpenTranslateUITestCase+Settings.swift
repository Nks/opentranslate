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

    func openSettings() {
        app.activate()
        app.typeKey(XCUIKeyboardKey(rawValue: ","), modifierFlags: [.command])
        waitForVisible(anyElement(identifier: "General"), "Settings window General tab")
    }

    func openSettingsTab(_ title: String) {
        click(anyElement(identifier: title), "\(title) tab")
    }

    func closeSettings() {
        openSettingsTab("General")
        app.typeKey(XCUIKeyboardKey(rawValue: "w"), modifierFlags: [.command])
        waitForHidden(anyElement(identifier: "General"), "Settings window after close")
    }

    func revealInSettings(_ element: XCUIElement, _ label: String) {
        waitForVisible(element, label)
        let scrollArea = settingsScrollArea
        var scrollTries = 0
        while !element.isHittable && scrollTries < 6, scrollArea.exists {
            scrollArea.swipeUp()
            scrollTries += 1
        }
    }

    func settingsClick(_ element: XCUIElement, _ label: String) {
        revealInSettings(element, label)
        click(element, label)
    }

    func settingsEnterText(_ text: String, into element: XCUIElement, _ label: String) {
        revealInSettings(element, label)
        enterText(text, into: element, label)
    }

    func popupButton(_ identifier: String) -> XCUIElement {
        let popup = app.popUpButtons.matching(identifier: identifier).firstMatch
        if popup.exists {
            return popup
        }
        return app.menuButtons.matching(identifier: identifier).firstMatch
    }

    func menuOption(_ title: String) -> XCUIElement {
        app.menuItems.matching(
            NSPredicate(format: "title == %@ OR label == %@", title, title)
        ).firstMatch
    }

    func selectOption(_ option: String, in identifier: String, _ label: String) {
        let control = popupButton(identifier)
        revealInSettings(control, label)
        click(control, label)
        let optionItem = menuOption(option)
        guard optionItem.waitForExistence(timeout: stepTimeout) else {
            app.typeKey(.escape, modifierFlags: [])
            XCTFail(
                "expected menu option \(option); "
                    + "state after waiting: \(elementState(optionItem))"
            )
            return
        }
        optionItem.click()
    }

    func secureField(_ identifier: String) -> XCUIElement {
        app.secureTextFields.matching(identifier: identifier).firstMatch
    }

    func labeledButton(_ title: String) -> XCUIElement {
        app.buttons.matching(
            NSPredicate(format: "label == %@ OR title == %@", title, title)
        ).firstMatch
    }

    func waitSaved() {
        waitForVisible(textElement(equalTo: "Saved"), "Saved notice")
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
        let fileURL = try testDataDirectory.appendingPathComponent(fileName)
        try contents.write(to: fileURL, atomically: true, encoding: .utf8)
        click(button("google.credentialsJsonPath.browse"), "credentials Browse button")
        let panel = app.dialogs.firstMatch
        waitForVisible(panel, "credentials file open panel")
        app.typeKey(XCUIKeyboardKey(rawValue: "g"), modifierFlags: [.command, .shift])
        let gotoSheet = panel.sheets.firstMatch
        waitForVisible(gotoSheet, "go to folder sheet")
        let gotoField = gotoSheet.textFields.firstMatch
        waitForVisible(gotoField, "go to folder field")
        click(gotoField, "go to folder field")
        gotoField.typeText(fileURL.path)
        app.typeKey(.return, modifierFlags: [])
        let openButton = panel.buttons.matching(
            NSPredicate(format: "label == %@ OR title == %@", "Open", "Open")
        ).firstMatch
        waitForEnabled(openButton, true, "file open panel Open button")
        click(openButton, "file open panel Open button")
    }
}
