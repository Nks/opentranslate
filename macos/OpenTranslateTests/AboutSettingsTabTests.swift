import XCTest

@MainActor
final class AboutSettingsTabTests: XCTestCase {
    func testParityCopyIsKept() {
        XCTAssertEqual(AboutSettingsViewModel.appName, "OpenTranslate Desktop")
        XCTAssertEqual(
            AboutSettingsViewModel.summary,
            "MIT-licensed desktop translator with a two-pane workflow."
        )
    }

    func testLicenseIsALabelValueRow() {
        XCTAssertEqual(AboutSettingsViewModel.licenseLabel, "License")
        XCTAssertEqual(AboutSettingsViewModel.licenseValue, "MIT")
    }

    func testStackLineNamesTheNativeStack() {
        XCTAssertFalse(AboutSettingsViewModel.stack.contains("Electron"))
        XCTAssertFalse(AboutSettingsViewModel.stack.contains("Nuxt"))
        XCTAssertTrue(AboutSettingsViewModel.stack.contains("Rust"))
    }

    func testVersionRowCarriesTheGivenVersion() {
        XCTAssertEqual(AboutSettingsViewModel(version: "9.9.9").version, "9.9.9")
        XCTAssertEqual(AboutSettingsViewModel.versionLabel, "Version")
    }

    func testVersionRowDefaultsToTheCoreVersion() {
        XCTAssertEqual(AboutSettingsViewModel().version, appGetVersion())
        XCTAssertFalse(appGetVersion().isEmpty)
    }
}
