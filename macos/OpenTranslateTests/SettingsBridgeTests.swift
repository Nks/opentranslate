import XCTest

@MainActor
final class SettingsBridgeTests: XCTestCase {
    private func makeBridge(
        core: FakeCore = FakeCore()
    ) -> SettingsDataBridge {
        SettingsDataBridge(
            core: core,
            picker: StubPicker(path: nil),
            session: ProviderSessionModel(core: core)
        )
    }

    func testLoadFillsDescriptorsSlicesAndProbesSecrets() async {
        let core = FakeCore()
        core.descriptorsValue = [
            makeDescriptor(
                id: "libre",
                secretFields: [makeSecretField()]
            ),
        ]
        core.snapshotValue.providers =
            "{\"libre\":{\"enabled\":true,\"endpoint\":\"http://localhost:5000\"}}"
        core.secretPresenceOverrides = ["libre": true]
        let bridge = makeBridge(core: core)
        await bridge.loadIfNeeded()
        XCTAssertEqual(bridge.descriptors.count, 1)
        XCTAssertTrue(bridge.app.historyEnabled)
        XCTAssertEqual(
            bridge.providerSlices["libre"]?["endpoint"] as? String,
            "http://localhost:5000"
        )
        XCTAssertEqual(core.secretsTestCalls, ["libre"])
        XCTAssertEqual(bridge.secretPresence["libre"], true)
    }

    func testSecretProbeFailureIsSwallowed() async {
        let core = FakeCore()
        core.descriptorsValue = [makeDescriptor(id: "libre", secretFields: [makeSecretField()])]
        core.secretsTestError = makeCoreError(message: "secrets file unreadable")
        let bridge = makeBridge(core: core)
        await bridge.loadIfNeeded()
        XCTAssertEqual(bridge.toasts.count, 0)
        XCTAssertEqual(bridge.secretPresence["libre"], nil)
    }

    func testSettingsLoadFailureSurfacesToast() async {
        let core = FakeCore()
        core.settingsGetError = makeCoreError(message: "settings read failed")
        let bridge = makeBridge(core: core)
        await bridge.loadIfNeeded()
        XCTAssertEqual(bridge.toasts.count, 1)
        XCTAssertEqual(bridge.toasts.first?.title, "Error")
    }

    func testMarkStaleReloadsOnNextAppear() async {
        let core = FakeCore()
        let bridge = makeBridge(core: core)
        await bridge.loadIfNeeded()
        await bridge.loadIfNeeded()
        XCTAssertEqual(core.settingsGetCalls, 1)
        bridge.markStale()
        await bridge.loadIfNeeded()
        XCTAssertEqual(core.settingsGetCalls, 2)
    }

    func testSaveMessageShowsSavedThenClears() async {
        let bridge = makeBridge()
        await bridge.saveAppSlice()
        XCTAssertEqual(bridge.saveMessage, "Saved")
        try? await Task.sleep(nanoseconds: 2_300_000_000)
        XCTAssertNil(bridge.saveMessage)
    }

    func testValidationErrorIsShownVerbatimWithNoToast() async {
        let core = FakeCore()
        core.settingsUpdateError = CoreError.Unknown(ErrorParts(
            name: "AppError",
            message:
                "Invalid settings update at app.debounceMs: Expected type `integer`. Received type `float`.",
            appText: "Invalid settings update at app.debounceMs: ",
            detail: "Expected type `integer`. Received type `float`."
        ))
        let bridge = makeBridge(core: core)
        await bridge.saveAppSlice()
        XCTAssertEqual(
            bridge.saveMessage,
            "Error: Invalid settings update at app.debounceMs: "
                + "Expected type `integer`. Received type `float`."
        )
        XCTAssertEqual(bridge.toasts.count, 0)
        XCTAssertFalse(bridge.isReadOnly)
    }

    func testRefusedSaveShowsCoreNoteAndSuccessClearsIt() async {
        let core = FakeCore()
        core.settingsUpdateError = makeBlockError(unreadable: true)
        let bridge = makeBridge(core: core)
        await bridge.saveAppSlice()
        XCTAssertTrue(bridge.isReadOnly)
        XCTAssertEqual(
            bridge.readOnlyNote,
            "Settings can't be saved: the settings file could not be read. "
                + "/data/settings.json: PermissionDenied"
        )
        core.settingsUpdateError = nil
        await bridge.saveAppSlice()
        XCTAssertNil(bridge.readOnlyNote)
        XCTAssertFalse(bridge.isReadOnly)
        XCTAssertEqual(bridge.saveMessage, "Saved")
        XCTAssertEqual(core.settingsPatches.count, 2)
    }

    func testNewerVersionBlockShowsNoteWithoutBlockingNextSave() async {
        let core = FakeCore()
        core.settingsUpdateError = makeBlockError(unreadable: false)
        let bridge = makeBridge(core: core)
        await bridge.saveAppSlice()
        XCTAssertTrue(bridge.isReadOnly)
        XCTAssertTrue(
            bridge.readOnlyNote?
                .hasPrefix(
                    "Settings can't be saved: they were written by a newer version of OpenTranslate."
                ) ?? false
        )
        core.settingsUpdateError = nil
        await bridge.saveAppSlice()
        XCTAssertNil(bridge.readOnlyNote)
        XCTAssertEqual(core.settingsPatches.count, 2)
    }

    func testSavePostsSettingsChangedNotification() async {
        let bridge = makeBridge()
        let counter = NotificationCenterCounter()
        let token = NotificationCenter.default.addObserver(
            forName: .opentranslateSettingsChanged,
            object: nil,
            queue: nil
        ) { _ in
            counter.bump()
        }
        await bridge.saveAppSlice(postsChange: true)
        XCTAssertEqual(counter.count, 1)
        NotificationCenter.default.removeObserver(token)
    }

    func testSaveWithoutPostsChangeDoesNotPost() async {
        let bridge = makeBridge()
        let counter = NotificationCenterCounter()
        let token = NotificationCenter.default.addObserver(
            forName: .opentranslateSettingsChanged,
            object: nil,
            queue: nil
        ) { _ in
            counter.bump()
        }
        await bridge.saveAppSlice()
        XCTAssertEqual(counter.count, 0)
        NotificationCenter.default.removeObserver(token)
    }

    func testAppSliceCarriesEveryKnownKeyPlusUnknown() {
        var app = SettingsSliceJSON.defaultAppSettings()
        app.activeProvider = makeSelection(providerId: "libre", target: "es")
        app.targetHistory = ["es", "fr"]
        app.unknown = "{\"telemetryOptOut\":false}"
        let json = SettingsSliceJSON.appSliceJSON(app)
        let decoded = SettingsSliceJSON.decodedObject(from: json)
        XCTAssertEqual(decoded?["theme"] as? String, "system")
        XCTAssertEqual(decoded?["debounceMs"] as? Double, 350)
        XCTAssertEqual(decoded?["historyEnabled"] as? Bool, true)
        XCTAssertEqual(decoded?["historyRetentionMode"] as? String, "forever")
        XCTAssertEqual(decoded?["launchAtStartup"] as? Bool, false)
        XCTAssertEqual(decoded?["showTray"] as? Bool, true)
        XCTAssertEqual(decoded?["closeBehavior"] as? String, "ask")
        XCTAssertTrue(decoded?["defaultTargetLanguage"] is NSNull)
        XCTAssertEqual(decoded?["telemetryOptOut"] as? Bool, false)
        let selection = decoded?["activeProvider"] as? [String: Any]
        XCTAssertEqual(selection?["providerId"] as? String, "libre")
        XCTAssertEqual(selection?["targetLanguage"] as? String, "es")
        let shortcuts = decoded?["shortcuts"] as? [String: Any]
        XCTAssertEqual(shortcuts?["quickTranslate"] as? String, "CommandOrControl+C+C")
    }

}

struct StubPicker: CredentialsFilePicking {
    let path: String?

    @MainActor
    func pickJSONPath() -> String? {
        path
    }
}

final class NotificationCenterCounter: @unchecked Sendable {
    private let lock = NSLock()
    private var storage = 0

    func bump() {
        lock.lock()
        storage += 1
        lock.unlock()
    }

    var count: Int {
        lock.lock()
        defer {
            lock.unlock()
        }
        return storage
    }
}
