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
    static let pollInterval: TimeInterval = 0.25
    static let settle: TimeInterval = 0.5
}

@MainActor
final class AppDriver {
    let app = XCUIApplication(bundleIdentifier: ScenarioGuard.appBundleID)
    private var dataDirectory: URL?
    private(set) var mainWindowTitle = "OpenTranslate Desktop"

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
        _ = waitUntil(RunTimeBudgets.launch) {
            self.app.state == .notRunning || self.app.state == .unknown
        }
    }

    func typeText(into target: StepTarget, text: String) throws {
        let element = resolve(target)
        _ = waitUntil(RunTimeBudgets.step) { element.exists && element.isHittable }
        guard element.exists, element.isHittable else {
            throw ScenarioFailure.appFinding(
                "type: no hittable element \"\(target.name)\" name-length=\(target.name.count)"
            )
        }
        element.tap()
        app.typeKey(XCUIKeyboardKey(rawValue: "a"), modifierFlags: [.command])
        app.typeKey(XCUIKeyboardKey.delete, modifierFlags: [])
        if !text.isEmpty {
            element.typeText(text)
        }
    }

    func press(_ target: StepTarget) throws {
        let element = resolve(target)
        _ = waitUntil(RunTimeBudgets.step) { element.exists && element.isHittable && element.isEnabled }
        guard element.exists, element.isEnabled else {
            throw ScenarioFailure.appFinding(
                "press: element \"\(target.name)\" usable=false exists=\(element.exists) enabled=\(element.isEnabled)"
            )
        }
        element.tap()
        Thread.sleep(forTimeInterval: RunTimeBudgets.settle)
    }

    func selectOption(target: StepTarget, option: String) throws {
        let element = resolve(target)
        _ = waitUntil(RunTimeBudgets.step) { element.exists && element.isHittable }
        guard element.exists, element.isHittable else {
            throw ScenarioFailure.appFinding("select: control \"\(target.name)\" not hittable")
        }
        element.tap()
        Thread.sleep(forTimeInterval: RunTimeBudgets.settle)
        let optionElement = optionQuery(option: option)
        _ = waitUntil(RunTimeBudgets.step) {
            self.firstVisible(optionElement) != nil
        }
        guard let candidate = firstVisible(optionElement) else {
            throw ScenarioFailure.appFinding(
                "select: no visible option name-length=\(option.count) for \"\(target.name)\""
            )
        }
        candidate.tap()
        Thread.sleep(forTimeInterval: RunTimeBudgets.settle)
    }

    func pressKey(key: String, modifiers: [String]) throws {
        guard let keyboardKey = Self.keyboardKey(named: key) else {
            throw ScenarioFailure.gap("runner gap: key name length \(key.count) is not mapped")
        }
        var flags: XCUIElement.KeyModifierFlags = []
        for modifier in modifiers {
            switch modifier {
            case "CommandOrControl", "Command":
                flags.insert(.command)
            case "Shift":
                flags.insert(.shift)
            case "Option", "Alt":
                flags.insert(.option)
            case "Control":
                flags.insert(.control)
            default:
                throw ScenarioFailure.gap(
                    "runner gap: modifier \"\(modifier)\" is not mapped on macOS"
                )
            }
        }
        app.typeKey(keyboardKey, modifierFlags: flags)
        Thread.sleep(forTimeInterval: RunTimeBudgets.settle)
    }

    static func keyboardKey(named key: String) -> XCUIKeyboardKey? {
        switch key {
        case "Return", "Enter":
            return .return
        case "Tab":
            return .tab
        case "Escape", "Esc":
            return .escape
        case "Delete", "Backspace":
            return .delete
        case "Space":
            return .space
        case "ArrowUp":
            return .upArrow
        case "ArrowDown":
            return .downArrow
        case "ArrowLeft":
            return .leftArrow
        case "ArrowRight":
            return .rightArrow
        default:
            guard key.count == 1, let scalar = key.unicodeScalars.first else {
                return nil
            }
            return XCUIKeyboardKey(rawValue: String(scalar))
        }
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
