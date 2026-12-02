import AppKit
import SwiftUI
import XCTest

@MainActor
final class AccessibilityIdentifierTests: XCTestCase {
    private struct ElementProbe {
        let identifier: String
        let role: String?
        let label: String?
    }

    private func hostedProbes(core: FakeCore) async -> [ElementProbe] {
        let viewModel = HistoryViewModel(core: core) { _ in }
        await viewModel.loadEntries()
        let hosting = NSHostingView(rootView: HistoryView(viewModel: viewModel))
        hosting.frame = NSRect(x: 0, y: 0, width: 640, height: 480)
        let stage = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 640, height: 480),
            styleMask: [.titled, .closable, .miniaturizable],
            backing: .buffered,
            defer: true
        )
        stage.isReleasedWhenClosed = false
        stage.title = "History"
        stage.contentView = hosting
        stage.setFrameTopLeftPoint(NSPoint(x: -30_000, y: 0))
        stage.makeKeyAndOrderFront(nil)
        hosting.layoutSubtreeIfNeeded()
        try? await Task.sleep(nanoseconds: 300_000_000)
        hosting.layoutSubtreeIfNeeded()
        NSApp.accessibilitySetValue(
            true,
            forAttribute: NSAccessibility.Attribute(rawValue: "AXEnhancedUserInterface")
        )
        if let frameView = hosting.superview {
            if let rep = frameView.bitmapImageRepForCachingDisplay(in: frameView.bounds) {
                frameView.cacheDisplay(in: frameView.bounds, to: rep)
            }
        }
        try? await Task.sleep(nanoseconds: 200_000_000)
        var probes: [ElementProbe] = []
        if let frameView = hosting.superview {
            collectProbes(from: frameView, depth: 0, into: &probes)
        }
        NSApp.accessibilitySetValue(
            false,
            forAttribute: NSAccessibility.Attribute(rawValue: "AXEnhancedUserInterface")
        )
        stage.close()
        return probes
    }

    private func stringAttribute(of object: NSObject, key: String) -> String? {
        guard object.responds(to: Selector((key))) else {
            return nil
        }
        return object.value(forKey: key) as? String
    }

    private func children(of object: NSObject) -> [Any] {
        guard object.responds(to: Selector(("accessibilityChildren"))) else {
            return []
        }
        return (object.value(forKey: "accessibilityChildren") as? [Any]) ?? []
    }

    private func collectProbes(
        from element: Any,
        depth: Int,
        into probes: inout [ElementProbe]
    ) {
        guard depth < 40, let object = element as? NSObject else {
            return
        }
        if let identifier = stringAttribute(of: object, key: "accessibilityIdentifier"),
           !identifier.isEmpty {
            probes.append(
                ElementProbe(
                    identifier: identifier,
                    role: stringAttribute(of: object, key: "accessibilityRole"),
                    label: stringAttribute(of: object, key: "accessibilityLabel")
                )
            )
        }
        for child in children(of: object) {
            collectProbes(from: child, depth: depth + 1, into: &probes)
        }
    }

    func testSearchFieldCarriesIdentifierLabelAndTextRole() async {
        let probes = await hostedProbes(core: FakeCore())
        let searchProbes = probes.filter { probe in probe.identifier == "Search history" }
        let diagnosis = searchProbes.map { probe in
            "\(probe.role ?? "nil")|\(probe.label ?? "nil")"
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
        let probes = await hostedProbes(core: FakeCore())
        XCTAssertTrue(
            probes.contains { probe in probe.identifier == "History empty" },
            "History empty identifier not found in the tree"
        )
    }

    func testErrorStateIdentifierStaysOnItsOwnElement() async {
        let core = FakeCore()
        core.historyOps.listError = makeCoreError(message: "History store is unavailable.")
        let probes = await hostedProbes(core: core)
        XCTAssertTrue(
            probes.contains { probe in probe.identifier == "History error" },
            "History error identifier not found in the tree"
        )
    }

    func testToolbarClearAllIdentifierStaysOnItsOwnElement() async {
        let core = FakeCore()
        core.historyOps.entries = [makeHistoryEntry()]
        let probes = await hostedProbes(core: core)
        let clearProbes = probes.filter { probe in probe.identifier == "Clear all history" }
        XCTAssertEqual(
            clearProbes.count,
            1,
            "expected exactly one Clear all history element"
        )
        XCTAssertEqual(
            clearProbes.first?.role,
            NSAccessibility.Role.button.rawValue,
            "Clear all history identifier is not on a button"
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
