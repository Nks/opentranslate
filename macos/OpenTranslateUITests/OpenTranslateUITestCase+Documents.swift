import Foundation
import XCTest

@MainActor
extension OpenTranslateUITestCase {
    var documentsWindow: XCUIElement {
        app.windows["Documents"]
    }

    var documentsScrollArea: XCUIElement {
        documentsWindow.scrollViews.firstMatch
    }

    func documentButton(_ identifier: String) -> XCUIElement {
        documentsWindow.buttons.matching(identifier: identifier).firstMatch
    }

    func documentAnyElement(_ identifier: String) -> XCUIElement {
        documentsWindow.descendants(matching: .any).matching(identifier: identifier).firstMatch
    }

    func documentText(equalTo text: String) -> XCUIElement {
        documentsWindow.staticTexts.matching(
            NSPredicate(format: "label == %@ OR value == %@", text, text)
        ).firstMatch
    }

    func documentText(containing fragment: String) -> XCUIElement {
        documentsWindow.staticTexts.matching(
            NSPredicate(format: "label CONTAINS %@ OR value CONTAINS %@", fragment, fragment)
        ).firstMatch
    }

    func documentTextQuery(equalTo text: String) -> XCUIElementQuery {
        documentsWindow.staticTexts.matching(
            NSPredicate(format: "label == %@ OR value == %@", text, text)
        )
    }

    func openDocumentsWindow() {
        if !documentsWindow.exists {
            click(button("Documents"), "Documents toolbar button")
        }
        waitForVisible(documentsWindow, "Documents window")
    }

    func revealInDocuments(_ element: XCUIElement, _ label: String) {
        waitForVisible(element, label)
        let scrollArea = documentsScrollArea
        var scrollTries = 0
        while !element.isHittable && scrollTries < 6, scrollArea.exists {
            scrollArea.swipeUp()
            scrollTries += 1
        }
    }

    func documentsClick(_ element: XCUIElement, _ label: String) {
        revealInDocuments(element, label)
        click(element, label)
    }

    func waitCapability(_ message: String) {
        waitForVisible(documentAnyElement("Document capability"), "Document capability area")
        waitForVisible(documentText(equalTo: message), "capability message \(message)")
    }

    func waitTranslateBlocked(reason: String) {
        waitForEnabled(documentButton("Translate document"), false, "Translate document button")
        waitForVisible(documentAnyElement("Translate blocked reason"), "blocked reason line")
        waitForVisible(documentText(equalTo: reason), "blocked reason \(reason)")
    }

    func stageDocumentFixture(named name: String, contents: String) throws -> URL {
        let fileURL = try testDataDirectory.appendingPathComponent(name)
        try contents.write(to: fileURL, atomically: true, encoding: .utf8)
        return fileURL
    }

    func pickDocumentFixture(
        named name: String,
        contents: String,
        allowAllFilesFilter: Bool = false
    ) throws -> URL {
        let fileURL = try stageDocumentFixture(named: name, contents: contents)
        click(documentButton("Choose file"), "Choose file button")
        let panel = app.dialogs.firstMatch
        waitForVisible(panel, "document open panel")
        if allowAllFilesFilter {
            let filterPopup = panel.descendants(matching: .popUpButton).matching(
                NSPredicate(
                    format: "label == %@ OR value == %@",
                    "Supported documents",
                    "Supported documents"
                )
            ).firstMatch
            waitForVisible(filterPopup, "document type filter popup")
            click(filterPopup, "document type filter popup")
            let allFilesOption = app.menuItems.matching(
                NSPredicate(format: "title == %@ OR label == %@", "All Files", "All Files")
            ).firstMatch
            waitForVisible(allFilesOption, "All Files filter option")
            click(allFilesOption, "All Files filter option")
        }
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
        waitForEnabled(openButton, true, "document open panel Open button")
        click(openButton, "document open panel Open button")
        waitForHidden(panel, "document open panel after Open")
        return fileURL
    }

    func waitForSelectedDocument(_ fileName: String) {
        waitForValue(fileName, on: documentAnyElement("Selected document"), "selected document")
    }

    func waitDocumentsError(_ shortText: String, categoryLabel: String) {
        waitForVisible(documentText(equalTo: shortText), "document error line")
        waitForValue(
            categoryLabel,
            on: documentAnyElement("Error category"),
            "document error category"
        )
    }

    func openDocumentsErrorDetails(assertDetail detail: String) {
        documentsClick(documentAnyElement("Show error details"), "show error details toggle")
        waitForValue(detail, on: documentAnyElement("Full error detail"), "full error detail")
    }

    func translateDocument() {
        documentsClick(documentButton("Translate document"), "Translate document button")
    }

    func waitTranslationSaved() {
        waitForVisible(documentText(equalTo: "Translation saved"), "Translation saved notice")
        waitForVisible(documentAnyElement("Translated document"), "translated document result panel")
    }

    func pickLanguageInDocuments(_ code: String, selectorIdentifier: String) {
        click(documentButton(selectorIdentifier), "documents selector \(selectorIdentifier)")
        let row = app.buttons.matching(identifier: code).firstMatch
        click(row, "language row \(code)")
        waitForHidden(textField("Search languages..."), "language popover after \(code)")
    }

    func requestLogSignatures(_ server: FakeTranslationServer) async throws -> [String] {
        try await server.requestLog().map { entry in "\(entry.method) \(entry.path)" }
    }
}
