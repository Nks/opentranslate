import SwiftUI

struct StatusBarView: View {
    let viewModel: MainViewModel

    @State private var detailsOpen = false

    var body: some View {
        VStack(spacing: 0) {
            Divider()
            HStack(spacing: 8) {
                if viewModel.statusLoading {
                    ProgressView()
                        .controlSize(.small)
                        .accessibilityHidden(true)
                }
                if let error = viewModel.translationError {
                    Text(error)
                        .foregroundStyle(.red)
                        .lineLimit(1)
                        .layoutPriority(1)
                }
                Spacer(minLength: 8)
                if viewModel.translationError != nil,
                   viewModel.translationErrorDetail != nil {
                    Button(detailsOpen ? "Hide details" : "Show details") {
                        detailsOpen.toggle()
                    }
                    .buttonStyle(.borderless)
                    .accessibilityLabel(detailsOpen ? "Hide error details" : "Show error details")
                    .accessibilityValue(detailsOpen ? "expanded" : "collapsed")
                    .accessibilityAddTraits(detailsOpen ? .isSelected : [])
                    .accessibilityIdentifier("Show error details")
                }
                if viewModel.translationError != nil {
                    Button("Retry") {
                        viewModel.retryTranslation()
                    }
                    .buttonStyle(.borderless)
                    .accessibilityLabel("Retry translation")
                    .accessibilityIdentifier("Retry translation")
                }
                if !viewModel.statusLoading, viewModel.translationError == nil {
                    Text("Ready")
                        .accessibilityIdentifier("Ready")
                }
            }
            .padding(8)
            .font(.caption)
            if detailsOpen,
               let errorDetail = viewModel.translationErrorDetail,
               viewModel.translationError != nil {
                Divider()
                VStack(spacing: 8) {
                    ScrollView {
                        Text(errorDetail)
                            .font(.system(.caption, design: .monospaced))
                            .foregroundStyle(.red)
                            .textSelection(.enabled)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .accessibilityLabel("Full error detail")
                            .accessibilityValue(errorDetail)
                            .accessibilityIdentifier("Full error detail")
                    }
                    .frame(maxHeight: 160)
                    HStack {
                        Spacer()
                        TextCopyButton(
                            text: errorDetail,
                            accessibilityLabel: "Copy error detail"
                        )
                    }
                }
                .padding(8)
                .background(.regularMaterial)
            }
        }
    }
}
