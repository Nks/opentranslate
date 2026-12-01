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
            ToastOverlayView(
                toasts: viewModel.toasts,
                onDismiss: { id in
                    viewModel.dismissToast(id)
                }
            )
        }
        .onReceive(NotificationCenter.default.publisher(for: .opentranslateSettingsChanged)) { _ in
            Task {
                await viewModel.bootstrap()
            }
        }
        .task {
            if !bootstrapped {
                bootstrapped = true
                await viewModel.bootstrap()
            }
        }
    }
}
