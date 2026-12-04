import SwiftUI

struct DocumentsView: View {
    let viewModel: DocumentsViewModel

    var body: some View {
        VStack(spacing: 0) {
            DocumentsHeaderView(viewModel: viewModel)
            if viewModel.session.hasConfiguredProvider {
                workspace
            } else {
                VStack(spacing: 12) {
                    EmptyProviderStateView()
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                    if let failure = viewModel.checkFailureText {
                        Text(failure)
                            .font(.callout)
                            .foregroundStyle(.red)
                            .textSelection(.enabled)
                            .padding(.bottom, 12)
                            .accessibilityLabel("Documents support error")
                            .accessibilityValue(failure)
                            .accessibilityIdentifier("Documents support error")
                    }
                }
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
        }
        .frame(minWidth: 640, minHeight: 520)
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
                    disabled: viewModel.dropZoneDisabled,
                    hint: viewModel.dropZoneHint,
                    buttonText: viewModel.dropZoneButtonText,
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
                    buttonTitle: viewModel.translateButtonTitle,
                    progressText: viewModel.translatingProgressText,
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
