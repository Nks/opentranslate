import SwiftUI

struct LanguageSelectorView: View {
    static let emptyCatalogReason =
        "Active provider returned no languages \u{2014} pick another provider in Settings"

    let label: String
    let languages: [Language]
    let selectedCode: String?
    let autoDetectOption: Bool
    let onSelect: (String?) -> Void

    @State private var isOpen = false
    @State private var query = ""
    @State private var highlighted: String?
    @FocusState private var searchFocused: Bool

    private var isEmptyCatalog: Bool { languages.isEmpty }

    private var rows: [LanguageSelectorItem] {
        LanguagePairRules.selectorItems(
            languages: languages,
            autoDetectOption: autoDetectOption,
            query: query
        )
    }

    private var displayText: String {
        if isEmptyCatalog {
            return "Provider has no languages"
        }
        if let selectedCode {
            return languages.first { language in language.code == selectedCode }?.name
                ?? selectedCode
        }
        return autoDetectOption ? "Auto Detect" : "Select language"
    }

    private var displaysPlaceholder: Bool {
        isEmptyCatalog || (selectedCode == nil && autoDetectOption == false)
    }

    var body: some View {
        Button {
            if !isEmptyCatalog {
                isOpen = true
            }
        } label: {
            Text(displayText)
                .foregroundStyle(displaysPlaceholder ? Color.secondary : Color.primary)
                .lineLimit(1)
        }
        .buttonStyle(.borderless)
        .disabled(isEmptyCatalog)
        .help(isEmptyCatalog ? Self.emptyCatalogReason : "")
        .accessibilityHint(Text(Self.emptyCatalogReason), isEnabled: isEmptyCatalog)
        .accessibilityLabel(label)
        .accessibilityValue(displayText)
        .accessibilityIdentifier(label)
        .popover(isPresented: $isOpen, arrowEdge: .bottom) {
            popoverContent
        }
        .onChange(of: isOpen) { _, open in
            if !open {
                query = ""
                highlighted = nil
            }
        }
    }

    private var initialHighlight: String? {
        if let selectedCode {
            return selectedCode
        }
        return autoDetectOption ? LanguageSelectorItem.autoDetectValue : nil
    }

    private func pick(_ value: String?) {
        guard isOpen, let value else {
            return
        }
        isOpen = false
        onSelect(LanguageSelectorItem.pickedValue(for: value))
    }

    private func commitHighlighted() {
        pick(LanguagePairRules.returnSelection(highlighted: highlighted, rows: rows))
    }

    private var popoverContent: some View {
        ScrollViewReader { scrollProxy in
            VStack(spacing: 8) {
                if !isEmptyCatalog {
                    TextField("Search languages...", text: $query)
                        .textFieldStyle(.plain)
                        .focused($searchFocused)
                        .accessibilityIdentifier("Search languages...")
                        .onKeyPress(.return) {
                            commitHighlighted()
                            return .handled
                        }
                }
                List(selection: $highlighted) {
                    ForEach(rows) { item in
                        Button(item.label) {
                            pick(item.value)
                        }
                        .buttonStyle(.plain)
                        .tag(item.value)
                        .accessibilityIdentifier(item.value)
                    }
                }
                .onKeyPress(.return) {
                    commitHighlighted()
                    return .handled
                }
            }
            .padding(8)
            .frame(width: 220, height: 240)
            .onExitCommand {
                isOpen = false
            }
            .onAppear {
                highlighted = initialHighlight
                if !isEmptyCatalog {
                    searchFocused = true
                }
                if let highlighted {
                    scrollProxy.scrollTo(highlighted, anchor: .center)
                }
            }
            .onChange(of: query) { _, newQuery in
                if newQuery.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                    highlighted = initialHighlight
                } else {
                    highlighted = LanguagePairRules.highlightedCode(rows: rows)
                }
            }
        }
    }
}
