import SwiftUI

struct MainView: View {
    let viewModel: MainViewModel

    @Environment(\.openWindow) private var openWindow
    @Environment(\.openSettings) private var openSettings

    var body: some View {
        VStack(spacing: 0) {
            if viewModel.session.hasConfiguredProvider {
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
        .toolbar {
            ToolbarItem(placement: .navigation) {
                TopBarView(viewModel: viewModel)
            }
            ToolbarItemGroup(placement: .primaryAction) {
                Button {
                    openWindow(id: "history")
                } label: {
                    Label("History", systemImage: "clock.arrow.circlepath")
                }
                .help("Show translation history")
                .accessibilityLabel("History")
                .accessibilityIdentifier("History")
                Button {
                    openWindow(id: "documents")
                } label: {
                    Label("Documents", systemImage: "doc.richtext")
                }
                .help("Translate a document")
                .accessibilityLabel("Documents")
                .accessibilityIdentifier("Documents")
                Button {
                    openSettings()
                } label: {
                    Label("Settings", systemImage: "gearshape")
                }
                .help("Open settings")
                .accessibilityLabel("Settings")
                .accessibilityIdentifier("Settings")
            }
        }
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
    }
}
