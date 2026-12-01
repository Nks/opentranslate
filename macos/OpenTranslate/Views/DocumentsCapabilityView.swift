import SwiftUI

struct DocumentsCapabilityView: View {
    let checking: Bool
    let supported: Bool
    let message: String
    let formats: [String]

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 8) {
                if checking {
                    ProgressView()
                        .controlSize(.small)
                } else {
                    Image(systemName: supported ? "checkmark.circle" : "exclamationmark.triangle")
                        .foregroundStyle(supported ? Color.green : Color.orange)
                }
                Text(message)
                    .textSelection(.enabled)
            }
            if supported && !formats.isEmpty {
                HStack(spacing: 4) {
                    ForEach(formats, id: \.self) { format in
                        Text(format)
                            .font(.caption)
                            .padding(.horizontal, 6)
                            .padding(.vertical, 2)
                            .background(Color(nsColor: .quaternaryLabelColor))
                            .clipShape(Capsule())
                    }
                }
                .accessibilityElement(children: .contain)
                .accessibilityLabel("Supported formats")
                .accessibilityIdentifier("Supported formats")
            }
        }
        .padding(12)
        .frame(maxWidth: 560, alignment: .leading)
        .background(.regularMaterial)
        .clipShape(RoundedRectangle(cornerRadius: 8))
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Document capability")
        .accessibilityIdentifier("Document capability")
    }
}
