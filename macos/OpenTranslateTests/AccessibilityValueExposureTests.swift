import AppKit
import SwiftUI
import XCTest

@MainActor
final class AccessibilityValueExposureTests: XCTestCase {
    private static let panelSize = CGSize(width: 640, height: 320)

    private func configuredMainViewModel(translatedText: String = "") async -> MainViewModel {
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
                languages: [
                    makeLanguage(code: "en", name: "English"),
                    makeLanguage(code: "es", name: "Spanish"),
                    makeLanguage(code: "de", name: "German"),
                ]
            ),
        ]
        let (main, _) = makeMainFlow(core: core)
        await main.bootstrap()
        main.translatedText = translatedText
        return main
    }

    func testTranslatedTextCarriesLabelAndContentValue() async {
        let main = await configuredMainViewModel(translatedText: "Buenos dias, a todos.")
        let (hosting, objects) = await AccessibilityHostingProbe.hostedObjects(
            rootView: TranslationOutputView(viewModel: main),
            title: "ValueOutputFilled",
            size: Self.panelSize,
            readyIdentifiers: ["Translated text"]
        )
        defer { AccessibilityHostingProbe.teardownStage(hosting) }
        assertAccessibilityCarriers(
            in: objects,
            identifier: "Translated text",
            label: "Translated text",
            value: "Buenos dias, a todos."
        )
        for carrier in AccessibilityHostingProbe.carriers(
            in: objects,
            identifier: "Translated text"
        ) {
            XCTAssertEqual(
                AccessibilityHostingProbe.channelCounts(of: carrier),
                ["Translated text": 1, "Buenos dias, a todos.": 1],
                "the output element must read its label and its content once each"
            )
        }
    }

    func testTranslatedTextElementExistsWithEmptyValue() async {
        let main = await configuredMainViewModel()
        let (hosting, objects) = await AccessibilityHostingProbe.hostedObjects(
            rootView: TranslationOutputView(viewModel: main),
            title: "ValueOutputEmpty",
            size: Self.panelSize,
            readyIdentifiers: ["Translated text"]
        )
        defer { AccessibilityHostingProbe.teardownStage(hosting) }
        assertAccessibilityCarriers(
            in: objects,
            identifier: "Translated text",
            label: "Translated text",
            value: ""
        )
        let emptyCarriers = AccessibilityHostingProbe.carriers(
            in: objects,
            identifier: "Translated text"
        )
        XCTAssertFalse(emptyCarriers.isEmpty, "the empty output element must exist")
        for emptyCarrier in emptyCarriers {
            XCTAssertEqual(
                AccessibilityHostingProbe.channelCounts(of: emptyCarrier),
                ["Translated text": 1],
                "the empty output element must not smuggle its label into the value"
            )
            XCTAssertEqual(
                AccessibilityHostingProbe.subtreeChannelCounts(of: emptyCarrier),
                ["Translated text": 1],
                "no child of the empty output element may repeat content"
            )
        }
    }

    private func assertReadOnceEach(
        in objects: [NSObject],
        identifier: String,
        label: String,
        value: String,
        file: StaticString = #filePath,
        line: UInt = #line
    ) {
        for carrier in AccessibilityHostingProbe.carriers(in: objects, identifier: identifier) {
            XCTAssertEqual(
                AccessibilityHostingProbe.channelCounts(of: carrier),
                [label: 1, value: 1],
                "the \(identifier) control must expose label and value once each",
                file: file,
                line: line
            )
        }
    }

    private func selectorView(
        label: String,
        languages: [Language],
        selectedCode: String?,
        autoDetectOption: Bool
    ) -> LanguageSelectorView {
        LanguageSelectorView(
            label: label,
            languages: languages,
            selectedCode: selectedCode,
            autoDetectOption: autoDetectOption,
            onSelect: { _ in }
        )
    }

    func testSourceLanguageSelectorCarriesSelectionAndAutoDetectAsValue() async {
        let languages = [
            makeLanguage(code: "en", name: "English"),
            makeLanguage(code: "de", name: "German"),
        ]
        let (hostingSelected, objectsSelected) = await AccessibilityHostingProbe.hostedObjects(
            rootView: selectorView(
                label: "Source language",
                languages: languages,
                selectedCode: "de",
                autoDetectOption: true
            ),
            title: "ValueSourceGerman",
            size: Self.panelSize,
            readyIdentifiers: ["Source language"]
        )
        defer { AccessibilityHostingProbe.teardownStage(hostingSelected) }
        assertAccessibilityCarriers(
            in: objectsSelected,
            identifier: "Source language",
            label: "Source language",
            value: "German"
        )
        assertReadOnceEach(
            in: objectsSelected,
            identifier: "Source language",
            label: "Source language",
            value: "German"
        )

        let (hostingAuto, objectsAuto) = await AccessibilityHostingProbe.hostedObjects(
            rootView: selectorView(
                label: "Source language",
                languages: languages,
                selectedCode: nil,
                autoDetectOption: true
            ),
            title: "ValueSourceAuto",
            size: Self.panelSize,
            readyIdentifiers: ["Source language"]
        )
        defer { AccessibilityHostingProbe.teardownStage(hostingAuto) }
        assertAccessibilityCarriers(
            in: objectsAuto,
            identifier: "Source language",
            label: "Source language",
            value: "Auto Detect"
        )
        assertReadOnceEach(
            in: objectsAuto,
            identifier: "Source language",
            label: "Source language",
            value: "Auto Detect"
        )
    }

    func testTargetLanguageSelectorCarriesSelectionAndPlaceholderAsValue() async {
        let languages = [
            makeLanguage(code: "en", name: "English"),
            makeLanguage(code: "es", name: "Spanish"),
        ]
        let (hostingSelected, objectsSelected) = await AccessibilityHostingProbe.hostedObjects(
            rootView: selectorView(
                label: "Target language",
                languages: languages,
                selectedCode: "es",
                autoDetectOption: false
            ),
            title: "ValueTargetSpanish",
            size: Self.panelSize,
            readyIdentifiers: ["Target language"]
        )
        defer { AccessibilityHostingProbe.teardownStage(hostingSelected) }
        assertAccessibilityCarriers(
            in: objectsSelected,
            identifier: "Target language",
            label: "Target language",
            value: "Spanish"
        )
        assertReadOnceEach(
            in: objectsSelected,
            identifier: "Target language",
            label: "Target language",
            value: "Spanish"
        )

        let (hostingUnset, objectsUnset) = await AccessibilityHostingProbe.hostedObjects(
            rootView: selectorView(
                label: "Target language",
                languages: languages,
                selectedCode: nil,
                autoDetectOption: false
            ),
            title: "ValueTargetUnset",
            size: Self.panelSize,
            readyIdentifiers: ["Target language"]
        )
        defer { AccessibilityHostingProbe.teardownStage(hostingUnset) }
        assertAccessibilityCarriers(
            in: objectsUnset,
            identifier: "Target language",
            label: "Target language",
            value: "Select language"
        )
        assertReadOnceEach(
            in: objectsUnset,
            identifier: "Target language",
            label: "Target language",
            value: "Select language"
        )
    }

    func testEmptyCatalogSelectorStillCarriesItsPlaceholderValue() async {
        let (hosting, objects) = await AccessibilityHostingProbe.hostedObjects(
            rootView: selectorView(
                label: "Source language",
                languages: [],
                selectedCode: nil,
                autoDetectOption: true
            ),
            title: "ValueSourceNoLanguages",
            size: Self.panelSize,
            readyIdentifiers: ["Source language"]
        )
        defer { AccessibilityHostingProbe.teardownStage(hosting) }
        assertAccessibilityCarriers(
            in: objects,
            identifier: "Source language",
            label: "Source language",
            value: "Provider has no languages"
        )
        assertReadOnceEach(
            in: objects,
            identifier: "Source language",
            label: "Source language",
            value: "Provider has no languages"
        )
    }
}
