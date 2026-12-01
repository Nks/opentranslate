import AppKit
import SwiftUI

struct TextCopyButton: View {
    let text: String
    let accessibilityLabel: String
    var copiedAccessibilityLabel: String?
    var copyTitle: String = "Copy"

    @State private var copied = false

    var body: some View {
        Button {
            copyToPasteboard()
            copied = true
            Task {
                try? await Task.sleep(for: .milliseconds(2000))
                copied = false
            }
        } label: {
            Label(
                copied ? "Copied" : copyTitle,
                systemImage: copied ? "checkmark" : "doc.on.doc"
            )
        }
        .buttonStyle(.borderless)
        .accessibilityLabel(copiedLabel)
        .accessibilityIdentifier(accessibilityLabel)
    }

    private var copiedLabel: String {
        if copied, let copiedAccessibilityLabel {
            return copiedAccessibilityLabel
        }
        return accessibilityLabel
    }

    private func copyToPasteboard() {
        let pasteboard = NSPasteboard.general
        pasteboard.clearContents()
        pasteboard.setString(text, forType: .string)
    }
}
