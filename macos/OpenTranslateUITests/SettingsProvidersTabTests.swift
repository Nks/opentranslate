import Foundation
import XCTest

@MainActor
final class SettingsProvidersTabTests: OpenTranslateUITestCase {
    private static let googleDescriptionText =
        "Official Google Cloud Translation API. Supports Basic (v2) and Advanced (v3) "
        + "editions; Advanced is required for document translation. Authentication is "
        + "either a service-account JSON key or a v2 API key."
    private static let libreDescriptionText =
        "Open-source translation API. Works with the public libretranslate.com endpoint, "
        + "a private deployment, or a local self-hosted instance."

    private func openProvidersTab() throws {
        try openSettings()
        try openSettingsTab("Providers")
    }

    func testProvidersTabListsBothDescriptorsWithTheirDescriptions() throws {
        try seedSettings(.noProviders())
        try launchApp()
        try openProvidersTab()
        let googleHeading = staticText(identifier: "google heading")
        try revealInSettings(googleHeading, "Google heading")
        XCTAssertEqual(googleHeading.label, "Google Cloud Translation")
        let libreHeading = staticText(identifier: "libretranslate heading")
        try revealInSettings(libreHeading, "LibreTranslate heading")
        XCTAssertEqual(libreHeading.label, "LibreTranslate")
        let googleDescription = staticText(identifier: "google description")
        try revealInSettings(googleDescription, "Google description")
        try waitForValue(
            Self.googleDescriptionText,
            on: googleDescription,
            "Google description text"
        )
        let libreDescription = staticText(identifier: "libretranslate description")
        try revealInSettings(libreDescription, "LibreTranslate description")
        try waitForValue(
            Self.libreDescriptionText,
            on: libreDescription,
            "LibreTranslate description text"
        )
    }

    func testGoogleAuthenticationMovingToApiKeyHidesServiceAccountFields() throws {
        try seedSettings(.noProviders())
        try launchApp()
        try openProvidersTab()
        try waitForValue(
            "Service account JSON",
            on: popupButton("google.authMode"),
            "Google authentication picker"
        )
        try waitForVisible(
            anyElement(identifier: "google.credentialsJsonPath"),
            "service-account credentials field"
        )
        try waitForVisible(anyElement(identifier: "google.edition"), "Google edition picker")
        try selectOption(
            "API key (Basic / v2 only)",
            in: "google.authMode",
            "Google authentication picker"
        )
        try waitSaved()
        try waitForHidden(
            anyElement(identifier: "google.credentialsJsonPath"),
            "credentials field after switching to API key"
        )
        try waitForHidden(
            anyElement(identifier: "google.edition"),
            "edition picker after switching to API key"
        )
    }

    func testGoogleLocationAppearsOnlyForTheAdvancedEdition() throws {
        try seedSettings(.noProviders())
        try launchApp()
        try openProvidersTab()
        try waitForHidden(anyElement(identifier: "google.location"), "location field on Basic")
        try selectOption(
            "Advanced (v3) \u{2014} required for documents",
            in: "google.edition",
            "Google edition picker"
        )
        try waitForVisible(anyElement(identifier: "google.location"), "location field on Advanced")
        try selectOption("Basic (v2)", in: "google.edition", "Google edition picker")
        try waitForHidden(
            anyElement(identifier: "google.location"),
            "location field after returning to Basic"
        )
    }

    func testTypedApiKeyIsStoredWriteOnlyAndReportedStoredOnNextFormMount() throws {
        try seedSettings(.noProviders())
        try launchApp()
        try openProvidersTab()
        try waitForHidden(anyElement(identifier: "google.stored"), "Stored badge before typing")
        try settingsEnterText(
            "AIzaTESTKEY",
            into: secureField("google.apiKey"),
            "Google API key field"
        )
        try closeSettings()
        try openSettings()
        try openSettingsTab("Providers")
        try waitForVisible(anyElement(identifier: "google.stored"), "Stored badge after remount")
        try waitForHidden(
            textElement(equalTo: "AIzaTESTKEY"),
            "typed key text never reappears on screen"
        )
    }

    func testTestConnectionOnHealthyFakeReportsTheLoadedLanguageCount() async throws {
        let server = try fakeServer()
        try await server.script(LibreTranslateFixtures.wideBaseRoutes)
        try seedSettings(.libreTranslateEnabled(endpoint: try fakeOriginString()))
        try launchApp()
        try openProvidersTab()
        try settingsClick(
            button("Test LibreTranslate connection"),
            "LibreTranslate test button"
        )
        let result = staticText(identifier: "libretranslate test result")
        try waitForVisible(result, "LibreTranslate test result")
        try waitForValue(
            "OK \u{2014} 5 languages loaded",
            on: result,
            "LibreTranslate test result text"
        )
    }

    func testTestConnectionOnKeyRejectingFakeShowsTheProviderLine() async throws {
        let server = try fakeServer()
        try await server.script([
            FakeTranslationServer.Route(
                match: "GET /languages",
                status: 401,
                headers: [:],
                body: .json(#"{"error":"Invalid API key"}"#)
            ),
            FakeTranslationServer.Route(
                match: "GET /frontend/settings",
                status: 401,
                headers: [:],
                body: .json(#"{"error":"Invalid API key"}"#)
            ),
        ])
        try seedSettings(.libreTranslateEnabled(endpoint: try fakeOriginString()))
        try launchApp()
        try openProvidersTab()
        try settingsClick(
            button("Test LibreTranslate connection"),
            "LibreTranslate test button"
        )
        let result = staticText(identifier: "libretranslate test result")
        try waitForVisible(result, "LibreTranslate rejection result")
        try waitForValue(
            "libretranslate: http 401 \u{2014} Invalid API key",
            on: result,
            "LibreTranslate rejection result text"
        )
    }

    func testEnablingLibreTranslateMakesTheTranslatorUsableOnTheNextMount() async throws {
        let server = try fakeServer()
        try await server.script(LibreTranslateFixtures.wideBaseRoutes)
        try seedSettings(.libreTranslateDisabled(endpoint: try fakeOriginString()))
        try launchApp()
        try waitForVisible(
            anyElement(identifier: "Configure a provider to start translating"),
            "empty provider state"
        )
        try openProvidersTab()
        try settingsClick(
            toggleElement("libretranslate.enabled"),
            "Enable LibreTranslate switch"
        )
        try waitSaved()
        try closeSettings()
        try waitForHidden(
            anyElement(identifier: "Configure a provider to start translating"),
            "empty provider state after enabling LibreTranslate"
        )
        try waitForVisible(textView("Source text"), "source pane")
        try waitForValue("LibreTranslate", on: providerControl(), "provider control")
    }

    func testNonHttpEndpointIsRefusedAndTheStoredUrlSurvivesRestart() async throws {
        let server = try fakeServer()
        try await server.script(LibreTranslateFixtures.wideBaseRoutes)
        let origin = try fakeOriginString()
        try seedSettings(.libreTranslateActive(
            endpoint: origin,
            providerId: "libretranslate",
            sourceSelection: .auto,
            targetLanguage: "ru"
        ))
        try launchApp()
        try openProvidersTab()
        try waitForValue(origin, on: textField("libretranslate.endpoint"), "endpoint field")
        try settingsEnterText(
            "ftp://nope.example",
            into: textField("libretranslate.endpoint"),
            "endpoint field"
        )
        try waitForVisible(
            saveMessageContaining("endpoint must use http or https"),
            "endpoint scheme rejection"
        )
        try waitForVisible(
            saveMessageContaining("Invalid settings patch for provider"),
            "provider patch rejection"
        )
        try restartApp()
        try openProvidersTab()
        try waitForValue(origin, on: textField("libretranslate.endpoint"), "endpoint field after restart")
    }
}
