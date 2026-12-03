import AppKit
import SwiftUI
import XCTest

@MainActor
final class AccessibilityLiveValueTests: XCTestCase {
    private static let panelSize = CGSize(width: 640, height: 360)

    private func pairLanguages() -> [Language] {
        [
            makeLanguage(code: "en", name: "English"),
            makeLanguage(code: "de", name: "German"),
            makeLanguage(code: "es", name: "Spanish"),
        ]
    }

    private func twoProviderCore() -> FakeCore {
        let core = FakeCore()
        core.descriptorsValue = [
            makeDescriptor(id: "libretranslate", displayName: "LibreTranslate"),
            makeDescriptor(id: "google", displayName: "Google Cloud Translation"),
        ]
        core.snapshotValue = makeSnapshot(
            enabled: ["libretranslate": true, "google": true],
            active: makeSelection(providerId: "libretranslate")
        )
        core.switchResponses = [
            "libretranslate": makeSwitchResponse(languages: pairLanguages()),
            "google": makeSwitchResponse(
                languages: pairLanguages(),
                capabilities: makeCapabilities(textTranslation: false)
            ),
        ]
        return core
    }

    private struct SelectorHarness: View {
        let session: ProviderSessionModel

        var body: some View {
            LanguageSelectorView(
                label: "Source language",
                languages: session.sourceLanguages,
                selectedCode: session.selectedSourceCode,
                autoDetectOption: true,
                onSelect: { code in
                    Task {
                        await session.changeSource(code)
                    }
                }
            )
        }
    }

    func testTranslatedTextValueFollowsTheModel() async {
        let core = twoProviderCore()
        let (main, _) = makeMainFlow(core: core)
        await main.bootstrap()
        main.translatedText = "First translation."
        let (hosting, firstObjects) = await AccessibilityHostingProbe.hostedObjects(
            rootView: TranslationOutputView(viewModel: main),
            title: "LiveOutput",
            size: Self.panelSize,
            readyIdentifiers: ["Translated text"]
        )
        defer { AccessibilityHostingProbe.teardownStage(hosting) }
        assertAccessibilityCarriers(
            in: firstObjects,
            identifier: "Translated text",
            label: "Translated text",
            value: "First translation."
        )
        main.translatedText = "Second translation."
        await AccessibilityHostingProbe.settle(
            of: hosting,
            readyIdentifiers: ["Translated text"]
        )
        assertAccessibilityCarriers(
            in: AccessibilityHostingProbe.objects(of: hosting),
            identifier: "Translated text",
            label: "Translated text",
            value: "Second translation."
        )
        let carrier = AccessibilityHostingProbe.carriers(
            in: AccessibilityHostingProbe.objects(of: hosting),
            identifier: "Translated text"
        ).first
        if let carrier {
            XCTAssertEqual(
                AccessibilityHostingProbe.channelCounts(of: carrier),
                ["Translated text": 1, "Second translation.": 1],
                "the value must move with the model and leave no stale content"
            )
        }
    }

    func testTypedTextValueFollowsTheModel() async {
        let core = twoProviderCore()
        let (main, _) = makeMainFlow(core: core)
        await main.bootstrap()
        let (hosting, firstObjects) = await AccessibilityHostingProbe.hostedObjects(
            rootView: TranslationInputView(viewModel: main),
            title: "LiveInput",
            size: Self.panelSize,
            readyIdentifiers: ["Source text"]
        )
        defer { AccessibilityHostingProbe.teardownStage(hosting) }
        assertAccessibilityCarriers(
            in: firstObjects,
            identifier: "Source text",
            label: "Source text",
            value: ""
        )
        main.sourceText = "hello world"
        await AccessibilityHostingProbe.settle(of: hosting, readyIdentifiers: ["Source text"])
        assertAccessibilityCarriers(
            in: AccessibilityHostingProbe.objects(of: hosting),
            identifier: "Source text",
            label: "Source text",
            value: "hello world"
        )
    }

    func testPlaceholderFollowsDisableAndEnable() async {
        let core = twoProviderCore()
        let (main, _) = makeMainFlow(core: core)
        await main.bootstrap()
        let (hosting, objectsOn) = await AccessibilityHostingProbe.hostedObjects(
            rootView: TranslationInputView(viewModel: main),
            title: "LivePlaceholderOn",
            size: Self.panelSize,
            readyIdentifiers: ["Source text"]
        )
        defer { AccessibilityHostingProbe.teardownStage(hosting) }
        for carrier in AccessibilityHostingProbe.carriers(
            in: objectsOn,
            identifier: "Source text"
        ) {
            XCTAssertEqual(
                AccessibilityHostingProbe.placeholderValue(of: carrier),
                "Type or paste text here..."
            )
        }
        await main.switchProvider("google")
        await AccessibilityHostingProbe.settle(of: hosting, readyIdentifiers: ["Source text"])
        for carrier in AccessibilityHostingProbe.carriers(
            in: AccessibilityHostingProbe.objects(of: hosting),
            identifier: "Source text"
        ) {
            XCTAssertEqual(
                AccessibilityHostingProbe.placeholderValue(of: carrier),
                "Configure a provider to translate",
                "the placeholder must follow input disabling"
            )
        }
        await main.switchProvider("libretranslate")
        await AccessibilityHostingProbe.settle(of: hosting, readyIdentifiers: ["Source text"])
        for carrier in AccessibilityHostingProbe.carriers(
            in: AccessibilityHostingProbe.objects(of: hosting),
            identifier: "Source text"
        ) {
            XCTAssertEqual(
                AccessibilityHostingProbe.placeholderValue(of: carrier),
                "Type or paste text here...",
                "the placeholder must follow input re-enabling"
            )
        }
    }

    func testSourceSelectorValueFollowsTheSession() async {
        let core = twoProviderCore()
        let (main, session) = makeMainFlow(core: core)
        await main.bootstrap()
        let (hosting, firstObjects) = await AccessibilityHostingProbe.hostedObjects(
            rootView: SelectorHarness(session: session),
            title: "LiveSelector",
            size: Self.panelSize,
            readyIdentifiers: ["Source language"]
        )
        defer { AccessibilityHostingProbe.teardownStage(hosting) }
        assertAccessibilityCarriers(
            in: firstObjects,
            identifier: "Source language",
            label: "Source language",
            value: "Auto Detect"
        )
        await session.changeSource("de")
        await AccessibilityHostingProbe.settle(of: hosting, readyIdentifiers: ["Source language"])
        assertAccessibilityCarriers(
            in: AccessibilityHostingProbe.objects(of: hosting),
            identifier: "Source language",
            label: "Source language",
            value: "German"
        )
    }

    func testProviderValueFollowsTheSession() async {
        let core = twoProviderCore()
        let (main, session) = makeMainFlow(core: core)
        await main.bootstrap()
        let (hosting, firstObjects) = await AccessibilityHostingProbe.hostedObjects(
            rootView: ProviderPickerView(session: session) { providerId in
                Task {
                    await session.switchProvider(providerId)
                }
            },
            title: "LiveProvider",
            size: Self.panelSize,
            readyIdentifiers: ["Translation provider"]
        )
        defer { AccessibilityHostingProbe.teardownStage(hosting) }
        assertAccessibilityCarriers(
            in: firstObjects,
            identifier: "Translation provider",
            label: "Translation provider",
            value: "LibreTranslate"
        )
        await session.switchProvider("google")
        await AccessibilityHostingProbe.settle(
            of: hosting,
            readyIdentifiers: ["Translation provider"]
        )
        assertAccessibilityCarriers(
            in: AccessibilityHostingProbe.objects(of: hosting),
            identifier: "Translation provider",
            label: "Translation provider",
            value: "Google Cloud Translation"
        )
    }
}
