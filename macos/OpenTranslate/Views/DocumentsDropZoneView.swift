import SwiftUI

struct DocumentsDropZoneView: View {
    let disabled: Bool
    let fileName: String
    let onPick: () -> Void

    var body: some View {
        VStack(spacing: 12) {
            Image(systemName: "square.and.arrow.up")
                .font(.system(size: 28))
                .foregroundStyle(.secondary)
                .accessibilityHidden(true)
            if fileName.isEmpty {
                Text(hint)
                    .foregroundStyle(.secondary)
            } else {
                Text(fileName)
                    .fontWeight(.medium)
                    .textSelection(.enabled)
                    .accessibilityLabel("Selected document")
                    .accessibilityIdentifier("Selected document")
            }
            Button(fileName.isEmpty ? "Choose file" : "Choose another file", action: onPick)
                .disabled(disabled)
                .accessibilityLabel("Choose file")
                .accessibilityIdentifier("Choose file")
        }
        .padding(24)
        .frame(maxWidth: 560)
        .overlay(
            RoundedRectangle(cornerRadius: 12)
                .strokeBorder(
                    Color.secondary.opacity(0.4),
                    style: StrokeStyle(lineWidth: 2, dash: [6])
                )
        )
        .opacity(disabled ? 0.5 : 1)
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Document drop zone")
        .accessibilityIdentifier("Document drop zone")
        .accessibilityValue(disabled ? "disabled" : "enabled")
    }

    private var hint: String {
        disabled ? "Document translation is unavailable" : "Drop a document here"
    }
}
