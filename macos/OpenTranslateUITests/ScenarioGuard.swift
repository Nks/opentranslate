import Foundation
import XCTest

enum ScenarioGuard {
    static let appBundleID = "com.opentranslate.desktop.uitest"

    static let refusalOutsideGitHubActions =
        "scenario runner refused: the macOS UI scenarios run only on a GitHub Actions "
        + "runner and never on this Mac; the test process does not have GITHUB_ACTIONS=true, "
        + "so running it here would launch and drive the app on the owner's machine"

    static func assertAllowedToRun() throws {
        if ProcessInfo.processInfo.environment["GITHUB_ACTIONS"] != "true" {
            throw ScenarioFailure.gap(refusalOutsideGitHubActions)
        }
    }

    @MainActor
    static func assertNoInstanceAlreadyRunning() throws {
        let stray = XCUIApplication(bundleIdentifier: appBundleID)
        let state = stray.state
        if state == .runningBackground || state == .runningForeground {
            throw ScenarioFailure.gap(
                "scenario runner refused: another instance of \(appBundleID) is already running"
            )
        }
    }
}
