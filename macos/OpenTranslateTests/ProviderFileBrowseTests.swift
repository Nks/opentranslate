import XCTest

@MainActor
final class ProviderFileBrowseTests: XCTestCase {
    private func makeGoogleSetup(
        pickerPath: String?
    ) async -> (FakeCore, SettingsDataBridge, ProvidersSettingsViewModel, ProviderSettingsField) {
        let descriptor = makeGoogleLikeDescriptor()
        let fileField = descriptor.settingsFields[2]
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providers: makeProvidersFile(
                google: makeGoogleSettings(authMode: .serviceAccount)
            ),
            pickerPath: pickerPath
        )
        await bridge.loadIfNeeded()
        return (core, bridge, ProvidersSettingsViewModel(bridge: bridge), fileField)
    }

    func testBrowseStoresAcceptedPathAfterCoreValidation() async {
        let (core, _, viewModel, fileField) = await makeGoogleSetup(pickerPath: "/tmp/key.json")
        core.pickFileResponder = { path, _ in
            .success(PickFileResponse(
                filePath: path,
                validation: PickFileValidation(ok: true, error: nil)
            ))
        }
        await viewModel.browse(providerId: "google", field: fileField)
        XCTAssertEqual(core.pickFileCalls, ["/tmp/key.json"])
        XCTAssertEqual(core.pickFileProfiles, [.googleServiceAccount])
        let values = core.settingsPatches.last?.providers["google"]?.values
        XCTAssertEqual(values?["credentialsJsonPath"], .text(text: "/tmp/key.json"))
    }

    func testRejectedFileShowsFieldErrorAndStoresNothing() async {
        let (core, _, viewModel, fileField) = await makeGoogleSetup(pickerPath: "/tmp/not-json.txt")
        core.pickFileResponder = { path, _ in
            .success(PickFileResponse(
                filePath: path,
                validation: PickFileValidation(ok: false, error: "File is not valid JSON.")
            ))
        }
        await viewModel.browse(providerId: "google", field: fileField)
        XCTAssertEqual(
            viewModel.fileError(providerId: "google", field: fileField),
            "File is not valid JSON."
        )
        XCTAssertEqual(core.settingsPatches.count, 0)
    }

    func testMissingValidationErrorFallsBackToGenericText() async {
        let (core, _, viewModel, fileField) = await makeGoogleSetup(pickerPath: "/tmp/broken.json")
        core.pickFileResponder = { path, _ in
            .success(PickFileResponse(
                filePath: path,
                validation: PickFileValidation(ok: false, error: nil)
            ))
        }
        await viewModel.browse(providerId: "google", field: fileField)
        XCTAssertEqual(
            viewModel.fileError(providerId: "google", field: fileField),
            "File validation failed."
        )
    }

    func testCancelledPanelChangesNothingAndCallsNoCore() async {
        let (core, _, viewModel, fileField) = await makeGoogleSetup(pickerPath: nil)
        await viewModel.browse(providerId: "google", field: fileField)
        XCTAssertEqual(core.pickFileCalls.count, 0)
        XCTAssertEqual(core.settingsPatches.count, 0)
        XCTAssertNil(viewModel.fileError(providerId: "google", field: fileField))
    }
}
