import SwiftUI

struct ProviderPickerView: View {
    let session: ProviderSessionModel
    let onSwitch: (String) -> Void

    var body: some View {
        Menu {
            ForEach(session.activeDescriptors, id: \.id) { descriptor in
                Button(descriptor.displayName) {
                    onSwitch(descriptor.id)
                }
                .accessibilityIdentifier(descriptor.id)
            }
        } label: {
            Text(session.selectedProviderDisplayName ?? "Select provider")
                .foregroundStyle(
                    session.selectedProviderDisplayName == nil
                        ? Color.secondary
                        : Color.primary
                )
        }
        .menuStyle(.borderlessButton)
        .fixedSize()
        .accessibilityLabel("Translation provider")
        .accessibilityIdentifier("Translation provider")
    }
}
