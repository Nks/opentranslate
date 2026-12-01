import SwiftUI

struct ToastOverlayView: View {
    let toasts: [AppToast]
    let onDismiss: (Int) -> Void

    var body: some View {
        VStack(alignment: .trailing, spacing: 8) {
            ForEach(toasts) { toast in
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
                        onDismiss(toast.id)
                    } label: {
                        Image(systemName: "xmark")
                    }
                    .buttonStyle(.borderless)
                    .accessibilityLabel("Close")
                    .accessibilityIdentifier("Close")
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
