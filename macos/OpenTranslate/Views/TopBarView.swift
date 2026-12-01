import SwiftUI

struct TopBarView: View {
    let viewModel: MainViewModel

    @Environment(\.openWindow) private var openWindow
    @Environment(\.openSettings) private var openSettings

    var body: some View {
        HStack(spacing: 16) {
            ProviderPickerView(session: viewModel.session) { providerId in
                Task {
                    await viewModel.switchProvider(providerId)
                }
            }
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
            swapButton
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
            Spacer()
            HStack(spacing: 4) {
                navButton(title: "History") {
                    openWindow(id: "history")
                }
                navButton(title: "Documents") {
                    openWindow(id: "documents")
                }
                navButton(title: "Settings") {
                    openSettings()
                }
            }
        }
        .padding(12)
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

    private func navButton(title: String, action: @escaping () -> Void) -> some View {
        Button(title, action: action)
            .buttonStyle(.borderless)
            .accessibilityLabel(title)
            .accessibilityIdentifier(title)
    }
}
