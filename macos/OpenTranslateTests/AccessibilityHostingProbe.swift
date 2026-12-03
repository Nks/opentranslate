import AppKit
import SwiftUI

@MainActor
enum AccessibilityHostingProbe {
    private static let enhancedUserInterface = NSAccessibility.Attribute(
        rawValue: "AXEnhancedUserInterface"
    )
    private static let pollAttempts = 60
    private static let pollIntervalNanoseconds: UInt64 = 50_000_000
    private static let settleNanoseconds: UInt64 = 300_000_000

    static func stringAttribute(of object: NSObject, key: String) -> String? {
        guard object.responds(to: Selector((key))) else {
            return nil
        }
        return object.value(forKey: key) as? String
    }

    static func children(of object: NSObject) -> [Any] {
        guard object.responds(to: Selector(("accessibilityChildren"))) else {
            return []
        }
        return (object.value(forKey: "accessibilityChildren") as? [Any]) ?? []
    }

    static func collectProbes(
        from element: Any,
        depth: Int,
        ancestors: String,
        ancestorIdentifiers: [String],
        into probes: inout [AccessibilityProbe]
    ) {
        guard depth < 40, let object = element as? NSObject else {
            return
        }
        let role = stringAttribute(of: object, key: "accessibilityRole")
        let identifier = stringAttribute(of: object, key: "accessibilityIdentifier")
        if let identifier, !identifier.isEmpty {
            probes.append(
                AccessibilityProbe(
                    identifier: identifier,
                    role: role,
                    subrole: stringAttribute(of: object, key: "accessibilitySubrole"),
                    label: stringAttribute(of: object, key: "accessibilityLabel"),
                    depth: depth,
                    ancestors: ancestors,
                    ancestorIdentifiers: ancestorIdentifiers
                )
            )
        }
        let childAncestors = ancestors.isEmpty ? (role ?? "none") : "\(ancestors)>\(role ?? "none")"
        var childAncestorIdentifiers = ancestorIdentifiers
        if let identifier, !identifier.isEmpty {
            childAncestorIdentifiers = [identifier] + childAncestorIdentifiers
        }
        for child in children(of: object) {
            collectProbes(
                from: child,
                depth: depth + 1,
                ancestors: childAncestors,
                ancestorIdentifiers: childAncestorIdentifiers,
                into: &probes
            )
        }
    }

    static func collectProbes(fromView view: NSView) -> [AccessibilityProbe] {
        guard let frameView = view.superview else {
            return []
        }
        var probes: [AccessibilityProbe] = []
        collectProbes(
            from: frameView,
            depth: 0,
            ancestors: "",
            ancestorIdentifiers: [],
            into: &probes
        )
        return probes
    }

    static func hostedProbes<V: View>(
        rootView: V,
        title: String,
        size: CGSize,
        readyIdentifiers: [String]
    ) async -> [AccessibilityProbe] {
        let hosting = NSHostingView(rootView: rootView)
        hosting.frame = NSRect(origin: .zero, size: size)
        let stage = NSWindow(
            contentRect: NSRect(origin: .zero, size: size),
            styleMask: [.titled, .closable, .miniaturizable],
            backing: .buffered,
            defer: true
        )
        stage.isReleasedWhenClosed = false
        stage.title = title
        stage.contentView = hosting
        stage.setFrameTopLeftPoint(NSPoint(x: -30_000, y: 0))
        stage.makeKeyAndOrderFront(nil)
        hosting.layoutSubtreeIfNeeded()
        NSApp.accessibilitySetValue(true, forAttribute: enhancedUserInterface)
        var probes: [AccessibilityProbe] = []
        var previousSignature = ""
        var firstReadyAttempt = -1
        for attempt in 0..<pollAttempts {
            hosting.layoutSubtreeIfNeeded()
            renderFrameView(of: hosting)
            probes = collectProbes(fromView: hosting)
            let signature = treeSignature(of: probes)
            let identifiers = Set(probes.map { probe in probe.identifier })
            let ready = readyIdentifiers.allSatisfy { identifier in
                identifiers.contains(identifier)
            }
            if ready {
                if firstReadyAttempt < 0 {
                    firstReadyAttempt = attempt
                } else if signature == previousSignature {
                    let settledNanoseconds = UInt64(attempt - firstReadyAttempt)
                        * pollIntervalNanoseconds
                    if settledNanoseconds >= settleNanoseconds {
                        break
                    }
                }
            }
            previousSignature = signature
            try? await Task.sleep(nanoseconds: pollIntervalNanoseconds)
        }
        NSApp.accessibilitySetValue(false, forAttribute: enhancedUserInterface)
        stage.close()
        return probes
    }

    private static func treeSignature(of probes: [AccessibilityProbe]) -> String {
        probes
            .map { probe in "\(probe.identifier)|\(probe.role ?? "nil")|\(probe.label ?? "nil")" }
            .joined(separator: ";")
    }

    private static func renderFrameView(of view: NSView) {
        guard let frameView = view.superview else {
            return
        }
        if let rep = frameView.bitmapImageRepForCachingDisplay(in: frameView.bounds) {
            frameView.cacheDisplay(in: frameView.bounds, to: rep)
        }
    }
}
