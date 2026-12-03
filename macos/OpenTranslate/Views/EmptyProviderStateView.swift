import SwiftUI

struct EmptyProviderStateView: View {
    @Environment(\.openSettings) private var openSettings

    var body: some View {
        ContentUnavailableView {
            Label("Configure a provider to start translating", systemImage: "cloud.slash")
                .accessibilityIdentifier("Configure a provider to start translating")
        } description: {
            Text(
                """
                OpenTranslate Desktop needs a configured translation provider \
                before it can translate text. Open Settings to enable \
                Google Cloud Translation or LibreTranslate.
                """
            )
        } actions: {
            Button {
                openSettings()
            } label: {
                Label("Open Settings", systemImage: "gearshape")
            }
            .accessibilityLabel("Open provider settings")
            .accessibilityIdentifier("Open provider settings")
        }
    }
}
