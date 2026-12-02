import SwiftUI

struct DocumentsTranslateActionView: View {
    let canTranslate: Bool
    let translating: Bool
    let fileName: String
    let targetLabel: String?
    let blockedReason: String?
    let onTranslate: () -> Void

    var body: some View {
        VStack(spacing: 8) {
            Button(buttonLabel, action: onTranslate)
                .buttonStyle(.borderedProminent)
                .disabled(!canTranslate)
                .accessibilityLabel("Translate document")
                .accessibilityIdentifier("Translate document")
            if translating {
                ProgressView()
                    .progressViewStyle(.linear)
                    .frame(maxWidth: 320)
                    .accessibilityLabel("Translating document")
                    .accessibilityIdentifier("Translating document")
                Text(progressText)
                    .font(.caption)
                    .foregroundStyle(.secondary)
            } else if let blockedReason {
                Text(blockedReason)
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .accessibilityIdentifier("Translate blocked reason")
            }
        }
    }

    private var buttonLabel: String {
        if let targetLabel {
            return "Translate to \(targetLabel)"
        }
        return "Translate"
    }

    private var progressText: String {
        "Translating \(fileName) to \(targetLabel ?? "the target language")\u{2026}"
    }
}
