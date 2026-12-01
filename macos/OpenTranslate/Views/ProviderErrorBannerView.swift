import SwiftUI

struct ProviderErrorBannerView: View {
    let text: String?
    let onDismiss: () -> Void

    var body: some View {
        if let text {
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
                .accessibilityLabel("Dismiss error")
                .accessibilityIdentifier("Dismiss error")
            }
            .padding(12)
            .background(.regularMaterial)
        }
    }
}
