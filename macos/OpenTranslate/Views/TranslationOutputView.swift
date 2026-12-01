import SwiftUI

struct TranslationOutputView: View {
    let viewModel: MainViewModel

    var body: some View {
        VStack(spacing: 8) {
            ZStack(alignment: .topLeading) {
                ScrollView {
                    Text(viewModel.translatedText)
                        .textSelection(.enabled)
                        .frame(maxWidth: .infinity, alignment: .topLeading)
                        .accessibilityLabel("Translated text")
                        .accessibilityIdentifier("Translated text")
                }
                if viewModel.translatedText.isEmpty, viewModel.inputDisabled {
                    Text("Configure a provider to translate")
                        .foregroundStyle(.tertiary)
                        .allowsHitTesting(false)
                        .accessibilityHidden(true)
                }
                if viewModel.translationLoading {
                    ProgressView()
                        .controlSize(.large)
                        .accessibilityHidden(true)
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                }
            }
            HStack {
                if let provider = viewModel.session.activeProviderId {
                    Text(provider)
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
                Spacer()
                if !viewModel.translatedText.isEmpty, !viewModel.inputDisabled {
                    TextCopyButton(
                        text: viewModel.translatedText,
                        accessibilityLabel: "Copy translation",
                        copiedAccessibilityLabel: "Translation copied"
                    )
                }
            }
        }
        .opacity(viewModel.inputDisabled ? 0.6 : 1)
        .disabled(viewModel.inputDisabled)
    }
}
