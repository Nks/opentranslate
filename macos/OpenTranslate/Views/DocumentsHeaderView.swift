import SwiftUI

struct DocumentsHeaderView: View {
    let viewModel: DocumentsViewModel

    var body: some View {
        HStack(spacing: 12) {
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
                        await viewModel.session.changeSource(code)
                    }
                }
            )
            Image(systemName: "arrow.right")
                .foregroundStyle(.secondary)
                .accessibilityHidden(true)
            LanguageSelectorView(
                label: "Target language",
                languages: viewModel.session.targetLanguages,
                selectedCode: viewModel.session.targetLanguage,
                autoDetectOption: false,
                onSelect: { code in
                    Task {
                        await viewModel.session.changeTarget(code)
                    }
                }
            )
            Spacer()
        }
        .padding(12)
    }
}
