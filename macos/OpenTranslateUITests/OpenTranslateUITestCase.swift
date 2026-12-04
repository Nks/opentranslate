import Foundation
import XCTest

enum UITestSetupError: Error, CustomStringConvertible {
    case refused(String)
    case missingDataDirectory
    case missingFakeOrigin

    var description: String {
        switch self {
        case let .refused(reason):
            return reason
        case .missingDataDirectory:
            return "setup: the per-test temporary data directory was never created"
        case .missingFakeOrigin:
            return "setup: OPENTRANSLATE_FAKE_ORIGIN is missing from the test environment"
        }
    }
}

struct UIStepFailure: Error, LocalizedError, CustomStringConvertible {
    let message: String
    let file: StaticString
    let line: UInt

    init(message: String, file: StaticString = #filePath, line: UInt = #line) {
        self.message = message
        self.file = file
        self.line = line
    }

    var description: String {
        "\(message) (at \(file):\(line))"
    }

    var errorDescription: String? {
        description
    }
}

@MainActor
class OpenTranslateUITestCase: XCTestCase {
    static let mainWindowTitle = "OpenTranslate Desktop"

    static let stepTimeout: TimeInterval = 30
    static let launchTimeout: TimeInterval = 60

    static let boundedExecutionTimeAllowance: TimeInterval =
        2 * launchTimeout + 2 * stepTimeout

    static let refusalOutsideGitHubActions =
        "UI test refused: the macOS UI scenarios run only on a GitHub Actions "
        + "runner and never on this Mac; the test process does not have GITHUB_ACTIONS=true, "
        + "so running it here would launch and drive the app on the owner's machine"

    let app = XCUIApplication()
    var stepTimeout: TimeInterval {
        Self.stepTimeout
    }

    var launchTimeout: TimeInterval {
        Self.launchTimeout
    }

    private var dataDirectory: URL?
    private var fakeOrigin: String?

    override func setUp() async throws {
        try Self.refuseUnlessGitHubActionsRunner()
        continueAfterFailure = false
        executionTimeAllowance = Self.boundedExecutionTimeAllowance
        fakeOrigin = Self.configuredFakeOrigin()
        dataDirectory = try Self.makePrivateDataDirectory()
        if let fakeOrigin {
            try await FakeTranslationServer(origin: fakeOrigin).reset()
        }
    }

    override func tearDown() async throws {
        dismissOpenModalSurfaces()
        terminateApp()
        if let dataDirectory {
            if FileManager.default.fileExists(atPath: dataDirectory.path) {
                do {
                    try FileManager.default.removeItem(at: dataDirectory)
                } catch {
                    XCTFail("teardown: the temporary data directory was not removable")
                }
            }
            self.dataDirectory = nil
        }
    }

    func launchApp(file: StaticString = #filePath, line: UInt = #line) throws {
        guard let dataDirectory else {
            throw UITestSetupError.missingDataDirectory
        }
        let strayState = app.state
        guard strayState != .runningBackground, strayState != .runningForeground else {
            throw UITestSetupError.refused(
                "launch refused: another instance of the app under test is already running"
            )
        }
        app.launchArguments = [
            Self.lastPickedFolderArgument,
            dataDirectory.path,
        ]
        app.launchEnvironment = [
            "OPENTRANSLATE_DATA_DIR": dataDirectory.path,
            "NO_PROXY": "127.0.0.1,localhost",
            "no_proxy": "127.0.0.1,localhost",
            "http_proxy": "",
            "https_proxy": "",
            "ALL_PROXY": "",
        ]
        app.launch()
        guard mainWindow.waitForExistence(timeout: launchTimeout) else {
            throw UIStepFailure(
                message: "launch: the main window never appeared; "
                    + "state after waiting: \(elementState(mainWindow))",
                file: file,
                line: line
            )
        }
        app.activate()
        guard app.wait(for: .runningForeground, timeout: launchTimeout) else {
            throw UIStepFailure(
                message: "launch: the app never reached the foreground",
                file: file,
                line: line
            )
        }
    }

    func restartApp() throws {
        terminateApp()
        try launchApp()
    }

    func terminateApp() {
        if app.state == .runningBackground || app.state == .runningForeground {
            app.terminate()
        }
    }

    private func dismissOpenModalSurfaces() {
        guard app.state == .runningBackground || app.state == .runningForeground else {
            return
        }
        var dismissalTries = 0
        while anyModalSurfaceOpen(), dismissalTries < 4 {
            dismissalTries += 1
            app.typeKey(.escape, modifierFlags: [])
        }
    }

    private func anyModalSurfaceOpen() -> Bool {
        app.dialogs.firstMatch.exists
            || app.sheets.firstMatch.exists
            || app.alerts.firstMatch.exists
            || app.descendants(matching: .menu).firstMatch.exists
    }

    func seedSettings(_ seed: SettingsSeed) throws {
        guard let dataDirectory else {
            throw UITestSetupError.missingDataDirectory
        }
        let encoded = try JSONEncoder().encode(seed)
        try encoded.write(to: dataDirectory.appendingPathComponent("settings.json"))
    }

    var testDataDirectory: URL {
        get throws {
            guard let dataDirectory else {
                throw UITestSetupError.missingDataDirectory
            }
            return dataDirectory
        }
    }

    func fakeServer() throws -> FakeTranslationServer {
        guard let fakeOrigin else {
            throw UITestSetupError.missingFakeOrigin
        }
        return try FakeTranslationServer(origin: fakeOrigin)
    }

    func fakeOriginString() throws -> String {
        guard let fakeOrigin else {
            throw UITestSetupError.missingFakeOrigin
        }
        return fakeOrigin
    }

    var mainWindow: XCUIElement {
        app.windows[Self.mainWindowTitle]
    }

    var historyWindow: XCUIElement {
        app.windows["History"]
    }

    private static func refuseUnlessGitHubActionsRunner() throws {
        guard ProcessInfo.processInfo.environment["GITHUB_ACTIONS"] == "true" else {
            throw UITestSetupError.refused(refusalOutsideGitHubActions)
        }
    }

    private static func configuredFakeOrigin() -> String? {
        let raw = ProcessInfo.processInfo.environment["OPENTRANSLATE_FAKE_ORIGIN"]?
            .trimmingCharacters(in: .whitespacesAndNewlines)
        guard let raw, !raw.isEmpty else {
            return nil
        }
        return raw
    }

    private static func makePrivateDataDirectory() throws -> URL {
        let directory = FileManager.default.temporaryDirectory
            .appendingPathComponent("opentranslate-uitest-\(UUID().uuidString)")
        try FileManager.default.createDirectory(
            at: directory,
            withIntermediateDirectories: true,
            attributes: [.posixPermissions: 0o700]
        )
        return directory
    }
}
