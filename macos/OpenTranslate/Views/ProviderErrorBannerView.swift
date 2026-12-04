import SwiftUI

struct ProviderErrorBannerView: View {
    let text: String?
    let detail: String?
    let dismissName: String
    let detailName: String
    let onDismiss: () -> Void

    @State private var detailsExpanded = false

    var body: some View {
        if let text {
            VStack(alignment: .leading, spacing: 8) {
                HStack(alignment: .top, spacing: 8) {
                    Image(systemName: "exclamationmark.triangle")
                        .foregroundStyle(.red)
                    Text(text)
                        .font(.system(.caption, design: .monospaced))
                        .textSelection(.enabled)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    Button("Dismiss") {
                        onDismiss()
                    }
                    .buttonStyle(.borderless)
                    .accessibilityLabel(dismissName)
                    .accessibilityIdentifier(dismissName)
                }
                if let detail {
                    DisclosureGroup("Details", isExpanded: $detailsExpanded) {
                        VStack(alignment: .leading, spacing: 8) {
                            Text(detail)
                                .font(.system(.caption, design: .monospaced))
                                .textSelection(.enabled)
                                .frame(maxWidth: .infinity, alignment: .leading)
                                .accessibilityLabel("\(detailName) detail")
                                .accessibilityValue(detail)
                                .accessibilityIdentifier("\(detailName) detail")
                            HStack {
                                Spacer()
                                TextCopyButton(
                                    text: detail,
                                    identifier: "Copy \(detailName) detail",
                                    helpText: "Copy \(detailName) detail"
                                )
                            }
                        }
                        .padding(.top, 4)
                    }
                    .font(.caption)
                    .accessibilityIdentifier("\(detailName) details")
                }
            }
            .padding(12)
            .background(.regularMaterial)
        }
    }
}
