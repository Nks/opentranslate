import XCTest

@MainActor
final class ProviderConnectionCheckTests: XCTestCase {
    func testConnectionCheckOfInactiveProviderChangesNothingInTheMainWindow() async {
        let (core, bridge) = makeProvidersSetup(
            descriptors: [makeDescriptor(id: "google"), makeDescriptor(id: "libretranslate")],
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
        core.providerChecks.responses["libretranslate"] = makeProviderCheckResponse(
            languageCount: 5
        )
        await bridge.session.bootstrap()
        let main = MainViewModel(session: bridge.session)
        let switchCallsBefore = core.switchCalls
        let patchesBefore = core.settingsPatches.count
        let languagesBefore = bridge.session.languages
        let targetBefore = bridge.session.targetLanguage
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        await viewModel.testConnection(providerId: "libretranslate")
        XCTAssertEqual(viewModel.testResult("libretranslate"), "OK \u{2014} 5 languages loaded")
        XCTAssertTrue(viewModel.isTestResultGreen(providerId: "libretranslate"))
        XCTAssertEqual(core.providerChecks.calls, ["libretranslate"])
        XCTAssertEqual(core.switchCalls, switchCallsBefore)
        XCTAssertEqual(core.settingsPatches.count, patchesBefore)
        XCTAssertEqual(bridge.session.activeProviderId, "google")
        XCTAssertEqual(bridge.session.languages, languagesBefore)
        XCTAssertEqual(bridge.session.targetLanguage, targetBefore)
        XCTAssertNil(main.providerError)
        XCTAssertNil(main.appError)
    }
}
