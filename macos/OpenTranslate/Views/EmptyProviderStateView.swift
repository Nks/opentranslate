import SwiftUI

struct EmptyProviderStateView: View {
    var body: some View {
        VStack(spacing: 16) {
            Image(systemName: "cloud.slash")
                .font(.system(size: 40))
                .foregroundStyle(.secondary)
            Text("Configure a provider to start translating")
                .font(.title3.weight(.semibold))
                .multilineTextAlignment(.center)
            Text(
                """
                OpenTranslate Desktop needs a configured translation provider \
                before it can translate text. Open Settings to enable \
                Google Cloud Translation or LibreTranslate.
                """
            )
            .font(.callout)
            .foregroundStyle(.secondary)
            .multilineTextAlignment(.center)
            .fixedSize(horizontal: false, vertical: true)
            Button {
            } label: {
                Label("Open Settings", systemImage: "gearshape")
            }
            .disabled(true)
            .accessibilityLabel("Open provider settings")
            .accessibilityIdentifier("Open provider settings")
            Text("Settings are not available in this build yet.")
                .font(.caption)
                .foregroundStyle(.secondary)
                .multilineTextAlignment(.center)
                .accessibilityIdentifier("Settings unavailable reason")
        }
        .frame(maxWidth: 360)
        .padding(32)
    }
}
