import AppKit
import Observation
import SwiftUI

protocol TextCopying: Sendable {
    func copyText(_ text: String)
}

struct PasteboardTextCopier: TextCopying {
    func copyText(_ text: String) {
        let pasteboard = NSPasteboard.general
        pasteboard.clearContents()
        pasteboard.setString(text, forType: .string)
    }
}

private struct TextCopyingKey: EnvironmentKey {
    static let defaultValue: any TextCopying = PasteboardTextCopier()
}

extension EnvironmentValues {
    var textCopying: any TextCopying {
        get { self[TextCopyingKey.self] }
        set { self[TextCopyingKey.self] = newValue }
    }
}

@MainActor
@Observable
final class TextCopyModel {
    static let copiedDuration = Duration.seconds(2)

    private(set) var copied = false
    private(set) var resetTask: Task<Void, Never>?

    func copyText(
        _ text: String,
        using copier: any TextCopying,
        sleep: @escaping @Sendable (Duration) async throws -> Void = { duration in
            try await Task.sleep(for: duration)
        }
    ) {
        copier.copyText(text)
        copied = true
        resetTask?.cancel()
        resetTask = Task { [weak self] in
            try? await sleep(Self.copiedDuration)
            guard !Task.isCancelled else {
                return
            }
            self?.copied = false
        }
    }
}

struct TextCopyButton: View {
    let text: String
    let identifier: String
    var helpText: String?
    var copyTitle: String = "Copy"

    @State private var model = TextCopyModel()
    @Environment(\.textCopying) private var textCopying

    @ViewBuilder
    var body: some View {
        let button = Button {
            model.copyText(text, using: textCopying)
        } label: {
            Label(
                model.copied ? "Copied" : copyTitle,
                systemImage: model.copied ? "checkmark" : "doc.on.doc"
            )
        }
        .buttonStyle(.borderless)
        .accessibilityIdentifier(identifier)
        if let helpText {
            button.help(helpText)
        } else {
            button
        }
    }
}
