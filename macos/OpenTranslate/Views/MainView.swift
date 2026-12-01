import SwiftUI

struct MainView: View {
    let viewModel: MainViewModel
    @State private var bootstrapped = false

    var body: some View {
        VStack(spacing: 0) {
            TopBarView(viewModel: viewModel)
            if viewModel.hasConfiguredProvider {
                HStack(spacing: 0) {
                    TranslationInputView(viewModel: viewModel)
                        .padding()
                    Divider()
                    TranslationOutputView(viewModel: viewModel)
                        .padding()
                }
                .frame(maxHeight: .infinity)
            } else {
                EmptyProviderStateView()
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
            ProviderErrorBannerView(
                text: viewModel.providerError,
                onDismiss: {
                    viewModel.dismissProviderError()
                }
            )
            StatusBarView(viewModel: viewModel)
        }
        .frame(minWidth: 800, minHeight: 560)
        .overlay(alignment: .topTrailing) {
            toastNotices
        }
        .task {
            if !bootstrapped {
                bootstrapped = true
                await viewModel.bootstrap()
            }
        }
    }

    private var toastNotices: some View {
        VStack(alignment: .trailing, spacing: 8) {
            ForEach(viewModel.toasts) { toast in
                HStack(alignment: .top, spacing: 8) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(toast.title)
                            .font(.callout.weight(.semibold))
                            .foregroundStyle(.red)
                        Text(toast.description)
                            .font(.caption)
                            .textSelection(.enabled)
                    }
                    Button {
                        viewModel.dismissToast(toast.id)
                    } label: {
                        Image(systemName: "xmark")
                    }
                    .buttonStyle(.borderless)
                    .accessibilityLabel("Close")
                }
                .padding(10)
                .background(.regularMaterial)
                .clipShape(RoundedRectangle(cornerRadius: 8))
                .accessibilityElement(children: .contain)
                .accessibilityIdentifier("Error")
            }
        }
        .padding(12)
    }
}
