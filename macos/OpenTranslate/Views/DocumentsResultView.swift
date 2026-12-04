import SwiftUI

struct DocumentsResultView: View {
    let outputPath: String
    let onReveal: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("Translation saved")
                .fontWeight(.medium)
                .foregroundStyle(.green)
            Text(outputPath)
                .font(.system(.caption, design: .monospaced))
                .textSelection(.enabled)
                .frame(maxWidth: .infinity, alignment: .leading)
            HStack(spacing: 8) {
                Button("Show in folder", action: onReveal)
                    .accessibilityLabel("Show in folder")
                    .accessibilityIdentifier("Show in folder")
                TextCopyButton(
                    text: outputPath,
                    identifier: "Copy output path",
                    helpText: "Copy output path",
                    copyTitle: "Copy path"
                )
            }
        }
        .padding(.vertical, 4)
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Translated document")
        .accessibilityIdentifier("Translated document")
    }
}
