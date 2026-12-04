import Foundation
import XCTest

@MainActor
extension OpenTranslateUITestCase {
    var optionsDisclosureProbeBound: TimeInterval {
        stepTimeout / 6
    }

    private var goToCommitTries: Int {
        3
    }

    func stageFixtureFile(named name: String, contents: String) throws -> URL {
        let fileURL = try testDataDirectory.appendingPathComponent(name)
        try contents.write(to: fileURL, atomically: true, encoding: .utf8)
        return fileURL
    }

    func selectStagedFileThroughOpenPanel(
        browseButton: XCUIElement,
        browseLabel: String,
        fileURL: URL,
        revealTypeFilter: Bool
    ) throws {
        try click(browseButton, browseLabel)
        let panel = app.dialogs.firstMatch
        try waitForVisible(panel, "file open panel")
        if revealTypeFilter {
            try pickAllFilesInPanelFilter(panel)
        }
        try commitGoToFolderPath(fileURL.path, in: panel)
        try confirmPanelOpenButton(panel)
        app.activate()
    }

    private func pickAllFilesInPanelFilter(_ panel: XCUIElement) throws {
        let filterPopup = panel.popUpButtons.matching(
            NSPredicate(
                format: "label == %@ OR value == %@",
                "Supported documents",
                "Supported documents"
            )
        ).firstMatch
        let optionsButton = panel.buttons.matching(identifier: "OptionsButton").firstMatch
        if !filterPopup.waitForExistence(timeout: optionsDisclosureProbeBound), optionsButton.exists {
            try click(optionsButton, "open panel options disclosure")
        }
        try waitForVisible(filterPopup, "document type filter popup")
        try click(filterPopup, "document type filter popup")
        let allFilesOption = menuOption("All Files", in: filterPopup)
        try waitForVisible(allFilesOption, "All Files filter option")
        try click(allFilesOption, "All Files filter option")
    }

    private var completionRowProbeBound: TimeInterval {
        stepTimeout / 6
    }

    private var goToCommitBound: TimeInterval {
        stepTimeout / 2
    }

    private func goToSheet(in panel: XCUIElement) -> XCUIElement {
        panel.sheets.firstMatch
    }

    private func goToCompletionRows(in sheet: XCUIElement) -> XCUIElement {
        sheet.descendants(matching: .cell).firstMatch
    }

    private func goToFieldHolding(_ path: String, in sheet: XCUIElement) -> XCUIElement {
        sheet.textFields.matching(
            NSPredicate(
                format: "value BEGINSWITH %@ AND value ENDSWITH %@",
                String(path.prefix(16)),
                (path as NSString).lastPathComponent
            )
        ).firstMatch
    }

    private func showGoToSheet(in panel: XCUIElement) throws {
        app.typeKey(XCUIKeyboardKey(rawValue: "g"), modifierFlags: [.command, .shift])
        try waitForVisible(goToSheet(in: panel), "go to folder sheet")
    }

    private func enterGoToPath(_ path: String, in panel: XCUIElement) throws {
        let sheet = goToSheet(in: panel)
        let gotoField = sheet.textFields.firstMatch
        try waitForVisible(gotoField, "go to folder field")
        guard !goToFieldHolding(path, in: sheet).exists else {
            return
        }
        try click(gotoField, "go to folder field")
        gotoField.typeText(path)
        try waitForVisible(
            goToFieldHolding(path, in: sheet),
            "go to folder field holding the staged path"
        )
    }

    private func commitGoToFolderPath(_ path: String, in panel: XCUIElement) throws {
        try showGoToSheet(in: panel)
        try enterGoToPath(path, in: panel)
        var commitTries = 0
        while commitTries < goToCommitTries {
            commitTries += 1
            let sheet = goToSheet(in: panel)
            if !sheet.exists {
                try showGoToSheet(in: panel)
                try enterGoToPath(path, in: panel)
            }
            if goToCompletionRows(in: sheet).waitForExistence(timeout: completionRowProbeBound) {
                app.typeKey(.escape, modifierFlags: [])
                guard sheet.exists, goToFieldHolding(path, in: sheet).exists else {
                    continue
                }
            }
            app.typeKey(.return, modifierFlags: [])
            if sheet.waitForNonExistence(timeout: goToCommitBound) {
                return
            }
        }
        let stalledSheet = goToSheet(in: panel)
        throw UIStepFailure(
            message: "expected the go to folder sheet closed after \(goToCommitTries) "
                + "completion-dismissed Returns; sheet state: \(elementState(stalledSheet)); "
                + "completion state: \(elementState(goToCompletionRows(in: stalledSheet)))"
        )
    }

    private func confirmPanelOpenButton(_ panel: XCUIElement) throws {
        guard panel.exists else {
            throw UIStepFailure(
                message: "expected the file open panel still open here so its Open button confirms "
                    + "the staged file; a closed panel means the go to folder path never reached it"
            )
        }
        let openButton = panel.buttons.matching(
            NSPredicate(format: "label == %@ OR title == %@", "Open", "Open")
        ).firstMatch
        try waitForEnabled(openButton, true, "file open panel Open button")
        try click(openButton, "file open panel Open button")
        try waitForHidden(panel, "file open panel after Open")
    }
}
