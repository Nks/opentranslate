import SwiftUI

struct TopBarView: ToolbarContent {
    let viewModel: MainViewModel

    var body: some ToolbarContent {
        ToolbarItem(placement: .navigation) {
            ProviderPickerView(session: viewModel.session) { providerId in
                Task {
                    await viewModel.switchProvider(providerId)
                }
            }
        }
        ToolbarItem(placement: .navigation) {
            LanguageSelectorView(
                label: "Source language",
                languages: viewModel.session.sourceLanguages,
                selectedCode: viewModel.session.selectedSourceCode,
                autoDetectOption: true,
                onSelect: { code in
                    Task {
                        await viewModel.changeSource(code)
                    }
                }
            )
        }
        ToolbarItem(placement: .navigation) {
            swapButton
        }
        ToolbarItem(placement: .navigation) {
            LanguageSelectorView(
                label: "Target language",
                languages: viewModel.session.targetLanguages,
                selectedCode: viewModel.session.targetLanguage,
                autoDetectOption: false,
                onSelect: { code in
                    Task {
                        await viewModel.changeTarget(code)
                    }
                }
            )
        }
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
        .disabled(viewModel.session.selectedSourceCode == nil)
        .accessibilityLabel("Swap languages")
        .accessibilityIdentifier("Swap languages")
    }
}
