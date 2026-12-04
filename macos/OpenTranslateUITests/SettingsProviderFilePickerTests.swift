import Foundation
import XCTest

@MainActor
final class SettingsProviderFilePickerTests: OpenTranslateUITestCase {
    private var credentialsField: XCUIElement {
        textField("google.credentialsJsonPath")
    }

    private func openCredentialsRow() throws {
        try seedSettings(.noProviders())
        try launchApp()
        try openSettings()
        try openSettingsTab("Providers")
        try waitForEmptyValue(on: credentialsField, "credentials path field")
    }

    func testBrowsingToANonJsonFileShowsTheValidatorLineAndStoresNoPath() throws {
        try openCredentialsRow()
        try pickFixtureThroughOpenPanel(
            named: "credentials-not-json.json",
            contents: "{ not valid json"
        )
        try waitForVisible(
            textElement(equalTo: "File is not valid JSON."),
            "invalid JSON validator line"
        )
        try waitForEmptyValue(on: credentialsField, "credentials path field after rejection")
    }

    func testServiceAccountFileMissingOneRequiredKeyReportsTheSingularForm() throws {
        try openCredentialsRow()
        try pickFixtureThroughOpenPanel(
            named: "credentials-missing-one-key.json",
            contents: """
            {"client_email":"tester@example.com","private_key":"test-private-key"}
            """
        )
        try waitForVisible(
            textElement(equalTo: "Missing required key: project_id."),
            "singular missing-key validator line"
        )
        try waitForEmptyValue(on: credentialsField, "credentials path field after rejection")
    }

    func testServiceAccountFileMissingTwoKeysListsThemInRequiredKeyOrder() throws {
        try openCredentialsRow()
        try pickFixtureThroughOpenPanel(
            named: "credentials-missing-two-keys.json",
            contents: #"{"client_email":"tester@example.com"}"#
        )
        try waitForVisible(
            textElement(equalTo: "Missing required keys: private_key, project_id."),
            "plural missing-keys validator line"
        )
        try waitForEmptyValue(on: credentialsField, "credentials path field after rejection")
    }
}
