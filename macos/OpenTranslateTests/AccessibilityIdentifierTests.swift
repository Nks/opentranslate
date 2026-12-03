import AppKit
import SwiftUI
import XCTest

@MainActor
final class AccessibilityIdentifierTests: XCTestCase {
    private func hostedProbes(
        core: FakeCore,
        readyIdentifiers: [String]
    ) async -> [AccessibilityProbe] {
        let viewModel = HistoryViewModel(core: core) { _ in }
        await viewModel.loadEntries()
        return await AccessibilityHostingProbe.hostedProbes(
            rootView: HistoryView(viewModel: viewModel),
            title: "History",
            size: CGSize(width: 640, height: 480),
            readyIdentifiers: readyIdentifiers
        )
    }

    private func printProbes(_ probes: [AccessibilityProbe], identifier: String) {
        for probe in probes where probe.identifier == identifier {
            let joinedAncestorIdentifiers =
                probe.ancestorIdentifiers.isEmpty
                ? "none"
                : probe.ancestorIdentifiers.joined(separator: ">")
            print(
                "AXPROBE identifier=\(probe.identifier) role=\(probe.role ?? "nil") "
                    + "subrole=\(probe.subrole ?? "nil") label=\(probe.label ?? "nil") "
                    + "depth=\(probe.depth) ancestors=\(probe.ancestors) "
                    + "ancestorIdentifiers=\(joinedAncestorIdentifiers)"
            )
        }
    }

    func testSearchFieldCarriesIdentifierLabelAndTextRole() async {
        let probes = await hostedProbes(core: FakeCore(), readyIdentifiers: ["Search history"])
        printProbes(probes, identifier: "Search history")
        let searchProbes = probes.filter { probe in probe.identifier == "Search history" }
        let diagnosis = searchProbes.map { probe in
            "\(probe.role ?? "nil")|\(probe.label ?? "nil")|\(probe.ancestors)"
        }
        XCTAssertEqual(
            searchProbes.count,
            1,
            "expected exactly one Search history element, got \(diagnosis)"
        )
        XCTAssertEqual(
            searchProbes.first?.role,
            NSAccessibility.Role.textField.rawValue,
            "Search history identifier is not on a text field: \(diagnosis)"
        )
        XCTAssertEqual(
            searchProbes.first?.label,
            "Search history",
            "Search history text field lacks its accessible name: \(diagnosis)"
        )
    }

    func testEmptyStateIdentifierStaysOnItsOwnElement() async {
        let probes = await hostedProbes(core: FakeCore(), readyIdentifiers: ["History empty"])
        printProbes(probes, identifier: "History empty")
        XCTAssertTrue(
            probes.contains { probe in probe.identifier == "History empty" },
            "History empty identifier not found in the tree"
        )
    }

    func testErrorStateIdentifierStaysOnItsOwnElement() async {
        let core = FakeCore()
        core.historyOps.listError = makeCoreError(message: "History store is unavailable.")
        let probes = await hostedProbes(
            core: core,
            readyIdentifiers: ["History error"]
        )
        printProbes(probes, identifier: "History error")
        XCTAssertTrue(
            probes.contains { probe in probe.identifier == "History error" },
            "History error identifier not found in the tree"
        )
    }

    func testToolbarClearAllIdentifierStaysOnItsOwnElement() async {
        let core = FakeCore()
        core.historyOps.entries = [makeHistoryEntry()]
        let probes = await hostedProbes(
            core: core,
            readyIdentifiers: ["Clear all history", "Search history"]
        )
        printProbes(probes, identifier: "Clear all history")
        printProbes(probes, identifier: "Search history")
        let clearIssues = toolbarControlIssues(
            probes: probes,
            identifier: "Clear all history",
            expectedLabel: "Clear all history"
        )
        XCTAssertTrue(
            clearIssues.isEmpty,
            "Clear all history is not one toolbar control: \(clearIssues)"
        )
        XCTAssertFalse(
            probes.contains { probe in
                probe.identifier == "Search history"
                    && probe.role != NSAccessibility.Role.textField.rawValue
            },
            "Search history identifier leaked onto a non-text-field element"
        )
    }
}
