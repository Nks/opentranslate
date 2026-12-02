import AppKit
import SwiftUI
import XCTest

struct SearchProbeField: View {
    @State private var query = ""

    var body: some View {
        TextField("Search languages...", text: $query)
            .textFieldStyle(.plain)
            .accessibilityIdentifier("Search languages...")
    }
}

@MainActor
final class MainScreenAccessibilityProbeTests: XCTestCase {
    private nonisolated static func attribute(of object: NSObject, key: String) -> Any? {
        guard object.responds(to: Selector((key))) else {
            return nil
        }
        return object.value(forKey: key)
    }

    private nonisolated static func stringAttribute(of object: NSObject, key: String) -> String? {
        attribute(of: object, key: key) as? String
    }

    private nonisolated static func childObjects(of object: NSObject) -> [NSObject] {
        guard let children = attribute(of: object, key: "accessibilityChildren") as? [Any] else {
            return []
        }
        return children.compactMap { child in child as? NSObject }
    }

    private nonisolated static func texts(of object: NSObject) -> [String] {
        [
            stringAttribute(of: object, key: "accessibilityLabel"),
            stringAttribute(of: object, key: "accessibilityValue"),
            stringAttribute(of: object, key: "accessibilityTitle"),
        ].compactMap { text in text }
    }

    private nonisolated static func carriers(
        in all: [NSObject],
        identifier: String
    ) -> [NSObject] {
        all.filter { object in
            stringAttribute(of: object, key: "accessibilityIdentifier") == identifier
        }
    }

    private nonisolated static func collect(_ object: NSObject, into all: inout [NSObject]) {
        all.append(object)
        for child in childObjects(of: object) {
            collect(child, into: &all)
        }
    }

    private func host(_ view: some View, title: String) -> (NSHostingView<some View>, [NSObject]) {
        let hosting = NSHostingView(rootView: view)
        hosting.frame = NSRect(x: 0, y: 0, width: 520, height: 240)
        let stage = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 520, height: 240),
            styleMask: [.titled, .closable],
            backing: .buffered,
            defer: true
        )
        stage.isReleasedWhenClosed = false
        stage.title = title
        stage.contentView = hosting
        stage.setFrameTopLeftPoint(NSPoint(x: -30_000, y: 0))
        stage.orderFrontRegardless()
        hosting.layoutSubtreeIfNeeded()
        NSApp.accessibilitySetValue(
            true,
            forAttribute: NSAccessibility.Attribute(rawValue: "AXEnhancedUserInterface")
        )
        var all: [NSObject] = []
        Self.collect(hosting, into: &all)
        return (hosting, all)
    }

    private func teardownStage(_ hosting: NSView) {
        NSApp.accessibilitySetValue(
            false,
            forAttribute: NSAccessibility.Attribute(rawValue: "AXEnhancedUserInterface")
        )
        hosting.window?.close()
    }

    func testPlainTextContentIsExposedAsValue() {
        let (hosting, all) = host(
            Text("Ready").accessibilityIdentifier("Ready"),
            title: "ProbePlain"
        )
        defer { teardownStage(hosting) }

        let carriers = Self.carriers(in: all, identifier: "Ready")
        XCTAssertEqual(carriers.count, 1, "the Ready identifier must stay on one element")
        XCTAssertEqual(
            carriers.first.flatMap { object in
                Self.stringAttribute(of: object, key: "accessibilityValue")
            },
            "Ready",
            "the runner reads status and counter text from the accessibility value"
        )
    }

    func testOverridePlaceholderAndEditorFacts() {
        let (hosting, all) = host(
            VStack {
                TextEditor(text: .constant(""))
                    .frame(width: 300, height: 100)
                    .accessibilityLabel("Source text")
                    .accessibilityIdentifier("Source text")
                SearchProbeField()
                Text("Hola mundo")
                    .accessibilityLabel("Translated text")
                    .accessibilityIdentifier("Translated text")
                Text("")
                    .accessibilityLabel("Empty output")
                    .accessibilityIdentifier("Empty output")
            },
            title: "ProbeFacts"
        )
        defer { teardownStage(hosting) }

        let editors = Self.carriers(in: all, identifier: "Source text")
        XCTAssertTrue(
            editors.contains { object in
                Self.stringAttribute(of: object, key: "accessibilityRole")
                    == NSAccessibility.Role.textArea.rawValue
            },
            "the runner types into the editor through its accessible text area"
        )
        let searches = Self.carriers(in: all, identifier: "Search languages...")
        XCTAssertTrue(
            searches.contains { object in
                Self.stringAttribute(of: object, key: "accessibilityPlaceholderValue")?
                    .contains("Search languages") ?? false
            },
            "main-13 waits for the search placeholder through placeholderValue"
        )
        let translated = Self.carriers(in: all, identifier: "Translated text")
        XCTAssertTrue(
            translated.contains { object in Self.texts(of: object) == ["Translated text"] },
            "a label override hides the translated content, so expect-value on it stays uncovered"
        )
        XCTAssertEqual(
            Self.carriers(in: all, identifier: "Empty output").count,
            0,
            "an empty overridden text element vanishes, so empty-value checks stay uncovered"
        )
    }
}
