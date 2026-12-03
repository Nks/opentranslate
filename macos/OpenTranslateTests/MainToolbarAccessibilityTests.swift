import AppKit
import SwiftUI
import XCTest

@MainActor
final class MainToolbarAccessibilityTests: XCTestCase {
    private static let toolbarIdentifiers = [
        "Translation provider",
        "Source language",
        "Swap languages",
        "Target language",
        "History",
        "Documents",
        "Settings",
    ]

    private func configuredMainViewModel() async -> MainViewModel {
        let core = FakeCore()
        core.descriptorsValue = [
            makeDescriptor(id: "libretranslate", displayName: "LibreTranslate")
        ]
        core.snapshotValue = makeSnapshot(
            enabled: ["libretranslate": true],
            active: makeSelection(
                providerId: "libretranslate",
                source: .explicit(code: "en"),
                target: "es"
            )
        )
        core.switchResponses = [
            "libretranslate": makeSwitchResponse(
                languages: [
                    makeLanguage(code: "en", name: "English"),
                    makeLanguage(code: "es", name: "Spanish"),
                ]
            )
        ]
        let (main, _) = makeMainFlow(core: core)
        await main.bootstrap()
        return main
    }

    private func hostedMainProbes(width: CGFloat, height: CGFloat) async -> [AccessibilityProbe] {
        let viewModel = await configuredMainViewModel()
        return await AccessibilityHostingProbe.hostedProbes(
            rootView: MainView(viewModel: viewModel),
            title: "OpenTranslate Desktop",
            size: CGSize(width: width, height: height),
            readyIdentifiers: Self.toolbarIdentifiers
        )
    }

    private func printToolbarProbes(_ probes: [AccessibilityProbe]) {
        for probe in probes where Self.toolbarIdentifiers.contains(probe.identifier) {
            let joinedAncestorIdentifiers =
                probe.ancestorIdentifiers.isEmpty
                ? "none"
                : probe.ancestorIdentifiers.joined(separator: ">")
            print(
                "MAINAX identifier=\(probe.identifier) role=\(probe.role ?? "nil") "
                    + "subrole=\(probe.subrole ?? "nil") label=\(probe.label ?? "nil") "
                    + "depth=\(probe.depth) ancestors=\(probe.ancestors) "
                    + "ancestorIdentifiers=\(joinedAncestorIdentifiers)"
            )
        }
    }

    private func carrierIssues(
        probes: [AccessibilityProbe],
        identifier: String,
        expectedLabel: String,
        outerRoles: [String]
    ) -> [String] {
        let inToolbar = probes.filter { probe in
            probe.identifier == identifier && probe.ancestors.contains("AXToolbar")
        }
        guard !inToolbar.isEmpty else {
            return ["\(identifier): no element inside the toolbar carries the identifier"]
        }
        let roots = inToolbar.filter { probe in
            !probe.ancestorIdentifiers.contains(identifier)
        }
        guard roots.count == 1, let outer = roots.first else {
            return [
                "\(identifier): expected one outermost toolbar carrier, found \(roots.count): "
                    + summarizeProbes(inToolbar)
            ]
        }
        var issues: [String] = []
        if outer.label != expectedLabel {
            issues.append(
                "\(identifier): outer label is \(outer.label ?? "nil"), expected \(expectedLabel)"
            )
        }
        if let role = outer.role, !outerRoles.contains(role) {
            issues.append(
                "\(identifier): outer role is \(role), expected one of \(outerRoles)"
            )
        }
        for inner in inToolbar
        where inner.depth > outer.depth && inner.label != expectedLabel {
            issues.append(
                "\(identifier): nested carrier label is \(inner.label ?? "nil"), "
                    + "expected \(expectedLabel)"
            )
        }
        return issues
    }

    private func toolbarCarrierIssues(_ probes: [AccessibilityProbe]) -> [String] {
        var issues: [String] = []
        issues += carrierIssues(
            probes: probes,
            identifier: "Translation provider",
            expectedLabel: "Translation provider",
            outerRoles: ["AXButton", "AXPopUpButton", "AXMenuButton"]
        )
        for identifier in ["Source language", "Swap languages", "Target language"] {
            issues += carrierIssues(
                probes: probes,
                identifier: identifier,
                expectedLabel: identifier,
                outerRoles: ["AXButton"]
            )
        }
        for identifier in ["History", "Documents", "Settings"] {
            issues += carrierIssues(
                probes: probes,
                identifier: identifier,
                expectedLabel: identifier,
                outerRoles: ["AXButton"]
            )
        }
        return issues
    }

    func testEachMainToolbarControlCarriesItsOwnAccessibilityLabel() async {
        let probes = await hostedMainProbes(width: 1000, height: 680)
        printToolbarProbes(probes)
        let issues = toolbarCarrierIssues(probes)
        XCTAssertTrue(
            issues.isEmpty,
            "main toolbar accessibility label issues: \(issues)"
        )
    }

    func testMainToolbarKeepsAllControlsAtMinimumWindowWidth() async {
        let probes = await hostedMainProbes(width: 800, height: 560)
        printToolbarProbes(probes)
        let missing = Self.toolbarIdentifiers.filter { identifier in
            !probes.contains { probe in
                probe.identifier == identifier && probe.ancestors.contains("AXToolbar")
            }
        }
        XCTAssertTrue(
            missing.isEmpty,
            "toolbar controls overflowed or vanished at 800 pt width: \(missing)"
        )
    }
}
