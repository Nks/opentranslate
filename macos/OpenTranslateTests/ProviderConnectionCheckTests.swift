import XCTest

@MainActor
final class ProviderConnectionCheckTests: XCTestCase {
    func testConnectionCheckOfInactiveProviderChangesNothingInTheMainWindow() async {
        let (core, bridge) = makeProvidersSetup(
            descriptors: [makeDescriptor(id: "a"), makeDescriptor(id: "b")],
            providersJSON: "{\"a\":{\"enabled\":true},\"b\":{\"enabled\":true}}",
            activeId: "a"
        )
        core.switchResponses = [
            "a": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
            "b": makeSwitchResponse(languages: [makeLanguage(code: "es")]),
        ]
        core.providerChecks.responses["b"] = makeProviderCheckResponse(languageCount: 5)
        await bridge.session.bootstrap()
        let main = MainViewModel(session: bridge.session)
        let switchCallsBefore = core.switchCalls
        let patchesBefore = core.settingsPatches.count
        let languagesBefore = bridge.session.languages
        let targetBefore = bridge.session.targetLanguage
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        await viewModel.testConnection(providerId: "b")
        XCTAssertEqual(viewModel.testResult("b"), "OK \u{2014} 5 languages loaded")
        XCTAssertTrue(viewModel.isTestResultGreen(providerId: "b"))
        XCTAssertEqual(core.providerChecks.calls, ["b"])
        XCTAssertEqual(core.switchCalls, switchCallsBefore)
        XCTAssertEqual(core.settingsPatches.count, patchesBefore)
        XCTAssertEqual(bridge.session.activeProviderId, "a")
        XCTAssertEqual(bridge.session.languages, languagesBefore)
        XCTAssertEqual(bridge.session.targetLanguage, targetBefore)
        XCTAssertNil(main.providerError)
        XCTAssertNil(main.appError)
    }
}
