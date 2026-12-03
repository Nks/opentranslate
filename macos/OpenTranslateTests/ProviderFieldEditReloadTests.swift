import XCTest

@MainActor
final class ProviderFieldEditReloadTests: XCTestCase {
    private func makeEndpointDescriptor() -> ProviderDescriptorDto {
        makeDescriptor(
            id: "libretranslate",
            settingsFields: [makeField(key: "endpoint", label: "Endpoint URL")]
        )
    }

    func testActiveProviderFieldEditReloadsSession() async {
        let descriptor = makeEndpointDescriptor()
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providers: makeProvidersFile(
                libretranslate: makeLibreSettings(endpoint: "https://libretranslate.com")
            ),
            activeId: "libretranslate"
        )
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        core.snapshotValue.app.debounceMs = 900
        await viewModel.changeText(
            providerId: "libretranslate",
            field: descriptor.settingsFields[0],
            text: "http://localhost:5000"
        )
        XCTAssertEqual(bridge.session.debounceNanoseconds, 900_000_000)
    }

    func testInactiveProviderFieldEditAdoptsSnapshotButNeverSwitches() async {
        let descriptor = makeEndpointDescriptor()
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providers: makeProvidersFile(
                libretranslate: makeLibreSettings(endpoint: "https://libretranslate.com")
            ),
            activeId: "other"
        )
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        core.snapshotValue.app.debounceMs = 900
        await viewModel.changeText(
            providerId: "libretranslate",
            field: descriptor.settingsFields[0],
            text: "http://localhost:5000"
        )
        await bridge.session.pendingSettingsSwitch?.value
        XCTAssertEqual(bridge.session.debounceNanoseconds, 900_000_000)
        XCTAssertEqual(core.switchCalls, [])
    }

    func testEnabledToggleReloadsProviderListEvenOnInactiveProvider() async {
        let descriptor = makeDescriptor(
            id: "libretranslate",
            settingsFields: [
                makeField(key: "enabled", label: "Enable LibreTranslate", type: .boolean)
            ]
        )
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providers: makeProvidersFile(
                libretranslate: makeLibreSettings(enabled: false)
            ),
            activeId: "other"
        )
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        XCTAssertFalse(bridge.session.enabledProviderIds.contains("libretranslate"))
        core.snapshotValue.providers = makeProvidersFile(
            libretranslate: makeLibreSettings(enabled: true)
        )
        await viewModel.changeBoolean(
            providerId: "libretranslate",
            field: descriptor.settingsFields[0],
            value: true
        )
        XCTAssertTrue(bridge.session.enabledProviderIds.contains("libretranslate"))
    }
}
