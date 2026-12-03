import SwiftUI

struct ShortcutRecorderView: View {
    let model: ShortcutRecorderModel
    let controlName: String

    var body: some View {
        HStack(spacing: 8) {
            Button {
                model.toggleRecording()
            } label: {
                Text(model.buttonTitle)
                    .font(.body.monospaced())
                    .frame(minWidth: 200, alignment: .leading)
            }
            .buttonStyle(.bordered)
            .accessibilityLabel(controlName)
            .accessibilityValue(model.buttonTitle)
            .accessibilityIdentifier(controlName)
            if model.recording {
                Button {
                    model.cancelRecording()
                } label: {
                    Text(ShortcutRecorderModel.cancelButtonLabel)
                }
                .buttonStyle(.borderless)
                .accessibilityLabel(ShortcutRecorderModel.cancelButtonName)
                .accessibilityIdentifier(ShortcutRecorderModel.cancelButtonName)
            } else if model.showsClearButton {
                Button {
                    model.clearShortcut()
                } label: {
                    Text(ShortcutRecorderModel.clearButtonLabel)
                }
                .buttonStyle(.borderless)
                .accessibilityLabel(ShortcutRecorderModel.clearButtonName)
                .accessibilityIdentifier(ShortcutRecorderModel.clearButtonName)
            }
        }
    }
}
