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
    ) {
        click(browseButton, browseLabel)
        let panel = app.dialogs.firstMatch
        waitForVisible(panel, "file open panel")
        if revealTypeFilter {
            pickAllFilesInPanelFilter(panel)
        }
        commitGoToFolderPath(fileURL.path, in: panel)
        confirmPanelOpenButton(panel)
        app.activate()
    }

    private func pickAllFilesInPanelFilter(_ panel: XCUIElement) {
        let filterPopup = panel.popUpButtons.matching(
            NSPredicate(
                format: "label == %@ OR value == %@",
                "Supported documents",
                "Supported documents"
            )
        ).firstMatch
        let optionsButton = panel.buttons.matching(identifier: "OptionsButton").firstMatch
        if !filterPopup.waitForExistence(timeout: optionsDisclosureProbeBound), optionsButton.exists {
            click(optionsButton, "open panel options disclosure")
        }
        waitForVisible(filterPopup, "document type filter popup")
        click(filterPopup, "document type filter popup")
        let allFilesOption = menuOption("All Files", in: filterPopup)
        waitForVisible(allFilesOption, "All Files filter option")
        click(allFilesOption, "All Files filter option")
    }

    private func commitGoToFolderPath(_ path: String, in panel: XCUIElement) {
        app.typeKey(XCUIKeyboardKey(rawValue: "g"), modifierFlags: [.command, .shift])
        let gotoSheet = panel.sheets.firstMatch
        waitForVisible(gotoSheet, "go to folder sheet")
        let gotoField = gotoSheet.textFields.firstMatch
        waitForVisible(gotoField, "go to folder field")
        click(gotoField, "go to folder field")
        gotoField.typeText(path)
        var commitTries = 0
        while gotoSheet.exists, commitTries < goToCommitTries {
            commitTries += 1
            app.typeKey(.return, modifierFlags: [])
            if gotoSheet.waitForNonExistence(timeout: stepTimeout) {
                return
            }
        }
        if gotoSheet.exists {
            XCTFail(
                "expected the go to folder sheet closed after \(goToCommitTries) Returns "
                    + "so no later Return can reach the panel's default button; "
                    + "state after waiting: \(elementState(gotoSheet))"
            )
        }
    }

    private func confirmPanelOpenButton(_ panel: XCUIElement) {
        guard panel.exists else {
            XCTFail(
                "expected the file open panel still open here so its Open button confirms "
                    + "the staged file; a closed panel means the go to folder path never reached it"
            )
            return
        }
        let openButton = panel.buttons.matching(
            NSPredicate(format: "label == %@ OR title == %@", "Open", "Open")
        ).firstMatch
        waitForEnabled(openButton, true, "file open panel Open button")
        click(openButton, "file open panel Open button")
        waitForHidden(panel, "file open panel after Open")
    }
}
