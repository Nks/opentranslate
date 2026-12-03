import Foundation
import XCTest

@MainActor
extension AppDriver {
    func typeQueries(for role: String) -> [XCUIElement.ElementType] {
        switch role {
        case "button", "selector":
            return [.button]
        case "textbox":
            return [.textField, .textView, .searchField]
        case "text", "heading":
            return [.staticText, .other]
        case "popup":
            return [.popUpButton, .menuButton]
        default:
            return [.any]
        }
    }

    func identifierQueries(_ target: StepTarget) -> [XCUIElementQuery] {
        typeQueries(for: target.role).map { roleType in
            app.descendants(matching: roleType).matching(identifier: target.name)
        }
    }

    func optionQuery(option: String) -> XCUIElementQuery {
        app.descendants(matching: .any).matching(
            NSPredicate(format: "label == %@ OR title == %@", option, option)
        )
    }

    func firstUsable(_ query: XCUIElementQuery, limit: Int = 8) -> XCUIElement? {
        let count = query.count
        var fallback: XCUIElement?
        for position in 0..<min(count, limit) {
            let candidate = query.element(boundBy: position)
            if candidate.exists && candidate.isHittable {
                return candidate
            }
            if fallback == nil, candidate.exists {
                fallback = candidate
            }
        }
        return fallback
    }

    func resolve(_ target: StepTarget) -> XCUIElement {
        if target.role == "option" || target.role == "menu item" {
            return firstUsable(optionQuery(option: target.name))
                ?? optionQuery(option: target.name).firstMatch
        }
        for query in identifierQueries(target) {
            if let usable = firstUsable(query) {
                return usable
            }
        }
        return identifierQueries(target).first?.firstMatch ?? app.firstMatch
    }

    func texts(of element: XCUIElement) -> [String] {
        var texts: [String] = []
        if element.exists {
            texts.append(element.label)
            texts.append(element.title)
            texts.append(element.value as? String ?? "")
            texts.append(element.placeholderValue ?? "")
            let childCount = element.staticTexts.count
            for position in 0..<min(childCount, 8) {
                let child = element.staticTexts.element(boundBy: position)
                if child.exists {
                    texts.append(child.label)
                    texts.append(child.value as? String ?? "")
                }
            }
        }
        return texts.map { text in text.trimmingCharacters(in: .whitespacesAndNewlines) }
    }

    func value(of element: XCUIElement) -> String? {
        guard element.exists else {
            return nil
        }
        return element.value as? String
    }

    func elementTextMatches(target: StepTarget, expected: String, exact: Bool) -> Bool {
        let element = resolve(target)
        if exact {
            return ExpectValueRule.matched(
                expected: expected,
                exists: element.exists,
                channels: texts(of: element),
                value: value(of: element)
            )
        }
        let read = texts(of: element)
        return element.exists && element.isHittable
            && read.contains { text in text.contains(expected) }
    }

    func firstVisible(_ query: XCUIElementQuery, limit: Int = 30) -> XCUIElement? {
        let count = query.count
        for position in 0..<min(count, limit) {
            let candidate = query.element(boundBy: position)
            if candidate.exists && candidate.isHittable {
                return candidate
            }
        }
        return nil
    }

    func anyTextContains(_ expected: String) -> Bool {
        let stringPredicate = NSPredicate(
            format: "label CONTAINS %@ OR title CONTAINS %@ OR placeholderValue CONTAINS %@",
            expected, expected, expected
        )
        let queriedCollections = [
            app.staticTexts,
            app.buttons,
            app.textFields,
            app.searchFields,
        ]
        for query in queriedCollections {
            if firstVisible(query.matching(stringPredicate)) != nil {
                return true
            }
        }
        let scannedCollections = [app.staticTexts, app.textFields, app.searchFields]
        for query in scannedCollections {
            let scanLimit = min(query.count, 200)
            for position in 0..<scanLimit {
                let candidate = query.element(boundBy: position)
                guard candidate.exists, candidate.isHittable else {
                    continue
                }
                if let value = candidate.value as? String, value.contains(expected) {
                    return true
                }
            }
        }
        return false
    }

    func elementIsVisible(_ target: StepTarget) -> Bool {
        let element = resolve(target)
        return element.exists && element.isHittable
    }

    func elementExists(_ target: StepTarget) -> Bool {
        if target.role == "option" || target.role == "menu item" {
            return optionQuery(option: target.name).count > 0
        }
        return identifierQueries(target).contains { query in query.count > 0 }
    }
}
