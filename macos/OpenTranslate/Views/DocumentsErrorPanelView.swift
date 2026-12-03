import SwiftUI

struct DocumentsErrorPanelView: View {
    let error: FormattedError
    let onDismiss: () -> Void

    @State private var detailsOpen = false

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(alignment: .top, spacing: 8) {
                Image(systemName: "xmark.octagon")
                    .foregroundStyle(.red)
                VStack(alignment: .leading, spacing: 4) {
                    Text(error.short)
                        .fontWeight(.medium)
                        .foregroundStyle(.red)
                    Text(errorCategoryLabel(categoryId: error.category))
                        .font(.caption)
                        .foregroundStyle(.secondary)
                        .accessibilityLabel("Error category")
                        .accessibilityValue(errorCategoryLabel(categoryId: error.category))
                        .accessibilityIdentifier("Error category")
                }
                Spacer()
                Button {
                    onDismiss()
                } label: {
                    Image(systemName: "xmark")
                }
                .buttonStyle(.borderless)
                .accessibilityLabel("Dismiss error")
                .accessibilityIdentifier("Dismiss error")
            }
            DisclosureGroup(isExpanded: $detailsOpen) {
                VStack(alignment: .leading, spacing: 8) {
                    ScrollView {
                        Text(error.detail)
                            .font(.system(.caption, design: .monospaced))
                            .foregroundStyle(.red)
                            .textSelection(.enabled)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .accessibilityLabel("Full error detail")
                            .accessibilityValue(error.detail)
                            .accessibilityIdentifier("Full error detail")
                    }
                    .frame(maxHeight: 160)
                    HStack {
                        Spacer()
                        TextCopyButton(
                            text: error.detail,
                            accessibilityLabel: "Copy error details"
                        )
                    }
                }
            } label: {
                Text(detailsOpen ? "Hide details" : "Show details")
                    .accessibilityIdentifier(
                        detailsOpen ? "Hide error details" : "Show error details"
                    )
            }
        }
        .padding(.vertical, 4)
        .accessibilityElement(children: .contain)
    }
}
