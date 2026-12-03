import XCTest

@MainActor
final class ProviderSecretReloadTests: XCTestCase {
    func testSecretOfActiveProviderReSwitchesOnce() async {
        let descriptor = makeDescriptor(
            id: "libretranslate",
            secretFields: [makeSecretField()]
        )
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providers: makeProvidersFile(
                libretranslate: makeLibreSettings(enabled: true)
            ),
            activeId: "libretranslate"
        )
        core.switchResponses = [
            "libretranslate": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
        ]
        await bridge.session.bootstrap()
        bridge.session.secretSwitchQuietNanoseconds = 1_000_000
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        await viewModel.changeSecret(
            providerId: "libretranslate",
            field: descriptor.secretFields[0],
            text: "k"
        )
        await bridge.session.pendingSettingsSwitch?.value
        XCTAssertEqual(core.switchCalls, ["libretranslate", "libretranslate"])
        XCTAssertEqual(bridge.session.activeProviderId, "libretranslate")
    }

    func testSecretOfInactiveProviderDoesNotSwitch() async {
        let (core, bridge) = makeProvidersSetup(
            descriptors: [
                makeDescriptor(id: "google"),
                makeDescriptor(id: "libretranslate", secretFields: [makeSecretField()]),
            ],
            providers: makeProvidersFile(
                google: makeGoogleSettings(enabled: true),
                libretranslate: makeLibreSettings(enabled: true)
            ),
            activeId: "google"
        )
        core.switchResponses = [
            "google": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
            "libretranslate": makeSwitchResponse(languages: [makeLanguage(code: "es")]),
        ]
        await bridge.session.bootstrap()
        bridge.session.secretSwitchQuietNanoseconds = 1_000_000
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        await viewModel.changeSecret(
            providerId: "libretranslate",
            field: makeSecretField(),
            text: "k"
        )
        await bridge.session.pendingSettingsSwitch?.value
        XCTAssertEqual(core.switchCalls, ["google"])
        XCTAssertEqual(bridge.session.activeProviderId, "google")
    }

    func testSecretAfterMainWindowSwitchKeepsThatProviderAndItsSelection() async {
        let (core, bridge) = makeProvidersSetup(
            descriptors: [
                makeDescriptor(id: "google"),
                makeDescriptor(id: "libretranslate", secretFields: [makeSecretField()]),
            ],
            providers: makeProvidersFile(
                google: makeGoogleSettings(enabled: true),
                libretranslate: makeLibreSettings(enabled: true)
            ),
            activeId: "google"
        )
        core.switchResponses = [
            "google": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
            "libretranslate": makeSwitchResponse(
                languages: [makeLanguage(code: "es"), makeLanguage(code: "fr")]
            ),
        ]
        await bridge.session.bootstrap()
        await bridge.session.switchProvider("libretranslate")
        await bridge.session.changeTarget("fr")
        XCTAssertEqual(bridge.session.targetHistory, ["fr"])
        bridge.session.secretSwitchQuietNanoseconds = 1_000_000
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        await viewModel.changeSecret(
            providerId: "libretranslate",
            field: makeSecretField(),
            text: "k"
        )
        await bridge.session.pendingSettingsSwitch?.value
        XCTAssertEqual(core.switchCalls, ["google", "libretranslate", "libretranslate"])
        XCTAssertEqual(bridge.session.activeProviderId, "libretranslate")
        XCTAssertEqual(bridge.session.targetLanguage, "fr")
        XCTAssertEqual(bridge.session.targetHistory, ["fr"])
        XCTAssertEqual(core.snapshotValue.app.activeProvider.providerId, "google")
    }

    func testSecretOfAnotherProviderNeverReAdoptsTheMainSelection() async {
        let (core, bridge) = makeProvidersSetup(
            descriptors: [
                makeDescriptor(id: "google", secretFields: [makeSecretField()]),
                makeDescriptor(id: "libretranslate"),
            ],
            providers: makeProvidersFile(
                google: makeGoogleSettings(enabled: true),
                libretranslate: makeLibreSettings(enabled: true)
            ),
            activeId: "google"
        )
        core.switchResponses = [
            "google": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
            "libretranslate": makeSwitchResponse(languages: [makeLanguage(code: "es")]),
        ]
        await bridge.session.bootstrap()
        await bridge.session.switchProvider("libretranslate")
        bridge.session.secretSwitchQuietNanoseconds = 1_000_000
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        await viewModel.changeSecret(
            providerId: "google",
            field: makeSecretField(),
            text: "k"
        )
        await bridge.session.pendingSettingsSwitch?.value
        XCTAssertEqual(core.switchCalls, ["google", "libretranslate"])
        XCTAssertEqual(bridge.session.activeProviderId, "libretranslate")
        XCTAssertEqual(bridge.session.targetLanguage, "es")
    }
}
