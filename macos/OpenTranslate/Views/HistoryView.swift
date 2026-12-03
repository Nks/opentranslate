import AppKit
import SwiftUI

struct HistoryView: View {
    let viewModel: HistoryViewModel

    @Environment(\.openWindow) private var openWindow
    @Environment(\.dismissWindow) private var dismissWindow

    var body: some View {
        content
            .frame(minWidth: 560, minHeight: 420)
            .toolbar {
                if viewModel.hasEntries {
                    ToolbarItem(placement: .primaryAction) {
                        Button("Clear All") {
                            Task {
                                await viewModel.clearAll()
                            }
                        }
                        .foregroundStyle(.red)
                        .accessibilityLabel("Clear all history")
                        .accessibilityIdentifier("Clear all history")
                    }
                }
                ToolbarItem(placement: .primaryAction) {
                    searchField
                }
            }
            .task {
                await viewModel.loadEntries()
            }
    }

    private var searchField: some View {
        TextField("Search history...", text: searchBinding)
            .textFieldStyle(.roundedBorder)
            .frame(width: 220)
            .accessibilityLabel("Search history")
            .accessibilityIdentifier("Search history")
    }

    @ViewBuilder
    private var content: some View {
        if viewModel.loading {
            ProgressView()
                .padding(.vertical, 32)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .accessibilityHidden(true)
        } else if let error = viewModel.error {
            Text(error)
                .foregroundStyle(.red)
                .textSelection(.enabled)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(12)
                .accessibilityLabel("History error")
                .accessibilityValue(error)
                .accessibilityIdentifier("History error")
        } else if !viewModel.hasEntries {
            ContentUnavailableView {
                Label(emptyMessage, systemImage: emptyImageName)
            } description: {
                EmptyView()
            }
            .accessibilityIdentifier("History empty")
        } else {
            entryList
        }
    }

    private var entryList: some View {
        List {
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
                .contextMenu {
                    Button("Open") {
                        reopenEntry(entry)
                    }
                    Button("Delete", role: .destructive) {
                        Task {
                            await viewModel.deleteEntry(id: entry.id)
                        }
                    }
                }
            }
        }
        .listStyle(.inset)
    }

    private var searchBinding: Binding<String> {
        Binding(
            get: { viewModel.searchQuery },
            set: { viewModel.onSearchInput($0) }
        )
    }

    private var emptyMessage: String {
        if viewModel.searchQuery.isEmpty {
            return "No translation history yet"
        }
        return "No results for \"\(viewModel.searchQuery)\""
    }

    private var emptyImageName: String {
        viewModel.searchQuery.isEmpty ? "clock.arrow.circlepath" : "magnifyingglass"
    }

    private func reopenEntry(_ entry: HistoryEntry) {
        viewModel.reopenEntry(entry)
        dismissWindow(id: "history")
        openWindow(id: "main")
        NSApplication.shared.activate(ignoringOtherApps: true)
    }
}
