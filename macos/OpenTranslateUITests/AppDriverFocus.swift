import Foundation
import XCTest

@MainActor
extension AppDriver {
    static let keyboardFocusedMarker = "Keyboard Focused"

    func hierarchySnapshot() -> String {
        app.debugDescription
    }

    func focusLines(in snapshot: String) -> [String] {
        snapshot
            .components(separatedBy: "\n")
            .filter { line in line.contains(Self.keyboardFocusedMarker) }
    }

    func snapshotHasFocusedMainWindow(_ snapshot: String) -> Bool {
        snapshotHasFocusedWindow(in: snapshot) { line in
            line.contains("identifier: 'main'") || line.contains("title: '\(mainWindowTitle)'")
        }
    }

    func snapshotHasFocusedWindow(in snapshot: String, matching: (String) -> Bool) -> Bool {
        let lines = snapshot.components(separatedBy: "\n")
        for index in lines.indices {
            let line = lines[index]
            guard isWindowLine(line), matching(line) else {
                continue
            }
            if line.contains(Self.keyboardFocusedMarker) || windowSubtreeHasFocus(lines, from: index) {
                return true
            }
        }
        return false
    }

    func snapshotFocusing(_ name: String, in snapshot: String) -> Bool {
        focusLines(in: snapshot).contains { line in
            line.contains("identifier: '\(name)'")
                || line.contains("label: '\(name)'")
                || line.contains("title: '\(name)'")
        }
    }

    func waitForElementFocus(_ target: StepTarget) -> Bool {
        waitUntil(RunTimeBudgets.keyboardFocus) {
            self.snapshotFocusing(target.name, in: self.hierarchySnapshot())
        }
    }

    func windowListSummary(_ snapshot: String) -> String {
        var entries: [String] = []
        let windowCount = min(app.windows.count, 8)
        for position in 0..<windowCount {
            let window = app.windows.element(boundBy: position)
            guard window.exists else {
                continue
            }
            let name = window.identifier.isEmpty ? window.title : window.identifier
            let key = !name.isEmpty && snapshotHasFocusedWindow(in: snapshot) { line in
                line.contains("'\(name)'")
            }
            entries.append("[\(name.isEmpty ? "window-\(position)" : name) key=\(key)]")
        }
        return entries.isEmpty ? "none" : entries.joined(separator: "")
    }

    private func isWindowLine(_ line: String) -> Bool {
        line.trimmingCharacters(in: .whitespaces).hasPrefix("Window")
    }

    private func windowSubtreeHasFocus(_ lines: [String], from index: Int) -> Bool {
        let windowIndent = leadingSpaceCount(lines[index])
        var offset = index + 1
        while offset < lines.count {
            let line = lines[offset]
            if isWindowLine(line) || leadingSpaceCount(line) <= windowIndent {
                return false
            }
            if line.contains(Self.keyboardFocusedMarker) {
                return true
            }
            offset += 1
        }
        return false
    }

    private func leadingSpaceCount(_ line: String) -> Int {
        line.prefix { character in character == " " }.count
    }
}
