import XCTest

@MainActor
final class ProviderSettingsReloadTests: XCTestCase {
    func testEnablingFirstProviderMakesMainWindowAbleToTranslate() async {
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
            )
        )
        core.switchResponses = [
            "libretranslate": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
        ]
        await bridge.session.bootstrap()
        XCTAssertFalse(bridge.session.hasConfiguredProvider)
        XCTAssertFalse(bridge.session.canTranslate)
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        core.snapshotValue.providers = makeProvidersFile(
            libretranslate: makeLibreSettings(enabled: true)
        )
        await viewModel.changeBoolean(
            providerId: "libretranslate",
            field: descriptor.settingsFields[0],
            value: true
        )
        await bridge.session.pendingSettingsSwitch?.value
        XCTAssertEqual(bridge.session.activeProviderId, "libretranslate")
        XCTAssertTrue(bridge.session.hasConfiguredProvider)
        XCTAssertTrue(bridge.session.canTranslate)
        XCTAssertEqual(core.switchCalls, ["libretranslate"])
    }

    func testActiveProviderEndpointEditReSwitchesOnceAndKeepsOnScreenText() async {
        let descriptor = makeDescriptor(
            id: "libretranslate",
            settingsFields: [makeField(key: "endpoint", label: "Endpoint URL")]
        )
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providers: makeProvidersFile(
                libretranslate: makeLibreSettings(
                    enabled: true,
                    endpoint: "https://libretranslate.com"
                )
            ),
            activeId: "libretranslate"
        )
        core.switchResponses = [
            "libretranslate": makeSwitchResponse(
                languages: [makeLanguage(code: "en"), makeLanguage(code: "es")]
            ),
        ]
        await bridge.loadIfNeeded()
        await bridge.session.switchProvider("libretranslate")
        let targetBefore = bridge.session.targetLanguage
        let main = MainViewModel(session: bridge.session)
        main.sourceText = "Hello"
        main.translatedText = "Hola"
        let switchesBefore = core.switchCalls.count
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        core.snapshotValue.providers = makeProvidersFile(
            libretranslate: makeLibreSettings(
                enabled: true,
                endpoint: "http://localhost:5000"
            )
        )
        await viewModel.changeText(
            providerId: "libretranslate",
            field: descriptor.settingsFields[0],
            text: "http://localhost:5000"
        )
        await bridge.session.pendingSettingsSwitch?.value
        XCTAssertEqual(core.switchCalls.count, switchesBefore + 1)
        XCTAssertEqual(core.switchCalls.last, "libretranslate")
        XCTAssertEqual(main.sourceText, "Hello")
        XCTAssertEqual(main.translatedText, "Hola")
        XCTAssertEqual(bridge.session.targetLanguage, targetBefore)
    }

    func testInactiveProviderEndpointEditDoesNotSwitch() async {
        let descriptor = makeDescriptor(
            id: "libretranslate",
            settingsFields: [makeField(key: "endpoint", label: "Endpoint URL")]
        )
        let (core, bridge) = makeProvidersSetup(
            descriptors: [makeDescriptor(id: "google"), descriptor],
            providers: makeProvidersFile(
                google: makeGoogleSettings(enabled: true),
                libretranslate: makeLibreSettings(
                    enabled: true,
                    endpoint: "https://libretranslate.com"
                )
            ),
            activeId: "google"
        )
        core.switchResponses = [
            "google": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
            "libretranslate": makeSwitchResponse(languages: [makeLanguage(code: "es")]),
        ]
        await bridge.loadIfNeeded()
        await bridge.session.switchProvider("google")
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        core.snapshotValue.providers = makeProvidersFile(
            google: makeGoogleSettings(enabled: true),
            libretranslate: makeLibreSettings(
                enabled: true,
                endpoint: "http://localhost:5000"
            )
        )
        await viewModel.changeText(
            providerId: "libretranslate",
            field: descriptor.settingsFields[0],
            text: "http://localhost:5000"
        )
        XCTAssertEqual(core.switchCalls, ["google"])
        XCTAssertEqual(bridge.session.activeProviderId, "google")
    }

    func testDisablingActiveProviderReSwitchesOnce() async {
        let descriptor = makeDescriptor(
            id: "libretranslate",
            settingsFields: [
                makeField(key: "enabled", label: "Enable LibreTranslate", type: .boolean)
            ]
        )
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providers: makeProvidersFile(
                libretranslate: makeLibreSettings(
                    enabled: true,
                    endpoint: "https://libretranslate.com"
                )
            ),
            activeId: "libretranslate"
        )
        core.switchResponses = [
            "libretranslate": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
        ]
        await bridge.session.bootstrap()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        core.snapshotValue.providers = makeProvidersFile(
            libretranslate: makeLibreSettings(
                enabled: false,
                endpoint: "https://libretranslate.com"
            )
        )
        await viewModel.changeBoolean(
            providerId: "libretranslate",
            field: descriptor.settingsFields[0],
            value: false
        )
        await bridge.session.pendingSettingsSwitch?.value
        XCTAssertEqual(core.switchCalls, ["libretranslate", "libretranslate"])
        XCTAssertFalse(bridge.session.enabledProviderIds.contains("libretranslate"))
        XCTAssertFalse(bridge.session.hasConfiguredProvider)
    }

    func testResetThroughAdvancedTabThenEnablingSwitchesToTheProvider() async {
        let descriptor = makeDescriptor(
            id: "libretranslate",
            settingsFields: [
                makeField(key: "enabled", label: "Enable LibreTranslate", type: .boolean)
            ]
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
        XCTAssertEqual(core.switchCalls, ["libretranslate"])
        let advanced = AdvancedSettingsViewModel(bridge: bridge)
        core.snapshotValue = makeSnapshot()
        await advanced.confirmReset()
        XCTAssertNil(bridge.session.activeProviderId)
        XCTAssertFalse(bridge.session.enabledProviderIds.contains("libretranslate"))
        XCTAssertEqual(bridge.session.languages, [])
        XCTAssertEqual(core.switchCalls, ["libretranslate"])
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        core.snapshotValue.providers = makeProvidersFile(
            libretranslate: makeLibreSettings(enabled: true)
        )
        await viewModel.changeBoolean(
            providerId: "libretranslate",
            field: descriptor.settingsFields[0],
            value: true
        )
        await bridge.session.pendingSettingsSwitch?.value
        XCTAssertEqual(core.switchCalls, ["libretranslate", "libretranslate"])
        XCTAssertEqual(bridge.session.activeProviderId, "libretranslate")
        XCTAssertTrue(bridge.session.canTranslate)
    }

}
