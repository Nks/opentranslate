import SwiftUI

struct ProviderFieldControlView: View {
    let viewModel: ProvidersSettingsViewModel
    let providerId: String
    let field: ProviderSettingsField

    @FocusState private var numberFocused: Bool

    private var controlIdentifier: String {
        "\(providerId).\(field.key)"
    }

    var body: some View {
        switch field.type {
        case .boolean:
            Toggle(field.label, isOn: booleanBinding)
                .labelsHidden()
                .accessibilityLabel(field.label)
                .accessibilityIdentifier(controlIdentifier)
        case .enum where field.enumOptions != nil:
            enumPicker
        case .number:
            numberField
        case .filePath:
            filePathRow
        default:
            textField
        }
    }

    private var enumPicker: some View {
        Picker(selection: enumBinding) {
            ForEach(field.enumOptions ?? [], id: \.value) { option in
                Text(option.label).tag(option.value)
            }
        } label: {
            Text(field.label)
        }
        .labelsHidden()
        .fixedSize()
        .accessibilityLabel(field.label)
        .accessibilityIdentifier(controlIdentifier)
    }

    private var numberField: some View {
        HStack(spacing: 8) {
            TextField(
                field.label,
                value: numberOptionalBinding,
                format: .number.grouping(.never)
            )
                .labelsHidden()
                .frame(width: 120)
                .focused($numberFocused)
                .onSubmit {
                    commitNumberField()
                }
                .onChange(of: numberFocused) { _, isFocused in
                    if !isFocused {
                        commitNumberField()
                    }
                }
                .accessibilityLabel(field.label)
                .accessibilityIdentifier(controlIdentifier)
            Stepper(
                field.label,
                value: numberStepperBinding,
                in: ProvidersSettingsViewModel.numberFieldRange,
                step: 1
            )
            .labelsHidden()
            .accessibilityLabel(field.label)
            .accessibilityIdentifier("\(controlIdentifier) stepper")
        }
    }

    private var textField: some View {
        TextField(field.label, text: textBinding, prompt: promptText())
            .labelsHidden()
            .frame(maxWidth: 320)
            .accessibilityLabel(field.label)
            .accessibilityIdentifier(controlIdentifier)
    }

    private var filePathRow: some View {
        HStack(spacing: 8) {
            TextField(
                field.label,
                text: .constant(viewModel.displayText(providerId: providerId, field: field)),
                prompt: Text(field.placeholder ?? "No file selected")
            )
            .labelsHidden()
            .frame(maxWidth: 320)
            .accessibilityLabel(field.label)
            .accessibilityIdentifier(controlIdentifier)
            Button {
                Task {
                    await viewModel.browse(providerId: providerId, field: field)
                }
            } label: {
                Text("Browse\u{2026}")
            }
            .disabled(viewModel.isPicking(field: field, providerId: providerId))
            .accessibilityLabel("Browse\u{2026}")
            .accessibilityIdentifier("\(controlIdentifier).browse")
        }
    }

    private var booleanBinding: Binding<Bool> {
        Binding(
            get: { viewModel.booleanValue(providerId: providerId, field: field) },
            set: { newValue in
                Task {
                    await viewModel.changeBoolean(
                        providerId: providerId,
                        field: field,
                        value: newValue
                    )
                }
            }
        )
    }

    private var enumBinding: Binding<String> {
        Binding(
            get: { viewModel.displayText(providerId: providerId, field: field) },
            set: { newValue in
                Task {
                    await viewModel.changeEnum(
                        providerId: providerId,
                        field: field,
                        value: newValue
                    )
                }
            }
        )
    }

    private var numberOptionalBinding: Binding<UInt32?> {
        Binding(
            get: { viewModel.displayedNumberValue(providerId: providerId, field: field) },
            set: { newValue in
                viewModel.beginNumberEdit(providerId: providerId, field: field, value: newValue)
            }
        )
    }

    private func commitNumberField() {
        Task {
            await viewModel.commitNumberEdit(providerId: providerId, field: field)
        }
    }

    private var numberStepperBinding: Binding<UInt32> {
        Binding(
            get: {
                ProvidersSettingsViewModel.numberFieldRange.stepperValue(
                    for: viewModel.numberValue(providerId: providerId, field: field)
                )
            },
            set: { newValue in
                Task {
                    await viewModel.changeNumber(
                        providerId: providerId,
                        field: field,
                        value: newValue
                    )
                }
            }
        )
    }

    private var textBinding: Binding<String> {
        Binding(
            get: { viewModel.displayText(providerId: providerId, field: field) },
            set: { newValue in
                Task {
                    await viewModel.changeText(
                        providerId: providerId,
                        field: field,
                        text: newValue
                    )
                }
            }
        )
    }

    private func promptText() -> Text? {
        guard let placeholder = field.placeholder else {
            return nil
        }
        return Text(placeholder)
    }
}
