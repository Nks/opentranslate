import Foundation
import XCTest

enum ScenarioFailure: Error, CustomStringConvertible {
    case gap(String)
    case appFinding(String)

    var description: String {
        switch self {
        case .gap(let reason), .appFinding(let reason):
            return reason
        }
    }
}

struct RunTimeBudgets {
    static let step: TimeInterval = 15
    static let launch: TimeInterval = 60
    static let foreground: TimeInterval = 10
    static let keyboardFocus: TimeInterval = 2
    static let promptDismissal: TimeInterval = 5
    static let terminate: TimeInterval = 10
    static let pollInterval: TimeInterval = 0.25
    static let settle: TimeInterval = 0.3
}

@MainActor
final class AppDriver {
    let app = XCUIApplication(bundleIdentifier: ScenarioGuard.appBundleID)
    private var dataDirectory: URL?
    private var promptAppearancesDismissed = 0
    private(set) var mainWindowTitle = "OpenTranslate Desktop"

    static let promptTextPredicate = NSPredicate(
        format: "value CONTAINS[c] %@ OR label CONTAINS[c] %@",
        "accessibility permission", "accessibility permission"
    )
    static let promptDismissPredicate = NSPredicate(
        format: "label == %@ OR title == %@", "Later", "Later"
    )

    func useDataDirectory(_ url: URL, recreate: Bool) throws {
        if recreate, FileManager.default.fileExists(atPath: url.path) {
            try? FileManager.default.removeItem(at: url)
        }
        try FileManager.default.createDirectory(
            at: url,
            withIntermediateDirectories: true,
            attributes: [.posixPermissions: 0o700]
        )
        dataDirectory = url
        app.launchEnvironment = [
            "OPENTRANSLATE_DATA_DIR": url.path,
            "NO_PROXY": "127.0.0.1,localhost",
            "no_proxy": "127.0.0.1,localhost",
            "http_proxy": "",
            "https_proxy": "",
            "ALL_PROXY": "",
        ]
    }

    var settingsFileURL: URL? {
        dataDirectory?.appendingPathComponent("settings.json")
    }

    func launch() throws {
        guard dataDirectory != nil else {
            throw ScenarioFailure.appFinding("launch: no scenario data directory")
        }
        try ScenarioGuard.assertNoInstanceAlreadyRunning()
        if app.state != .runningBackground && app.state != .runningForeground {
            app.launch()
        }
        _ = waitUntil(RunTimeBudgets.launch) {
            self.app.windows.count > 0
        }
        guard app.windows.count > 0 else {
            throw ScenarioFailure.appFinding("launch: no window appeared before the launch timeout")
        }
        try makeReady()
    }

    func restart() throws {
        terminate()
        try launch()
    }

    func terminate() {
        guard app.state == .runningBackground || app.state == .runningForeground else {
            return
        }
        app.terminate()
        _ = waitUntil(RunTimeBudgets.terminate) {
            self.app.state == .notRunning || self.app.state == .unknown
        }
    }

    func makeReady() throws {
        app.activate()
        let deadline = Date().addingTimeInterval(RunTimeBudgets.foreground)
        while Date() < deadline {
            if promptSheet() != nil {
                try registerPromptAppearance()
            }
            if isReady() {
                return
            }
            Thread.sleep(forTimeInterval: RunTimeBudgets.pollInterval)
        }
        throw ScenarioFailure.appFinding("launch: app not ready \(readyContext())")
    }

    func registerPromptAppearance() throws {
        if promptAppearancesDismissed > 0 {
            throw ScenarioFailure.appFinding(
                "launch: accessibility prompt appeared again \(readyContext())"
            )
        }
        promptAppearancesDismissed += 1
        guard let sheet = promptSheet(),
              let laterButton = firstVisible(
                  sheet.buttons.matching(Self.promptDismissPredicate)
              )
        else {
            throw ScenarioFailure.appFinding(
                "launch: accessibility prompt sheet has no dismiss button \(readyContext())"
            )
        }
        laterButton.tap()
        let dismissed = waitUntil(RunTimeBudgets.promptDismissal) {
            self.app.sheets.count == 0
        }
        guard dismissed else {
            throw ScenarioFailure.appFinding(
                "launch: accessibility prompt did not dismiss \(readyContext())"
            )
        }
    }

    func isReady() -> Bool {
        let snapshot = hierarchySnapshot()
        return app.state == .runningForeground
            && app.sheets.count == 0
            && snapshotHasFocusedMainWindow(snapshot)
    }

    func requireForeground(context: String) throws {
        if app.state != .runningForeground {
            app.activate()
        }
        let reached = waitUntil(RunTimeBudgets.foreground) {
            self.app.state == .runningForeground
        }
        guard reached else {
            throw ScenarioFailure.appFinding("\(context): app not frontmost \(readyContext())")
        }
    }

    func promptSheet() -> XCUIElement? {
        let sheetCount = min(app.sheets.count, 4)
        for position in 0..<sheetCount {
            let sheet = app.sheets.element(boundBy: position)
            if sheet.staticTexts.matching(Self.promptTextPredicate).count > 0 {
                return sheet
            }
        }
        return nil
    }

    func stateLabel(_ state: XCUIApplication.State) -> String {
        switch state {
        case .notRunning:
            return "notRunning"
        case .runningBackground:
            return "runningBackground"
        case .runningForeground:
            return "runningForeground"
        default:
            return "unknown"
        }
    }

    func readyContext() -> String {
        let snapshot = hierarchySnapshot()
        return "state=\(stateLabel(app.state)) sheets=\(app.sheets.count) "
            + "focused-lines=\(focusLines(in: snapshot).count) "
            + "window-key=\(snapshotHasFocusedMainWindow(snapshot)) "
            + "windows=\(windowListSummary(snapshot))"
    }

    func waitUntil(_ timeout: TimeInterval, _ condition: () -> Bool) -> Bool {
        let deadline = Date().addingTimeInterval(timeout)
        while Date() < deadline {
            if condition() {
                return true
            }
            Thread.sleep(forTimeInterval: RunTimeBudgets.pollInterval)
        }
        return condition()
    }

    func savedSetting(key: String) -> String? {
        guard let url = settingsFileURL,
              let data = try? Data(contentsOf: url),
              let value = try? JSONValue.load(data: data) else {
            return nil
        }
        return value.dottedValue(segments: key.split(separator: ".").map(String.init))
    }
}
