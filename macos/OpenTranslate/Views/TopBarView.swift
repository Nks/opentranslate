import SwiftUI

struct TopBarView: View {
    let viewModel: MainViewModel

    var body: some View {
        HStack(spacing: 16) {
            providerPicker
            LanguageSelectorView(
                label: "Source language",
                languages: viewModel.sourceLanguages,
                selectedCode: viewModel.selectedSourceCode,
                autoDetectOption: true,
                onSelect: { code in
                    Task {
                        await viewModel.changeSource(code)
                    }
                }
            )
            swapButton
            LanguageSelectorView(
                label: "Target language",
                languages: viewModel.targetLanguages,
                selectedCode: viewModel.targetLanguage,
                autoDetectOption: false,
                onSelect: { code in
                    Task {
                        await viewModel.changeTarget(code)
                    }
                }
            )
            Spacer()
        }
        .padding(12)
    }

    private var providerPicker: some View {
        Menu {
            ForEach(viewModel.activeDescriptors, id: \.id) { descriptor in
                Button(descriptor.displayName) {
                    Task {
                        await viewModel.switchProvider(descriptor.id)
                    }
                }
                .accessibilityIdentifier(descriptor.id)
            }
        } label: {
            Text(viewModel.selectedProviderDisplayName ?? "Select provider")
                .foregroundStyle(
                    viewModel.selectedProviderDisplayName == nil
                        ? Color.secondary
                        : Color.primary
                )
        }
        .menuStyle(.borderlessButton)
        .fixedSize()
        .accessibilityLabel("Translation provider")
        .accessibilityIdentifier("Translation provider")
    }

    private var swapButton: some View {
        Button {
            Task {
                await viewModel.swapLanguages()
            }
        } label: {
            Image(systemName: "arrow.left.arrow.right")
        }
        .buttonStyle(.borderless)
        .disabled(viewModel.selectedSourceCode == nil)
        .accessibilityLabel("Swap languages")
        .accessibilityIdentifier("Swap languages")
    }
}
