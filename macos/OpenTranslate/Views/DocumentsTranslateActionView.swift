import SwiftUI

struct DocumentsTranslateActionView: View {
    let canTranslate: Bool
    let translating: Bool
    let buttonTitle: String
    let progressText: String
    let blockedReason: String?
    let onTranslate: () -> Void

    var body: some View {
        VStack(spacing: 8) {
            Button(buttonTitle, action: onTranslate)
                .buttonStyle(.borderedProminent)
                .disabled(!canTranslate)
                .help("Translate document")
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
}
