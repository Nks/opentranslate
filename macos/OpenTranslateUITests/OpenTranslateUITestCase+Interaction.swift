import Foundation
import XCTest

@MainActor
extension OpenTranslateUITestCase {
    func anyElement(identifier: String) -> XCUIElement {
        app.descendants(matching: .any).matching(identifier: identifier).firstMatch
    }

    func button(_ identifier: String) -> XCUIElement {
        app.buttons.matching(identifier: identifier).firstMatch
    }

    func textField(_ identifier: String) -> XCUIElement {
        app.textFields.matching(identifier: identifier).firstMatch
    }

    func textView(_ identifier: String) -> XCUIElement {
        app.textViews.matching(identifier: identifier).firstMatch
    }

    func toggleElement(_ identifier: String) -> XCUIElement {
        let toggleSwitch = app.switches.matching(identifier: identifier).firstMatch
        if toggleSwitch.exists {
            return toggleSwitch
        }
        return app.descendants(matching: .checkBox).matching(identifier: identifier).firstMatch
    }

    func staticText(identifier: String) -> XCUIElement {
        app.staticTexts.matching(identifier: identifier).firstMatch
    }

    func textElement(equalTo text: String, excludingIdentifier excluded: String? = nil) -> XCUIElement {
        if let excluded {
            return app.staticTexts.matching(
                NSPredicate(
                    format: "(label == %@ OR value == %@) AND identifier != %@",
                    text,
                    text,
                    excluded
                )
            ).firstMatch
        }
        return app.staticTexts.matching(
            NSPredicate(format: "label == %@ OR value == %@", text, text)
        ).firstMatch
    }

    func textElement(containing fragment: String) -> XCUIElement {
        app.staticTexts.matching(
            NSPredicate(format: "label CONTAINS %@ OR value CONTAINS %@", fragment, fragment)
        ).firstMatch
    }

    func providerControl() -> XCUIElement {
        let popupButton = app.popUpButtons.matching(identifier: "Translation provider").firstMatch
        if popupButton.exists {
            return popupButton
        }
        return app.menuButtons.matching(identifier: "Translation provider").firstMatch
    }

    func elementState(_ element: XCUIElement) -> String {
        guard element.exists else {
            return "exists=false"
        }
        return "exists=true hittable=\(element.isHittable) enabled=\(element.isEnabled)"
    }

    func waitForVisible(
        _ element: XCUIElement,
        _ label: String,
        file: StaticString = #filePath,
        line: UInt = #line
    ) throws {
        guard element.waitForExistence(timeout: stepTimeout) else {
            throw UIStepFailure(
                message: "expected visible: \(label); state after waiting: \(elementState(element))",
                file: file,
                line: line
            )
        }
    }

    func waitForHidden(
        _ element: XCUIElement,
        _ label: String,
        file: StaticString = #filePath,
        line: UInt = #line
    ) throws {
        guard element.waitForNonExistence(timeout: stepTimeout) else {
            throw UIStepFailure(
                message: "expected gone: \(label); state after waiting: \(elementState(element))",
                file: file,
                line: line
            )
        }
    }

    func attachAppStateOnWaitFailure() {
        let attachment = XCTAttachment(string: app.debugDescription)
        attachment.lifetime = .keepAlways
        add(attachment)
    }

    func waitForValue(
        _ value: String,
        on element: XCUIElement,
        _ label: String,
        file: StaticString = #filePath,
        line: UInt = #line
    ) throws {
        let predicate = NSPredicate(format: "value == %@", value)
        let expectation = XCTNSPredicateExpectation(predicate: predicate, object: element)
        let result = XCTWaiter().wait(for: [expectation], timeout: stepTimeout)
        guard result == .completed else {
            attachAppStateOnWaitFailure()
            throw UIStepFailure(
                message: "expected value '\(value)' on \(label); "
                    + "state after waiting: \(elementState(element))",
                file: file,
                line: line
            )
        }
    }

    func waitForEmptyValue(
        on element: XCUIElement,
        _ label: String,
        file: StaticString = #filePath,
        line: UInt = #line
    ) throws {
        let predicate = NSPredicate(format: "value == nil OR value == ''")
        let expectation = XCTNSPredicateExpectation(predicate: predicate, object: element)
        let result = XCTWaiter().wait(for: [expectation], timeout: stepTimeout)
        guard result == .completed else {
            throw UIStepFailure(
                message: "expected empty value on \(label); "
                    + "state after waiting: \(elementState(element))",
                file: file,
                line: line
            )
        }
    }

    func waitForEnabled(
        _ element: XCUIElement,
        _ enabled: Bool,
        _ label: String,
        file: StaticString = #filePath,
        line: UInt = #line
    ) throws {
        let predicate = NSPredicate(format: "isEnabled == %@", NSNumber(value: enabled))
        let expectation = XCTNSPredicateExpectation(predicate: predicate, object: element)
        let result = XCTWaiter().wait(for: [expectation], timeout: stepTimeout)
        guard result == .completed else {
            throw UIStepFailure(
                message: "expected enabled=\(enabled) on \(label); "
                    + "state after waiting: \(elementState(element))",
                file: file,
                line: line
            )
        }
    }

    func click(
        _ element: XCUIElement,
        _ label: String,
        file: StaticString = #filePath,
        line: UInt = #line
    ) throws {
        try waitForVisible(element, label, file: file, line: line)
        guard element.isHittable else {
            throw UIStepFailure(
                message: "expected hittable: \(label); state: \(elementState(element))",
                file: file,
                line: line
            )
        }
        element.click()
    }

    func enterText(_ text: String, into element: XCUIElement, _ label: String) throws {
        try click(element, label)
        app.typeKey(XCUIKeyboardKey(rawValue: "a"), modifierFlags: [.command])
        app.typeKey(.delete, modifierFlags: [])
        if !text.isEmpty {
            element.typeText(text)
        }
    }

    func runTranslation(
        server: FakeTranslationServer,
        baseRoutes: [FakeTranslationServer.Route],
        bodyJSON: String,
        text: String
    ) async throws {
        try await server.script(
            baseRoutes + [LibreTranslateFixtures.translateRoute(bodyJSON: bodyJSON)]
        )
        try enterText(text, into: textView("Source text"), "source pane")
    }

    func pickLanguage(code: String, in selectorIdentifier: String) throws {
        try click(button(selectorIdentifier), "language selector \(selectorIdentifier)")
        try click(button(code), "language row \(code)")
        try waitForHidden(textField("Search languages..."), "language popover after \(code)")
    }

    func openHistoryWindow() throws {
        if !historyWindow.exists {
            try click(button("History"), "History toolbar button")
        }
        try waitForVisible(historyWindow, "History window")
    }

    func closeHistoryWindow() throws {
        try click(textField("Search history"), "history search field")
        app.typeKey(XCUIKeyboardKey(rawValue: "w"), modifierFlags: [.command])
        try waitForHidden(historyWindow, "History window")
    }

    func historyRows() -> XCUIElementQuery {
        app.buttons.matching(identifier: "Reopen in editor")
    }

    func assertHistoryRowCount(
        _ count: Int,
        file: StaticString = #filePath,
        line: UInt = #line
    ) throws {
        let rows = historyRows()
        if count > 0 {
            guard rows.element(boundBy: count - 1).waitForExistence(timeout: stepTimeout) else {
                throw UIStepFailure(
                    message: "history never showed \(count) rows; state of row \(count): "
                        + elementState(rows.element(boundBy: count - 1)),
                    file: file,
                    line: line
                )
            }
        }
        let rowAfterBound = rows.element(boundBy: count)
        guard rowAfterBound.waitForNonExistence(timeout: stepTimeout) else {
            throw UIStepFailure(
                message: "history still shows more than \(count) rows; state of row \(count + 1): "
                    + elementState(rowAfterBound),
                file: file,
                line: line
            )
        }
    }

    func translatedValueElement(_ text: String) -> XCUIElement {
        app.staticTexts.matching(
            NSPredicate(
                format: "identifier == %@ AND value == %@",
                "Translated text",
                text
            )
        ).firstMatch
    }

    func waitTranslatedValue(
        _ text: String,
        file: StaticString = #filePath,
        line: UInt = #line
    ) throws {
        guard translatedValueElement(text).waitForExistence(timeout: stepTimeout) else {
            throw UIStepFailure(
                message: "expected translated output '\(text)'; "
                    + "state: \(elementState(translatedValueElement(text)))",
                file: file,
                line: line
            )
        }
    }

    func rowButton(boundBy index: Int, identifier: String) -> XCUIElement {
        app.buttons.matching(identifier: identifier).element(boundBy: index)
    }
}
