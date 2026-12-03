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
                        .padding(5)
                        .accessibilityLabel("Translated text")
                        .accessibilityValue(viewModel.translatedText)
                        .accessibilityIdentifier("Translated text")
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                if viewModel.translationLoading {
                    ProgressView()
                        .controlSize(.large)
                        .accessibilityHidden(true)
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                }
            }
            .background(Color(nsColor: .textBackgroundColor))
            .clipShape(RoundedRectangle(cornerRadius: 6, style: .continuous))
            .overlay(
                RoundedRectangle(cornerRadius: 6, style: .continuous)
                    .strokeBorder(Color(nsColor: .separatorColor))
            )
            HStack {
                if let provider = viewModel.session.activeProviderId {
                    Text(provider)
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
                Spacer()
                if !viewModel.translatedText.isEmpty {
                    TextCopyButton(
                        text: viewModel.translatedText,
                        accessibilityLabel: "Copy translation",
                        copiedAccessibilityLabel: "Translation copied"
                    )
                }
            }
        }
    }
}
