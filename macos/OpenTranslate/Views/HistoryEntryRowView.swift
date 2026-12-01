import SwiftUI

struct HistoryEntryRowView: View {
    let entry: HistoryEntry
    let onReopen: (HistoryEntry) -> Void
    let onDelete: (String) -> Void

    var body: some View {
        HStack(alignment: .top, spacing: 12) {
            VStack(alignment: .leading, spacing: 4) {
                Text(metaLine)
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .textSelection(.enabled)
                Text(entry.sourceText)
                    .lineLimit(1)
                Text(entry.translatedText)
                    .lineLimit(1)
                    .foregroundStyle(.secondary)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            HStack(spacing: 4) {
                Button("Open") {
                    onReopen(entry)
                }
                .buttonStyle(.borderless)
                .accessibilityLabel("Reopen in editor")
                .accessibilityIdentifier("Reopen in editor")
                Button("Delete") {
                    onDelete(entry.id)
                }
                .buttonStyle(.borderless)
                .foregroundStyle(.red)
                .accessibilityLabel("Delete entry")
                .accessibilityIdentifier("Delete entry")
            }
        }
        .padding(10)
        .background(.regularMaterial)
        .clipShape(RoundedRectangle(cornerRadius: 8))
        .accessibilityElement(children: .contain)
    }

    private var metaLine: String {
        let arrow = "\u{2192}"
        let separator = "\u{00B7}"
        return """
        \(entry.sourceLanguageCode) \(arrow) \(entry.targetLanguageCode) \
        \(separator) \(entry.provider) \(separator) \(formattedDate(entry.createdAt))
        """
    }

    private func formattedDate(_ iso: String) -> String {
        let parser = ISO8601DateFormatter()
        parser.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        guard let date = parser.date(from: iso) else {
            return "Invalid Date"
        }
        return date.formatted(.dateTime)
    }
}
