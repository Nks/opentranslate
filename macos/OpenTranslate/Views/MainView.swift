import SwiftUI

enum MainWorkspaceState: Equatable {
    case providerUnavailable(reason: String)
    case emptyCatalog
    case editor
    case configureProvider
}

struct MainView: View {
    let viewModel: MainViewModel

    @Environment(\.openWindow) private var openWindow
    @Environment(\.openSettings) private var openSettings

    var body: some View {
        VStack(spacing: 0) {
            switch viewModel.workspaceState {
            case let .providerUnavailable(reason):
                ProviderUnavailableStateView(reason: reason)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            case .emptyCatalog:
                EmptyCatalogStateView()
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            case .editor:
                HStack(spacing: 0) {
                    TranslationInputView(viewModel: viewModel)
                        .padding()
                    Divider()
                    TranslationOutputView(viewModel: viewModel)
                        .padding()
                }
                .frame(maxHeight: .infinity)
            case .configureProvider:
                EmptyProviderStateView()
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
            ProviderErrorBannerView(
                text: viewModel.providerError,
                detail: viewModel.providerErrorDetail,
                dismissName: "Dismiss provider error",
                detailName: "Provider error",
                onDismiss: {
                    viewModel.dismissProviderError()
                }
            )
            ProviderErrorBannerView(
                text: viewModel.appError,
                detail: viewModel.appErrorDetail,
                dismissName: "Dismiss error",
                detailName: "App error",
                onDismiss: {
                    viewModel.dismissAppError()
                }
            )
            StatusBarView(viewModel: viewModel)
        }
        .frame(minWidth: 800, minHeight: 560)
        .toolbar {
            TopBarView(viewModel: viewModel)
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
    }
}
