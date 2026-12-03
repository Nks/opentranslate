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
                .padding(.top, 8.5)
                .padding(.bottom, 5)
                .disabled(!viewModel.providerCanTranslate)
                .focused($focused)
                .accessibilityLabel("Source text")
                .accessibilityIdentifier("Source text")
                if viewModel.sourceText.isEmpty {
                    Text(placeholder)
                        .foregroundStyle(.tertiary)
                        .padding(.top, 8)
                        .padding(.leading, 5)
                        .allowsHitTesting(false)
                }
            }
            .background(Color(nsColor: .textBackgroundColor))
            .clipShape(RoundedRectangle(cornerRadius: 6, style: .continuous))
            .overlay(
                RoundedRectangle(cornerRadius: 6, style: .continuous)
                    .strokeBorder(Color(nsColor: .separatorColor))
            )
            HStack {
                Text("\(viewModel.sourceText.count) characters")
                    .font(.caption)
                    .foregroundStyle(.secondary)
                Spacer()
                if !viewModel.sourceText.isEmpty {
                    Button("Clear") {
                        viewModel.clearInput()
                    }
                    .buttonStyle(.borderless)
                    .accessibilityLabel("Clear input")
                    .accessibilityIdentifier("Clear input")
                }
            }
        }
        .opacity(viewModel.providerCanTranslate ? 1 : 0.6)
        .task {
            if !focusedOnce {
                focusedOnce = true
                focused = true
            }
        }
    }

    var placeholder: String {
        guard viewModel.providerCanTranslate else {
            return "Configure a provider to translate"
        }
        if viewModel.session.targetLanguage == nil {
            return "Choose a target language to translate"
        }
        return "Type or paste text here..."
    }
}
