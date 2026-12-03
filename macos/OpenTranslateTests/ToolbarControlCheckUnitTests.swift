import XCTest

final class ToolbarControlCheckUnitTests: XCTestCase {
    private func probe(
        identifier: String,
        role: String,
        label: String?,
        depth: Int,
        ancestors: String,
        ancestorIdentifiers: [String]
    ) -> AccessibilityProbe {
        AccessibilityProbe(
            identifier: identifier,
            role: role,
            subrole: nil,
            label: label,
            value: nil,
            placeholder: nil,
            depth: depth,
            ancestors: ancestors,
            ancestorIdentifiers: ancestorIdentifiers
        )
    }

    private func issues(_ probes: [AccessibilityProbe]) -> [String] {
        toolbarControlIssues(
            probes: probes,
            identifier: "Clear all history",
            expectedLabel: "Clear all history"
        )
    }

    func testCheckPassesForMacOSFifteenNestedToolbarButtonTree() {
        let probes = [
            probe(
                identifier: "Clear all history",
                role: "AXButton",
                label: "Clear all history",
                depth: 2,
                ancestors: "AXUnknown>AXToolbar",
                ancestorIdentifiers: []
            ),
            probe(
                identifier: "Clear all history",
                role: "AXButton",
                label: "Clear all history",
                depth: 3,
                ancestors: "AXUnknown>AXToolbar>AXButton",
                ancestorIdentifiers: ["Clear all history"]
            ),
            probe(
                identifier: "Search history",
                role: "AXTextField",
                label: "Search history",
                depth: 3,
                ancestors: "AXUnknown>AXToolbar>AXGroup",
                ancestorIdentifiers: []
            ),
        ]
        XCTAssertEqual(issues(probes), [])
    }

    func testCheckPassesForSingleToolbarButtonTree() {
        let probes = [
            probe(
                identifier: "Clear all history",
                role: "AXButton",
                label: "Clear all history",
                depth: 2,
                ancestors: "AXUnknown>AXToolbar",
                ancestorIdentifiers: []
            ),
        ]
        XCTAssertEqual(issues(probes), [])
    }

    func testCheckFailsWhenIdentifierIsMissing() {
        let probes = [
            probe(
                identifier: "Search history",
                role: "AXTextField",
                label: "Search history",
                depth: 3,
                ancestors: "AXUnknown>AXToolbar>AXGroup",
                ancestorIdentifiers: []
            ),
        ]
        XCTAssertFalse(issues(probes).isEmpty)
    }

    func testCheckFailsWhenIdentifierSitsOnContentElement() {
        let probes = [
            probe(
                identifier: "Clear all history",
                role: "AXStaticText",
                label: "Clear all history",
                depth: 4,
                ancestors: "AXUnknown>AXSplitGroup>AXScrollArea>AXGroup",
                ancestorIdentifiers: []
            ),
        ]
        XCTAssertFalse(issues(probes).isEmpty)
    }

    func testCheckFailsWhenTwoSeparateButtonsCarryIdentifier() {
        let probes = [
            probe(
                identifier: "Clear all history",
                role: "AXButton",
                label: "Clear all history",
                depth: 2,
                ancestors: "AXUnknown>AXToolbar",
                ancestorIdentifiers: []
            ),
            probe(
                identifier: "Clear all history",
                role: "AXButton",
                label: "Clear all history",
                depth: 3,
                ancestors: "AXUnknown>AXToolbar>AXGroup",
                ancestorIdentifiers: []
            ),
        ]
        XCTAssertFalse(issues(probes).isEmpty)
    }

    func testCheckFailsWhenOutermostButtonHasWrongName() {
        let probes = [
            probe(
                identifier: "Clear all history",
                role: "AXButton",
                label: "Clear everything",
                depth: 2,
                ancestors: "AXUnknown>AXToolbar",
                ancestorIdentifiers: []
            ),
            probe(
                identifier: "Clear all history",
                role: "AXButton",
                label: "Clear all history",
                depth: 3,
                ancestors: "AXUnknown>AXToolbar>AXButton",
                ancestorIdentifiers: ["Clear all history"]
            ),
        ]
        XCTAssertFalse(issues(probes).isEmpty)
    }
}
