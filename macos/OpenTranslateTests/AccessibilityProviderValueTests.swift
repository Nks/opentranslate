import AppKit
import SwiftUI
import XCTest

@MainActor
final class AccessibilityProviderValueTests: XCTestCase {
    private static let panelSize = CGSize(width: 640, height: 320)

    private func bootedSession(
        providerId: String,
        displayName: String,
        enabled: Bool
    ) async -> ProviderSessionModel {
        let core = FakeCore()
        core.descriptorsValue = [makeDescriptor(id: providerId, displayName: displayName)]
        core.snapshotValue = makeSnapshot(
            enabled: [providerId: enabled],
            active: makeSelection(providerId: enabled ? providerId : nil)
        )
        core.switchResponses = [
            providerId: makeSwitchResponse(languages: [makeLanguage(code: "en", name: "English")]),
        ]
        let session = ProviderSessionModel(core: core)
        await session.bootstrap()
        return session
    }

    func testProviderMenuCarriesSelectedNameAndPlaceholderAsValue() async {
        let selectedSession = await bootedSession(
            providerId: "libretranslate",
            displayName: "LibreTranslate",
            enabled: true
        )
        let (hostingSelected, objectsSelected) = await AccessibilityHostingProbe.hostedObjects(
            rootView: ProviderPickerView(session: selectedSession) { _ in },
            title: "ValueProviderSelected",
            size: Self.panelSize,
            readyIdentifiers: ["Translation provider"]
        )
        defer { AccessibilityHostingProbe.teardownStage(hostingSelected) }
        assertAccessibilityCarriers(
            in: objectsSelected,
            identifier: "Translation provider",
            label: "Translation provider",
            value: "LibreTranslate"
        )
        for carrier in AccessibilityHostingProbe.carriers(
            in: objectsSelected,
            identifier: "Translation provider"
        ) {
            XCTAssertEqual(
                AccessibilityHostingProbe.channelCounts(of: carrier),
                ["Translation provider": 1, "LibreTranslate": 1],
                "the provider menu must expose label and value once each"
            )
        }

        let unsetSession = await bootedSession(
            providerId: "google",
            displayName: "Google Cloud Translation",
            enabled: false
        )
        let (hostingUnset, objectsUnset) = await AccessibilityHostingProbe.hostedObjects(
            rootView: ProviderPickerView(session: unsetSession) { _ in },
            title: "ValueProviderUnset",
            size: Self.panelSize,
            readyIdentifiers: ["Translation provider"]
        )
        defer { AccessibilityHostingProbe.teardownStage(hostingUnset) }
        assertAccessibilityCarriers(
            in: objectsUnset,
            identifier: "Translation provider",
            label: "Translation provider",
            value: "Select provider"
        )
        for carrier in AccessibilityHostingProbe.carriers(
            in: objectsUnset,
            identifier: "Translation provider"
        ) {
            XCTAssertEqual(
                AccessibilityHostingProbe.channelCounts(of: carrier),
                ["Translation provider": 1, "Select provider": 1],
                "the provider menu must expose label and value once each"
            )
        }
    }
}
