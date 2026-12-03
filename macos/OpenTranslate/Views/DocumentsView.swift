import SwiftUI

struct DocumentsView: View {
    let viewModel: DocumentsViewModel

    var body: some View {
        VStack(spacing: 0) {
            DocumentsHeaderView(viewModel: viewModel)
            if viewModel.session.hasConfiguredProvider {
                workspace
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
        }
        .frame(minWidth: 640, minHeight: 520)
        .overlay(alignment: .topTrailing) {
            ToastOverlayView(
                toasts: viewModel.toasts,
                onDismiss: { id in
                    viewModel.dismissToast(id)
                }
            )
        }
        .dropDestination(for: URL.self) { urls, _ in
            Task {
                await viewModel.drop(items: urls.map { url in
                    url.isFileURL ? .file(path: url.path) : .notAFile
                })
            }
            return true
        }
        .onExitCommand {
            viewModel.clearError()
        }
        .onChange(of: viewModel.session.activeProviderId) { _, _ in Task { await viewModel.activeProviderChanged() } }
        .task {
            await viewModel.onAppear()
        }
        .onDisappear {
            viewModel.onDisappear()
        }
    }

    private var workspace: some View {
        Form {
            Section {
                DocumentsCapabilityView(
                    checking: viewModel.checking,
                    supported: viewModel.supported,
                    message: viewModel.statusMessage,
                    formats: viewModel.formats
                )
            }
            Section {
                DocumentsDropZoneView(
                    disabled: !viewModel.supported || viewModel.translating,
                    fileName: viewModel.fileName,
                    onPick: {
                        Task {
                            await viewModel.pickDocument()
                        }
                    }
                )
                DocumentsTranslateActionView(
                    canTranslate: viewModel.canTranslateDocument,
                    translating: viewModel.translating,
                    fileName: viewModel.fileName,
                    targetLabel: viewModel.targetLabel,
                    blockedReason: viewModel.blockedReason,
                    onTranslate: {
                        Task {
                            await viewModel.translateDocument()
                        }
                    }
                )
            }
            if let outputPath = viewModel.outputPath {
                Section {
                    DocumentsResultView(
                        outputPath: outputPath,
                        onReveal: {
                            Task {
                                await viewModel.revealDocument()
                            }
                        }
                    )
                }
            }
            if let error = viewModel.error {
                Section {
                    DocumentsErrorPanelView(
                        error: error,
                        onDismiss: {
                            viewModel.clearError()
                        }
                    )
                }
            }
        }
        .formStyle(.grouped)
    }
}
