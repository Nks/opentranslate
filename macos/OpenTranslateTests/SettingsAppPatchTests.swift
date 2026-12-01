import XCTest

final class SettingsAppPatchTests: XCTestCase {
    func testActiveProviderJSONCarriesNullsAndAutoMode() {
        let json = SettingsAppPatch.activeProviderJSON(
            providerId: nil,
            source: .auto,
            target: nil
        )
        let decoded = SettingsAppPatch.decodedObject(from: json)
        let selection = decoded?["activeProvider"] as? [String: Any]
        XCTAssertTrue(selection?["providerId"] is NSNull)
        XCTAssertTrue(selection?["targetLanguage"] is NSNull)
        let sourceSelection = selection?["sourceSelection"] as? [String: Any]
        XCTAssertEqual(sourceSelection?["mode"] as? String, "auto")
        XCTAssertNil(sourceSelection?["code"])
    }

    func testActiveProviderJSONCarriesExplicitSelection() {
        let json = SettingsAppPatch.activeProviderJSON(
            providerId: "libretranslate",
            source: .explicit(code: "fr"),
            target: "de"
        )
        let decoded = SettingsAppPatch.decodedObject(from: json)
        let selection = decoded?["activeProvider"] as? [String: Any]
        XCTAssertEqual(selection?["providerId"] as? String, "libretranslate")
        let sourceSelection = selection?["sourceSelection"] as? [String: Any]
        XCTAssertEqual(sourceSelection?["mode"] as? String, "explicit")
        XCTAssertEqual(sourceSelection?["code"] as? String, "fr")
        XCTAssertEqual(selection?["targetLanguage"] as? String, "de")
    }

    func testTargetHistoryJSONCarriesFullList() {
        let json = SettingsAppPatch.targetHistoryJSON(["es", "fr"])
        let decoded = SettingsAppPatch.decodedObject(from: json)
        XCTAssertEqual(decoded?["targetHistory"] as? [String], ["es", "fr"])
    }

    func testEnabledProviderIdsReadsTrueFlagsOnly() {
        let enabled = SettingsAppPatch.enabledProviderIds(
            fromProvidersJSON: """
            {"google":{"enabled":true},"libretranslate":{"enabled":false},\
            "other":{"enabled":"yes"},"broken":{"endpoint":"x"}}
            """
        )
        XCTAssertEqual(enabled, ["google"])
    }

    func testEnabledProviderIdsTolerateGarbage() {
        XCTAssertEqual(SettingsAppPatch.enabledProviderIds(fromProvidersJSON: "not json"), [])
        XCTAssertEqual(SettingsAppPatch.enabledProviderIds(fromProvidersJSON: "[]"), [])
    }
}
