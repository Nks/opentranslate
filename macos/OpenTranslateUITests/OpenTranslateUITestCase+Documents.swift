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

    func openDocumentsWindow() throws {
        if !documentsWindow.exists {
            try click(button("Documents"), "Documents toolbar button")
        }
        try waitForVisible(documentsWindow, "Documents window")
    }

    func revealInDocuments(_ element: XCUIElement, _ label: String) throws {
        try waitForVisible(element, label)
        let scrollArea = documentsScrollArea
        var scrollTries = 0
        while !element.isHittable && scrollTries < 6, scrollArea.exists {
            scrollArea.swipeUp()
            scrollTries += 1
        }
    }

    func documentsClick(_ element: XCUIElement, _ label: String) throws {
        try revealInDocuments(element, label)
        try click(element, label)
    }

    func waitCapability(_ message: String) throws {
        try waitForVisible(documentAnyElement("Document capability"), "Document capability area")
        try waitForVisible(documentText(equalTo: message), "capability message \(message)")
    }

    func waitTranslateBlocked(reason: String) throws {
        try waitForEnabled(documentButton("Translate document"), false, "Translate document button")
        try waitForVisible(documentAnyElement("Translate blocked reason"), "blocked reason line")
        try waitForVisible(documentText(equalTo: reason), "blocked reason \(reason)")
    }

    func pickDocumentFixture(
        named name: String,
        contents: String,
        allowAllFilesFilter: Bool = false
    ) throws -> URL {
        let fileURL = try stageFixtureFile(named: name, contents: contents)
        try selectStagedFileThroughOpenPanel(
            browseButton: documentButton("Choose file"),
            browseLabel: "Choose file button",
            fileURL: fileURL,
            revealTypeFilter: allowAllFilesFilter
        )
        return fileURL
    }

    func waitForSelectedDocument(_ fileName: String) throws {
        try waitForValue(fileName, on: documentAnyElement("Selected document"), "selected document")
    }

    func waitDocumentsError(_ shortText: String, categoryLabel: String) throws {
        try waitForVisible(documentText(equalTo: shortText), "document error line")
        try waitForValue(
            categoryLabel,
            on: documentAnyElement("Error category"),
            "document error category"
        )
    }

    func openDocumentsErrorDetails(assertDetail detail: String) throws {
        try documentsClick(documentAnyElement("Show error details"), "show error details toggle")
        try waitForValue(detail, on: documentAnyElement("Full error detail"), "full error detail")
    }

    func translateDocument() throws {
        try documentsClick(documentButton("Translate document"), "Translate document button")
    }

    func waitTranslationSaved() throws {
        try waitForVisible(documentText(equalTo: "Translation saved"), "Translation saved notice")
        try waitForVisible(
            documentAnyElement("Translated document"),
            "translated document result panel"
        )
    }

    func pickLanguageInDocuments(_ code: String, selectorIdentifier: String) throws {
        try click(documentButton(selectorIdentifier), "documents selector \(selectorIdentifier)")
        let row = app.buttons.matching(identifier: code).firstMatch
        try click(row, "language row \(code)")
        try waitForHidden(textField("Search languages..."), "language popover after \(code)")
    }

    func requestLogSignatures(_ server: FakeTranslationServer) async throws -> [String] {
        try await server.requestLog().map { entry in "\(entry.method) \(entry.path)" }
    }
}
