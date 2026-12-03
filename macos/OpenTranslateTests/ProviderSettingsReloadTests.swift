import XCTest

@MainActor
final class ProviderSettingsReloadTests: XCTestCase {
    func testEnablingFirstProviderMakesMainWindowAbleToTranslate() async {
        let descriptor = makeDescriptor(
            id: "libre",
            settingsFields: [
                makeField(key: "enabled", label: "Enable LibreTranslate", type: .boolean)
            ]
        )
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providersJSON: "{\"libre\":{\"enabled\":false}}"
        )
        core.switchResponses = [
            "libre": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
        ]
        await bridge.session.bootstrap()
        XCTAssertFalse(bridge.session.hasConfiguredProvider)
        XCTAssertFalse(bridge.session.canTranslate)
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        core.snapshotValue.providers = "{\"libre\":{\"enabled\":true}}"
        await viewModel.changeBoolean(
            providerId: "libre",
            field: descriptor.settingsFields[0],
            value: true
        )
        await bridge.session.pendingSettingsSwitch?.value
        XCTAssertEqual(bridge.session.activeProviderId, "libre")
        XCTAssertTrue(bridge.session.hasConfiguredProvider)
        XCTAssertTrue(bridge.session.canTranslate)
        XCTAssertEqual(core.switchCalls, ["libre"])
    }

    func testActiveProviderEndpointEditReSwitchesOnceAndKeepsOnScreenText() async {
        let descriptor = makeDescriptor(
            id: "libre",
            settingsFields: [makeField(key: "endpoint", label: "Endpoint URL")]
        )
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providersJSON: "{\"libre\":{\"enabled\":true,\"endpoint\":\"https://libretranslate.com\"}}",
            activeId: "libre"
        )
        core.switchResponses = [
            "libre": makeSwitchResponse(
                languages: [makeLanguage(code: "en"), makeLanguage(code: "es")]
            ),
        ]
        await bridge.loadIfNeeded()
        await bridge.session.switchProvider("libre")
        let targetBefore = bridge.session.targetLanguage
        let main = MainViewModel(session: bridge.session)
        main.sourceText = "Hello"
        main.translatedText = "Hola"
        let switchesBefore = core.switchCalls.count
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        core.snapshotValue.providers =
            "{\"libre\":{\"enabled\":true,\"endpoint\":\"http://localhost:5000\"}}"
        await viewModel.changeText(
            providerId: "libre",
            field: descriptor.settingsFields[0],
            text: "http://localhost:5000"
        )
        await bridge.session.pendingSettingsSwitch?.value
        XCTAssertEqual(core.switchCalls.count, switchesBefore + 1)
        XCTAssertEqual(core.switchCalls.last, "libre")
        XCTAssertEqual(main.sourceText, "Hello")
        XCTAssertEqual(main.translatedText, "Hola")
        XCTAssertEqual(bridge.session.targetLanguage, targetBefore)
    }

    func testInactiveProviderEndpointEditDoesNotSwitch() async {
        let descriptor = makeDescriptor(
            id: "b",
            settingsFields: [makeField(key: "endpoint", label: "Endpoint URL")]
        )
        let (core, bridge) = makeProvidersSetup(
            descriptors: [makeDescriptor(id: "a"), descriptor],
            providersJSON: """
            {"a":{"enabled":true},"b":{"enabled":true,"endpoint":"https://libretranslate.com"}}
            """,
            activeId: "a"
        )
        core.switchResponses = [
            "a": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
            "b": makeSwitchResponse(languages: [makeLanguage(code: "es")]),
        ]
        await bridge.loadIfNeeded()
        await bridge.session.switchProvider("a")
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        core.snapshotValue.providers = """
        {"a":{"enabled":true},"b":{"enabled":true,"endpoint":"http://localhost:5000"}}
        """
        await viewModel.changeText(
            providerId: "b",
            field: descriptor.settingsFields[0],
            text: "http://localhost:5000"
        )
        XCTAssertEqual(core.switchCalls, ["a"])
        XCTAssertEqual(bridge.session.activeProviderId, "a")
    }

    func testSecretOfActiveProviderReSwitchesOnce() async {
        let descriptor = makeDescriptor(
            id: "libre",
            secretFields: [makeSecretField()]
        )
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providersJSON: "{\"libre\":{\"enabled\":true}}",
            activeId: "libre"
        )
        core.switchResponses = [
            "libre": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
        ]
        await bridge.session.bootstrap()
        bridge.session.secretSwitchQuietNanoseconds = 1_000_000
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        await viewModel.changeSecret(
            providerId: "libre",
            field: descriptor.secretFields[0],
            text: "k"
        )
        await bridge.session.pendingSettingsSwitch?.value
        XCTAssertEqual(core.switchCalls, ["libre", "libre"])
        XCTAssertEqual(bridge.session.activeProviderId, "libre")
    }

    func testSecretOfInactiveProviderDoesNotSwitch() async {
        let (core, bridge) = makeProvidersSetup(
            descriptors: [
                makeDescriptor(id: "a"),
                makeDescriptor(id: "b", secretFields: [makeSecretField()]),
            ],
            providersJSON: "{\"a\":{\"enabled\":true},\"b\":{\"enabled\":true}}",
            activeId: "a"
        )
        core.switchResponses = [
            "a": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
            "b": makeSwitchResponse(languages: [makeLanguage(code: "es")]),
        ]
        await bridge.session.bootstrap()
        bridge.session.secretSwitchQuietNanoseconds = 1_000_000
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        await viewModel.changeSecret(
            providerId: "b",
            field: makeSecretField(),
            text: "k"
        )
        await bridge.session.pendingSettingsSwitch?.value
        XCTAssertEqual(core.switchCalls, ["a"])
        XCTAssertEqual(bridge.session.activeProviderId, "a")
    }

    func testSecretAfterMainWindowSwitchKeepsThatProviderAndItsSelection() async {
        let (core, bridge) = makeProvidersSetup(
            descriptors: [
                makeDescriptor(id: "a"),
                makeDescriptor(id: "b", secretFields: [makeSecretField()]),
            ],
            providersJSON: "{\"a\":{\"enabled\":true},\"b\":{\"enabled\":true}}",
            activeId: "a"
        )
        core.switchResponses = [
            "a": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
            "b": makeSwitchResponse(
                languages: [makeLanguage(code: "es"), makeLanguage(code: "fr")]
            ),
        ]
        await bridge.session.bootstrap()
        await bridge.session.switchProvider("b")
        await bridge.session.changeTarget("fr")
        XCTAssertEqual(bridge.session.targetHistory, ["fr"])
        bridge.session.secretSwitchQuietNanoseconds = 1_000_000
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        await viewModel.changeSecret(
            providerId: "b",
            field: makeSecretField(),
            text: "k"
        )
        await bridge.session.pendingSettingsSwitch?.value
        XCTAssertEqual(core.switchCalls, ["a", "b", "b"])
        XCTAssertEqual(bridge.session.activeProviderId, "b")
        XCTAssertEqual(bridge.session.targetLanguage, "fr")
        XCTAssertEqual(bridge.session.targetHistory, ["fr"])
        XCTAssertEqual(core.snapshotValue.app.activeProvider.providerId, "a")
    }

    func testDisablingActiveProviderReSwitchesOnce() async {
        let descriptor = makeDescriptor(
            id: "libre",
            settingsFields: [
                makeField(key: "enabled", label: "Enable LibreTranslate", type: .boolean)
            ]
        )
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providersJSON: "{\"libre\":{\"enabled\":true,\"endpoint\":\"https://libretranslate.com\"}}",
            activeId: "libre"
        )
        core.switchResponses = [
            "libre": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
        ]
        await bridge.session.bootstrap()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        core.snapshotValue.providers =
            "{\"libre\":{\"enabled\":false,\"endpoint\":\"https://libretranslate.com\"}}"
        await viewModel.changeBoolean(
            providerId: "libre",
            field: descriptor.settingsFields[0],
            value: false
        )
        await bridge.session.pendingSettingsSwitch?.value
        XCTAssertEqual(core.switchCalls, ["libre", "libre"])
        XCTAssertFalse(bridge.session.enabledProviderIds.contains("libre"))
        XCTAssertFalse(bridge.session.hasConfiguredProvider)
    }

    func testResetThroughAdvancedTabThenEnablingSwitchesToTheProvider() async {
        let descriptor = makeDescriptor(
            id: "libre",
            settingsFields: [
                makeField(key: "enabled", label: "Enable LibreTranslate", type: .boolean)
            ]
        )
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providersJSON: "{\"libre\":{\"enabled\":true}}",
            activeId: "libre"
        )
        core.switchResponses = [
            "libre": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
        ]
        await bridge.session.bootstrap()
        XCTAssertEqual(core.switchCalls, ["libre"])
        let advanced = AdvancedSettingsViewModel(bridge: bridge)
        core.snapshotValue = makeSnapshot()
        await advanced.confirmReset()
        XCTAssertNil(bridge.session.activeProviderId)
        XCTAssertFalse(bridge.session.enabledProviderIds.contains("libre"))
        XCTAssertEqual(bridge.session.languages, [])
        XCTAssertEqual(core.switchCalls, ["libre"])
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        core.snapshotValue.providers = "{\"libre\":{\"enabled\":true}}"
        await viewModel.changeBoolean(
            providerId: "libre",
            field: descriptor.settingsFields[0],
            value: true
        )
        await bridge.session.pendingSettingsSwitch?.value
        XCTAssertEqual(core.switchCalls, ["libre", "libre"])
        XCTAssertEqual(bridge.session.activeProviderId, "libre")
        XCTAssertTrue(bridge.session.canTranslate)
    }

    func testSecretOfAnotherProviderNeverReAdoptsTheMainSelection() async {
        let (core, bridge) = makeProvidersSetup(
            descriptors: [
                makeDescriptor(id: "a", secretFields: [makeSecretField()]),
                makeDescriptor(id: "b"),
            ],
            providersJSON: "{\"a\":{\"enabled\":true},\"b\":{\"enabled\":true}}",
            activeId: "a"
        )
        core.switchResponses = [
            "a": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
            "b": makeSwitchResponse(languages: [makeLanguage(code: "es")]),
        ]
        await bridge.session.bootstrap()
        await bridge.session.switchProvider("b")
        bridge.session.secretSwitchQuietNanoseconds = 1_000_000
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        await viewModel.changeSecret(
            providerId: "a",
            field: makeSecretField(),
            text: "k"
        )
        await bridge.session.pendingSettingsSwitch?.value
        XCTAssertEqual(core.switchCalls, ["a", "b"])
        XCTAssertEqual(bridge.session.activeProviderId, "b")
        XCTAssertEqual(bridge.session.targetLanguage, "es")
    }

}
