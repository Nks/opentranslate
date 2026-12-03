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
    private static let stageSize = CGSize(width: 520, height: 240)

    func testPlainTextContentIsExposedAsValue() async {
        let hosting = AccessibilityHostingProbe.hostStage(
            rootView: Text("Ready").accessibilityIdentifier("Ready"),
            title: "ProbePlain",
            size: Self.stageSize
        )
        defer { AccessibilityHostingProbe.teardownStage(hosting) }
        await AccessibilityHostingProbe.settle(of: hosting, readyIdentifiers: ["Ready"])
        let carriers = AccessibilityHostingProbe.carriers(
            in: AccessibilityHostingProbe.objects(of: hosting),
            identifier: "Ready"
        )
        XCTAssertEqual(carriers.count, 1, "the Ready identifier must stay on one element")
        XCTAssertEqual(
            carriers.first.flatMap { object in
                AccessibilityHostingProbe.value(of: object)
            },
            "Ready",
            "the runner reads status and counter text from the accessibility value"
        )
    }

    func testOverridePlaceholderAndEditorFacts() async {
        let fixture = VStack {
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
        }
        let hosting = AccessibilityHostingProbe.hostStage(
            rootView: fixture,
            title: "ProbeFacts",
            size: Self.stageSize
        )
        defer { AccessibilityHostingProbe.teardownStage(hosting) }
        await AccessibilityHostingProbe.settle(
            of: hosting,
            readyIdentifiers: ["Source text", "Search languages...", "Translated text"]
        )
        let all = AccessibilityHostingProbe.objects(of: hosting)
        let editors = AccessibilityHostingProbe.carriers(in: all, identifier: "Source text")
        XCTAssertTrue(
            editors.contains { object in
                AccessibilityHostingProbe.stringAttribute(of: object, key: "accessibilityRole")
                    == NSAccessibility.Role.textArea.rawValue
            },
            "the runner types into the editor through its accessible text area"
        )
        let searches = AccessibilityHostingProbe.carriers(in: all, identifier: "Search languages...")
        XCTAssertTrue(
            searches.contains { object in
                AccessibilityHostingProbe.placeholderValue(of: object)?
                    .contains("Search languages") ?? false
            },
            "main-13 waits for the search placeholder through placeholderValue"
        )
        let translated = AccessibilityHostingProbe.carriers(in: all, identifier: "Translated text")
        XCTAssertTrue(
            translated.contains { object in
                AccessibilityHostingProbe.channelCounts(of: object) == ["Translated text": 1]
            },
            "a label override hides the translated content, so expect-value on it stays uncovered"
        )
        XCTAssertEqual(
            AccessibilityHostingProbe.carriers(in: all, identifier: "Empty output").count,
            0,
            "an empty overridden text element vanishes, so empty-value checks stay uncovered"
        )
    }
}
