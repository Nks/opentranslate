import Foundation
import XCTest

@MainActor
extension OpenTranslateUITestCase {
    static let lastPickedFolderArgument = "-OpenTranslateLastPickedFileFolder"

    var optionsDisclosureProbeBound: TimeInterval {
        stepTimeout / 6
    }

    var stagedItemProbeBound: TimeInterval {
        stepTimeout / 2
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
        try selectStagedFileNamed(fileURL.lastPathComponent, in: panel)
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

    private func stagedFileItem(
        named name: String,
        matching kind: XCUIElement.ElementType,
        in panel: XCUIElement
    ) -> XCUIElement {
        let displayName = (name as NSString).deletingPathExtension
        return panel.descendants(matching: kind).matching(
            NSPredicate(
                format: "label == %@ OR label == %@ OR value == %@ OR value == %@",
                name,
                displayName,
                name,
                displayName
            )
        ).firstMatch
    }

    private func selectStagedFileNamed(_ name: String, in panel: XCUIElement) throws {
        for kind in [XCUIElement.ElementType.cell, XCUIElement.ElementType.tableRow] {
            let probedItem = stagedFileItem(named: name, matching: kind, in: panel)
            if probedItem.waitForExistence(timeout: stagedItemProbeBound) {
                try click(probedItem, "staged file \(name) in the open panel")
                return
            }
        }
        let panelItem = stagedFileItem(named: name, matching: .button, in: panel)
        try waitForVisible(panelItem, "staged file \(name) in the open panel")
        try click(panelItem, "staged file \(name) in the open panel")
    }

    private func confirmPanelOpenButton(_ panel: XCUIElement) throws {
        guard panel.exists else {
            throw UIStepFailure(
                message: "expected the file open panel still open here so its Open button "
                    + "confirms the staged file; a closed panel means the staged file "
                    + "was never picked"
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
