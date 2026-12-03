import SwiftUI

struct LanguageSelectorView: View {
    let label: String
    let languages: [Language]
    let selectedCode: String?
    let autoDetectOption: Bool
    let onSelect: (String?) -> Void

    @State private var isOpen = false
    @State private var query = ""

    private var isEmptyCatalog: Bool { languages.isEmpty }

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
        .help(isEmptyCatalog ? emptyCatalogReason : "")
        .accessibilityLabel(label)
        .accessibilityValue(displayText)
        .accessibilityIdentifier(label)
        .popover(isPresented: $isOpen, arrowEdge: .bottom) {
            popoverContent
        }
    }

    private var emptyCatalogReason: String {
        "Active provider returned no languages \u{2014} pick another provider in Settings"
    }

    private var popoverContent: some View {
        VStack(spacing: 8) {
            if !isEmptyCatalog {
                TextField("Search languages...", text: $query)
                    .textFieldStyle(.plain)
                    .accessibilityIdentifier("Search languages...")
            }
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 2) {
                    ForEach(
                        LanguagePairRules.selectorItems(
                            languages: languages,
                            autoDetectOption: autoDetectOption,
                            query: query,
                            selectedCode: selectedCode
                        )
                    ) { item in
                        Button(item.label) {
                            query = ""
                            isOpen = false
                            if item.value == LanguageSelectorItem.autoDetectValue {
                                onSelect(nil)
                            } else {
                                onSelect(item.value)
                            }
                        }
                        .buttonStyle(.plain)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .accessibilityIdentifier(item.value)
                    }
                }
            }
        }
        .padding(8)
        .frame(width: 220, height: 240)
    }
}
