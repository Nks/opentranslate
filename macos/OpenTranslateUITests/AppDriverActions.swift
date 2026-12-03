import Foundation
import XCTest

@MainActor
extension AppDriver {
    func typeText(into target: StepTarget, text: String) throws {
        try requireForeground(context: "type")
        let element = resolve(target)
        _ = waitUntil(RunTimeBudgets.step) { element.exists && element.isHittable }
        guard element.exists, element.isHittable else {
            throw ScenarioFailure.appFinding(
                "type: no hittable element \"\(target.name)\" "
                    + "name-length=\(target.name.count) \(readyContext())"
            )
        }
        element.tap()
        let focused = waitForElementFocus(target)
        guard focused else {
            throw ScenarioFailure.appFinding(
                "type: keyboard focus never reached \"\(target.name)\" \(readyContext())"
            )
        }
        app.typeKey(XCUIKeyboardKey(rawValue: "a"), modifierFlags: [.command])
        app.typeKey(XCUIKeyboardKey.delete, modifierFlags: [])
        if !text.isEmpty {
            element.typeText(text)
        }
    }

    func press(_ target: StepTarget) throws {
        try requireForeground(context: "press")
        let element = resolve(target)
        _ = waitUntil(RunTimeBudgets.step) {
            element.exists && element.isHittable && element.isEnabled
        }
        let existsRead = element.exists
        let enabledRead = existsRead ? element.isEnabled : false
        guard existsRead, enabledRead else {
            throw ScenarioFailure.appFinding(
                "press: element \"\(target.name)\" usable=false exists=\(existsRead) "
                    + "enabled=\(enabledRead) \(readyContext())"
            )
        }
        element.tap()
        Thread.sleep(forTimeInterval: RunTimeBudgets.settle)
    }

    func selectOption(target: StepTarget, option: String) throws {
        try requireForeground(context: "select")
        let element = resolve(target)
        _ = waitUntil(RunTimeBudgets.step) { element.exists && element.isHittable }
        guard element.exists, element.isHittable else {
            throw ScenarioFailure.appFinding(
                "select: control \"\(target.name)\" not hittable "
                    + "exists=\(element.exists) \(readyContext())"
            )
        }
        element.tap()
        let optionElement = optionQuery(option: option)
        let opened = waitUntil(RunTimeBudgets.step) {
            self.firstVisible(optionElement) != nil
        }
        guard opened, let candidate = firstVisible(optionElement) else {
            throw ScenarioFailure.appFinding(
                "select: no visible option name-length=\(option.count) "
                    + "for \"\(target.name)\" \(readyContext())"
            )
        }
        candidate.tap()
        Thread.sleep(forTimeInterval: RunTimeBudgets.settle)
    }

    func pressKey(key: String, modifiers: [String]) throws {
        try requireForeground(context: "press-key")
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

}
