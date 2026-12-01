import SwiftUI

struct SettingsFieldRow<Control: View>: View {
    let label: String
    let description: String?
    var errorText: String?
    let identifier: String
    var control: () -> Control

    init(
        label: String,
        description: String?,
        errorText: String?,
        identifier: String,
        @ViewBuilder control: @escaping () -> Control
    ) {
        self.label = label
        self.description = description
        self.errorText = errorText
        self.identifier = identifier
        self.control = control
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(label)
                .accessibilityIdentifier("\(identifier) label")
            control()
            if let description {
                Text(description)
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .fixedSize(horizontal: false, vertical: true)
                    .accessibilityIdentifier("\(identifier) description")
            }
            if let errorText {
                Text(errorText)
                    .font(.caption)
                    .foregroundStyle(.red)
                    .fixedSize(horizontal: false, vertical: true)
                    .accessibilityIdentifier("\(identifier) error")
            }
        }
    }
}

