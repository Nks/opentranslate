import SwiftUI

struct TranslationInputView: View {
    let viewModel: MainViewModel

    @FocusState private var focused: Bool
    @State private var focusedOnce = false

    var body: some View {
        VStack(spacing: 8) {
            ZStack(alignment: .topLeading) {
                TextEditor(
                    text: Binding(
                        get: { viewModel.sourceText },
                        set: { viewModel.onSourceInput($0) }
                    )
                )
                .scrollContentBackground(.hidden)
                .disabled(viewModel.inputDisabled)
                .focused($focused)
                .accessibilityLabel("Source text")
                .accessibilityIdentifier("Source text")
                if viewModel.sourceText.isEmpty {
                    Text(placeholder)
                        .foregroundStyle(.tertiary)
                        .padding(.top, 8)
                        .padding(.leading, 5)
                        .allowsHitTesting(false)
                        .accessibilityHidden(true)
                }
            }
            HStack {
                Text("\(viewModel.sourceText.utf16.count) characters")
                    .font(.caption)
                    .foregroundStyle(.secondary)
                Spacer()
                if !viewModel.sourceText.isEmpty, !viewModel.inputDisabled {
                    Button("Clear") {
                        viewModel.clearInput()
                    }
                    .buttonStyle(.borderless)
                    .accessibilityLabel("Clear input")
                    .accessibilityIdentifier("Clear input")
                }
            }
        }
        .opacity(viewModel.inputDisabled ? 0.6 : 1)
        .task {
            if !focusedOnce {
                focusedOnce = true
                focused = true
            }
        }
    }

    private var placeholder: String {
        viewModel.inputDisabled
            ? "Configure a provider to translate"
            : "Type or paste text here..."
    }
}
