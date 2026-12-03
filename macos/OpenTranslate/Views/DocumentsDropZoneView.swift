import SwiftUI

struct DocumentsDropZoneView: View {
    let disabled: Bool
    let fileName: String
    let onPick: () -> Void

    var body: some View {
        HStack(spacing: 12) {
            Image(systemName: fileName.isEmpty ? "arrow.down.doc" : "doc.text")
                .font(.title3)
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
                    .accessibilityValue(fileName)
                    .accessibilityIdentifier("Selected document")
            }
            Spacer(minLength: 8)
            Button(fileName.isEmpty ? "Choose file" : "Choose another file", action: onPick)
                .disabled(disabled)
                .accessibilityLabel("Choose file")
                .accessibilityIdentifier("Choose file")
        }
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
