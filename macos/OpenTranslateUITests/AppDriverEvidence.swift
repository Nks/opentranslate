import Foundation
import XCTest

@MainActor
extension AppDriver {
    func captureEvidence(sensitive: Set<String>) -> String {
        let snapshot = redact(text: hierarchySnapshot(), sensitive: sensitive)
        let header = "evidence app=\(ScenarioGuard.appBundleID) "
            + "state=\(stateLabel(app.state)) sheets=\(app.sheets.count) "
            + "windows=\(windowListSummary(snapshot))"
        let focusedLines = focusLines(in: snapshot)
            .map { line in "focused: " + line.trimmingCharacters(in: .whitespaces) }
        return ([header] + focusedLines + [snapshot]).joined(separator: "\n")
    }

    func redact(text: String, sensitive: Set<String>) -> String {
        var redacted = text
        let literals = sensitive
            .filter { literal in literal.count >= 4 }
            .sorted { first, second in first.count > second.count }
        for literal in literals {
            let mark = Self.redactionMark(length: literal.count)
            redacted = redacted.replacingOccurrences(of: literal, with: mark)
        }
        return redacted
    }

    private static func redactionMark(length: Int) -> String {
        "[redacted len=\(length)]"
    }
}
