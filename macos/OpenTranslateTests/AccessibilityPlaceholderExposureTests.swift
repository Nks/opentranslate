import AppKit
import SwiftUI
import XCTest

@MainActor
final class AccessibilityPlaceholderExposureTests: XCTestCase {
    private static let panelSize = CGSize(width: 640, height: 360)

    private func configuredMainViewModel() async -> MainViewModel {
        let core = FakeCore()
        core.descriptorsValue = [
            makeDescriptor(id: "libretranslate", displayName: "LibreTranslate"),
        ]
        core.snapshotValue = makeSnapshot(
            enabled: ["libretranslate": true],
            active: makeSelection(providerId: "libretranslate")
        )
        core.switchResponses = [
            "libretranslate": makeSwitchResponse(
                languages: [makeLanguage(code: "en", name: "English")]
            ),
        ]
        let (main, _) = makeMainFlow(core: core)
        await main.bootstrap()
        return main
    }

    private func disabledMainViewModel() async -> MainViewModel {
        let core = FakeCore()
        core.descriptorsValue = [makeDescriptor(id: "google")]
        core.snapshotValue = makeSnapshot(enabled: ["google": false])
        let (main, _) = makeMainFlow(core: core)
        await main.bootstrap()
        return main
    }

    private func assertInput(
        in objects: [NSObject],
        value: String,
        placeholder: String,
        file: StaticString = #filePath,
        line: UInt = #line
    ) {
        let carriers = AccessibilityHostingProbe.carriers(in: objects, identifier: "Source text")
        XCTAssertFalse(carriers.isEmpty, "the text area must exist", file: file, line: line)
        for carrier in carriers {
            XCTAssertEqual(
                AccessibilityHostingProbe.stringAttribute(of: carrier, key: "accessibilityLabel"),
                "Source text",
                "the editor must keep its label",
                file: file,
                line: line
            )
            XCTAssertEqual(
                AccessibilityHostingProbe.value(of: carrier),
                value,
                "the editor must carry the typed text as its value",
                file: file,
                line: line
            )
            XCTAssertEqual(
                AccessibilityHostingProbe.placeholderValue(of: carrier),
                placeholder,
                "the editor must expose the placeholder like the web textarea does",
                file: file,
                line: line
            )
        }
    }

    func testEmptyInputCarriesItsPlaceholderValue() async {
        let main = await configuredMainViewModel()
        XCTAssertTrue(main.sourceText.isEmpty)
        let (hosting, objects) = await AccessibilityHostingProbe.hostedObjects(
            rootView: TranslationInputView(viewModel: main),
            title: "PlaceholderInputEmpty",
            size: Self.panelSize,
            readyIdentifiers: ["Source text"]
        )
        defer { AccessibilityHostingProbe.teardownStage(hosting) }
        assertInput(in: objects, value: "", placeholder: "Type or paste text here...")
    }

    func testTypedInputKeepsValueAndPlaceholder() async {
        let main = await configuredMainViewModel()
        main.sourceText = "hello"
        let (hosting, objects) = await AccessibilityHostingProbe.hostedObjects(
            rootView: TranslationInputView(viewModel: main),
            title: "PlaceholderInputTyped",
            size: Self.panelSize,
            readyIdentifiers: ["Source text"]
        )
        defer { AccessibilityHostingProbe.teardownStage(hosting) }
        assertInput(in: objects, value: "hello", placeholder: "Type or paste text here...")
    }

    func testDisabledInputCarriesTheSetupPlaceholderValue() async {
        let main = await disabledMainViewModel()
        let (hosting, objects) = await AccessibilityHostingProbe.hostedObjects(
            rootView: TranslationInputView(viewModel: main),
            title: "PlaceholderInputDisabled",
            size: Self.panelSize,
            readyIdentifiers: ["Source text"]
        )
        defer { AccessibilityHostingProbe.teardownStage(hosting) }
        assertInput(in: objects, value: "", placeholder: "Configure a provider to translate")
    }

    func testDisabledOutputPlaceholderIsReadableAsText() async {
        let main = await disabledMainViewModel()
        let (hosting, objects) = await AccessibilityHostingProbe.hostedObjects(
            rootView: TranslationOutputView(viewModel: main),
            title: "PlaceholderOutputDisabled",
            size: Self.panelSize,
            readyIdentifiers: ["Translated text"]
        )
        defer { AccessibilityHostingProbe.teardownStage(hosting) }
        let allTexts = objects.flatMap { object in
            AccessibilityHostingProbe.textChannels(of: object)
        }
        XCTAssertTrue(
            allTexts.contains { text in text.contains("Configure a provider to translate") },
            "the disabled-output hint must be readable, not accessibility-hidden"
        )
        assertAccessibilityCarriers(
            in: objects,
            identifier: "Translated text",
            label: "Translated text",
            value: ""
        )
    }

    func testEnabledEmptyOutputShowsNoPlaceholderText() async {
        let main = await configuredMainViewModel()
        let (hosting, objects) = await AccessibilityHostingProbe.hostedObjects(
            rootView: TranslationOutputView(viewModel: main),
            title: "PlaceholderOutputEnabled",
            size: Self.panelSize,
            readyIdentifiers: ["Translated text"]
        )
        defer { AccessibilityHostingProbe.teardownStage(hosting) }
        let allTexts = objects.flatMap { object in
            AccessibilityHostingProbe.textChannels(of: object)
        }
        XCTAssertFalse(
            allTexts.contains { text in text.contains("Configure a provider to translate") },
            "the hint belongs to the disabled state only, as in the web placeholder binding"
        )
    }

    private struct TwoEditorsProbe: View {
        let viewModel: MainViewModel
        @State private var note = ""

        var body: some View {
            VStack(spacing: 8) {
                TextEditor(text: $note)
                    .frame(height: 70)
                    .accessibilityIdentifier("Second editor")
                TranslationInputView(viewModel: viewModel)
                    .frame(height: 130)
                TranslationOutputView(viewModel: viewModel)
                    .frame(height: 90)
            }
        }
    }

    func testBridgeNeverTargetsAnotherTextEditor() async {
        let main = await configuredMainViewModel()
        let (hosting, objects) = await AccessibilityHostingProbe.hostedObjects(
            rootView: TwoEditorsProbe(viewModel: main),
            title: "BridgeTwoEditors",
            size: CGSize(width: 560, height: 420),
            readyIdentifiers: ["Source text", "Second editor", "Translated text"]
        )
        defer { AccessibilityHostingProbe.teardownStage(hosting) }
        for carrier in AccessibilityHostingProbe.carriers(in: objects, identifier: "Source text") {
            XCTAssertEqual(
                AccessibilityHostingProbe.placeholderValue(of: carrier),
                "Type or paste text here...",
                "the editor the bridge sits behind keeps its placeholder"
            )
        }
        for other in AccessibilityHostingProbe.carriers(in: objects, identifier: "Second editor") {
            XCTAssertNil(
                AccessibilityHostingProbe.placeholderValue(of: other),
                "the bridge must never attach to a text view it does not sit behind"
            )
        }
    }

    @Observable
    @MainActor
    final class EditorGate {
        var showLateEditor = false
    }

    private struct LateEditorProbe: View {
        let gate: EditorGate
        @State private var firstText = ""
        @State private var lateText = ""

        var body: some View {
            VStack(spacing: 8) {
                TextEditor(text: $firstText)
                    .frame(height: 90)
                    .accessibilityIdentifier("First editor")
                if gate.showLateEditor {
                    TextEditor(text: $lateText)
                        .frame(height: 90)
                        .accessibilityIdentifier("Late editor")
                        .background(
                            TextEditorPlaceholderBridge(placeholder: "Late editor placeholder")
                        )
                }
            }
        }
    }

    func testBridgeAttachesToTheEditorThatAppearsLater() async {
        let gate = EditorGate()
        let (hosting, firstObjects) = await AccessibilityHostingProbe.hostedObjects(
            rootView: LateEditorProbe(gate: gate),
            title: "BridgeLateEditor",
            size: CGSize(width: 560, height: 300),
            readyIdentifiers: ["First editor"]
        )
        defer { AccessibilityHostingProbe.teardownStage(hosting) }
        for carrier in AccessibilityHostingProbe.carriers(
            in: firstObjects,
            identifier: "First editor"
        ) {
            XCTAssertNil(AccessibilityHostingProbe.placeholderValue(of: carrier))
        }
        gate.showLateEditor = true
        await AccessibilityHostingProbe.settle(of: hosting, readyIdentifiers: ["Late editor"])
        for carrier in AccessibilityHostingProbe.carriers(
            in: AccessibilityHostingProbe.objects(of: hosting),
            identifier: "Late editor"
        ) {
            XCTAssertEqual(
                AccessibilityHostingProbe.placeholderValue(of: carrier),
                "Late editor placeholder",
                "the bridge must catch up when its editor appears after it"
            )
        }
        for carrier in AccessibilityHostingProbe.carriers(
            in: AccessibilityHostingProbe.objects(of: hosting),
            identifier: "First editor"
        ) {
            XCTAssertNil(
                AccessibilityHostingProbe.placeholderValue(of: carrier),
                "the other editor must stay untouched"
            )
        }
    }
}
