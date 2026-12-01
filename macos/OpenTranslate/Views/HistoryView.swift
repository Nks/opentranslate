import AppKit
import SwiftUI

struct HistoryView: View {
    let viewModel: HistoryViewModel

    @Environment(\.openWindow) private var openWindow
    @Environment(\.dismissWindow) private var dismissWindow

    var body: some View {
        VStack(spacing: 0) {
            header
            controls
            content
        }
        .frame(minWidth: 560, minHeight: 420)
        .task {
            await viewModel.loadEntries()
        }
    }

    private var header: some View {
        HStack(spacing: 12) {
            Button {
                dismissWindow(id: "history")
            } label: {
                Label("Translate", systemImage: "arrow.left")
            }
            .buttonStyle(.borderless)
            .accessibilityLabel("Back to translate")
            .accessibilityIdentifier("Back to translate")
            Text("History")
                .font(.title2.weight(.semibold))
                .accessibilityIdentifier("History")
            Spacer()
            if viewModel.hasEntries {
                Button("Clear All") {
                    Task {
                        await viewModel.clearAll()
                    }
                }
                .buttonStyle(.borderless)
                .foregroundStyle(.red)
                .accessibilityLabel("Clear all history")
                .accessibilityIdentifier("Clear all history")
            }
        }
        .padding(12)
    }

    private var controls: some View {
        TextField(
            "Search history...",
            text: Binding(
                get: { viewModel.searchQuery },
                set: { viewModel.onSearchInput($0) }
            )
        )
        .textFieldStyle(.roundedBorder)
        .padding([.horizontal, .bottom], 12)
        .accessibilityLabel("Search history")
        .accessibilityIdentifier("Search history")
    }

    @ViewBuilder
    private var content: some View {
        ScrollView {
            VStack(spacing: 8) {
                if viewModel.loading {
                    ProgressView()
                        .padding(.vertical, 32)
                        .accessibilityHidden(true)
                } else if let error = viewModel.error {
                    Text(error)
                        .foregroundStyle(.red)
                        .textSelection(.enabled)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .accessibilityLabel("History error")
                        .accessibilityIdentifier("History error")
                } else if !viewModel.hasEntries {
                    Text(emptyMessage)
                        .foregroundStyle(.secondary)
                        .padding(.vertical, 32)
                        .accessibilityIdentifier("History empty")
                } else {
                    ForEach(viewModel.entries, id: \.id) { entry in
                        HistoryEntryRowView(
                            entry: entry,
                            onReopen: reopenEntry,
                            onDelete: { id in
                                Task {
                                    await viewModel.deleteEntry(id: id)
                                }
                            }
                        )
                    }
                }
            }
            .padding(12)
            .frame(maxWidth: .infinity)
        }
    }

    private var emptyMessage: String {
        if viewModel.searchQuery.isEmpty {
            return "No translation history yet"
        }
        return "No results for \"\(viewModel.searchQuery)\""
    }

    private func reopenEntry(_ entry: HistoryEntry) {
        viewModel.reopenEntry(entry)
        dismissWindow(id: "history")
        openWindow(id: "main")
        NSApplication.shared.activate(ignoringOtherApps: true)
    }
}
