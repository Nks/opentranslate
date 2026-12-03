import XCTest

final class SettingsAppPatchTests: XCTestCase {
    func testSelectionPatchCarriesClearValuesAndAutoMode() {
        let patch = AppSettingsPatch.selection(
            providerId: nil,
            source: .auto,
            target: nil
        )
        XCTAssertEqual(patch.activeProvider, ActiveProviderPatch(
            providerId: .clear,
            sourceSelection: .auto,
            targetLanguage: .clear
        ))
        XCTAssertEqual(patch.defaultTargetLanguage, .keep)
        XCTAssertNil(patch.theme)
        XCTAssertNil(patch.shortcuts)
    }

    func testSelectionPatchCarriesExplicitSelection() {
        let patch = AppSettingsPatch.selection(
            providerId: "libretranslate",
            source: .explicit(code: "fr"),
            target: "de"
        )
        XCTAssertEqual(patch.activeProvider, ActiveProviderPatch(
            providerId: .set(text: "libretranslate"),
            sourceSelection: .explicit(code: "fr"),
            targetLanguage: .set(text: "de")
        ))
        XCTAssertEqual(patch.defaultTargetLanguage, .keep)
    }

    func testTargetHistoryPatchCarriesFullList() {
        let patch = AppSettingsPatch.targetHistory(["es", "fr"])
        XCTAssertEqual(patch.targetHistory, ["es", "fr"])
        XCTAssertNil(patch.activeProvider)
        XCTAssertEqual(patch.defaultTargetLanguage, .keep)
    }

    func testEnabledProviderIdsReadsTrueFlagsOnly() {
        let enabled = makeProvidersFile(
            google: makeGoogleSettings(enabled: true),
            libretranslate: makeLibreSettings(enabled: false)
        ).enabledProviderIds()
        XCTAssertEqual(enabled, ["google"])
    }

    func testNoChangesPatchKeepsEveryFieldUntouched() {
        let patch = AppSettingsPatch.noChanges()
        XCTAssertEqual(patch.defaultTargetLanguage, .keep)
        XCTAssertNil(patch.launchAtStartup)
        XCTAssertNil(patch.theme)
        XCTAssertNil(patch.debounceMs)
        XCTAssertNil(patch.historyEnabled)
        XCTAssertNil(patch.historyRetentionMode)
        XCTAssertNil(patch.showTray)
        XCTAssertNil(patch.closeBehavior)
        XCTAssertNil(patch.shortcuts)
        XCTAssertNil(patch.advanced)
        XCTAssertNil(patch.activeProvider)
        XCTAssertNil(patch.targetHistory)
    }
}
