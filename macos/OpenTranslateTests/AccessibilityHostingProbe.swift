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

    private final class OffscreenStageWindow: NSWindow {
        override func constrainFrameRect(_ frameRect: NSRect, to screen: NSScreen?) -> NSRect {
            frameRect
        }
    }

    static func stringAttribute(of object: NSObject, key: String) -> String? {
        guard object.responds(to: Selector((key))) else {
            return nil
        }
        return object.value(forKey: key) as? String
    }

    static func value(of object: NSObject) -> String? {
        stringAttribute(of: object, key: "accessibilityValue")
    }

    static func placeholderValue(of object: NSObject) -> String? {
        stringAttribute(of: object, key: "accessibilityPlaceholderValue")
    }

    static func children(of object: NSObject) -> [Any] {
        guard object.responds(to: Selector(("accessibilityChildren"))) else {
            return []
        }
        return (object.value(forKey: "accessibilityChildren") as? [Any]) ?? []
    }

    static func collectObjects(from element: Any, into all: inout [NSObject]) {
        guard let object = element as? NSObject else {
            return
        }
        all.append(object)
        for child in children(of: object) {
            collectObjects(from: child, into: &all)
        }
    }

    static func objects(of hosting: NSView) -> [NSObject] {
        var all: [NSObject] = []
        collectObjects(from: hosting, into: &all)
        return all
    }

    static func carriers(in all: [NSObject], identifier: String) -> [NSObject] {
        all.filter { object in
            stringAttribute(of: object, key: "accessibilityIdentifier") == identifier
        }
    }

    static func textChannels(of object: NSObject) -> [String] {
        [
            stringAttribute(of: object, key: "accessibilityLabel"),
            stringAttribute(of: object, key: "accessibilityTitle"),
            value(of: object),
            placeholderValue(of: object),
        ].compactMap { text in text }
    }

    static func channelCounts(of object: NSObject) -> [String: Int] {
        var counts: [String: Int] = [:]
        for text in textChannels(of: object) {
            let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
            if trimmed.isEmpty {
                continue
            }
            counts[trimmed, default: 0] += 1
        }
        return counts
    }

    static func subtreeChannelCounts(of carrier: NSObject) -> [String: Int] {
        var members: [NSObject] = []
        collectObjects(from: carrier, into: &members)
        var counts: [String: Int] = [:]
        for object in members {
            for (text, count) in channelCounts(of: object) {
                counts[text, default: 0] += count
            }
        }
        return counts
    }

    static func press(_ object: NSObject) {
        let pressSelector = Selector(("accessibilityPerformPress"))
        if object.responds(to: pressSelector) {
            object.perform(pressSelector)
        }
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
                    value: value(of: object),
                    placeholder: placeholderValue(of: object),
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

    static func hostStage<V: View>(
        rootView: V,
        title: String,
        size: CGSize
    ) -> NSHostingView<V> {
        let hosting = NSHostingView(rootView: rootView)
        hosting.frame = NSRect(origin: .zero, size: size)
        let stage = OffscreenStageWindow(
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
        print("STAGEWINDOW title=\(title) frame=\(stage.frame)")
        hosting.layoutSubtreeIfNeeded()
        NSApp.accessibilitySetValue(true, forAttribute: enhancedUserInterface)
        return hosting
    }

    @discardableResult
    static func settle<V: View>(
        of hosting: NSHostingView<V>,
        readyIdentifiers: [String]
    ) async -> [AccessibilityProbe] {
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
        return probes
    }

    static func teardownStage(_ hosting: NSView) {
        NSApp.accessibilitySetValue(false, forAttribute: enhancedUserInterface)
        hosting.window?.close()
    }

    static func hostedProbes<V: View>(
        rootView: V,
        title: String,
        size: CGSize,
        readyIdentifiers: [String]
    ) async -> [AccessibilityProbe] {
        let hosting = hostStage(rootView: rootView, title: title, size: size)
        let probes = await settle(of: hosting, readyIdentifiers: readyIdentifiers)
        teardownStage(hosting)
        return probes
    }

    static func hostedObjects<V: View>(
        rootView: V,
        title: String,
        size: CGSize,
        readyIdentifiers: [String]
    ) async -> (NSHostingView<V>, [NSObject]) {
        let hosting = hostStage(rootView: rootView, title: title, size: size)
        await settle(of: hosting, readyIdentifiers: readyIdentifiers)
        return (hosting, objects(of: hosting))
    }

    private static func treeSignature(of probes: [AccessibilityProbe]) -> String {
        probes
            .map { probe in
                "\(probe.identifier)|\(probe.role ?? "nil")|\(probe.label ?? "nil")|"
                    + "\(probe.value ?? "nil")|\(probe.placeholder ?? "nil")"
            }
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
