import SwiftUI

struct SettingsProvidersTabView: View {
    let viewModel: ProvidersSettingsViewModel

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 28) {
                ForEach(viewModel.descriptors, id: \.id) { descriptor in
                    providerSection(descriptor)
                }
                if !viewModel.hasDescriptors {
                    Text("No providers registered.")
                        .foregroundStyle(.secondary)
                        .accessibilityIdentifier("No providers registered.")
                }
            }
            .padding(20)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    private func providerSection(_ descriptor: ProviderDescriptorDto) -> some View {
        VStack(alignment: .leading, spacing: 14) {
            Text(descriptor.displayName)
                .font(.headline)
                .accessibilityIdentifier("\(descriptor.id) heading")
            Text(descriptor.description)
                .font(.callout)
                .foregroundStyle(.secondary)
                .fixedSize(horizontal: false, vertical: true)
                .accessibilityIdentifier("\(descriptor.id) description")
            generalSection(descriptor)
            credentialsSection(descriptor)
            advancedSection(descriptor)
            testRow(descriptor)
        }
    }

    private func generalSection(_ descriptor: ProviderDescriptorDto) -> some View {
        let fields = viewModel.visibleFields(descriptor, group: .general)
        return Group {
            if !fields.isEmpty {
                VStack(alignment: .leading, spacing: 14) {
                    Text("General")
                        .font(.subheadline.weight(.medium))
                        .accessibilityIdentifier("\(descriptor.id).general-heading")
                    ForEach(fields, id: \.key) { field in
                        fieldRow(descriptor, field)
                    }
                }
            }
        }
    }

    private func credentialsSection(_ descriptor: ProviderDescriptorDto) -> some View {
        Group {
            if !descriptor.secretFields.isEmpty {
                VStack(alignment: .leading, spacing: 14) {
                    Text("Credentials")
                        .font(.subheadline.weight(.medium))
                        .accessibilityIdentifier("\(descriptor.id).credentials-heading")
                    ForEach(descriptor.secretFields, id: \.key) { field in
                        secretRow(descriptor, field)
                    }
                }
            }
        }
    }

    private func advancedSection(_ descriptor: ProviderDescriptorDto) -> some View {
        let fields = viewModel.visibleFields(descriptor, group: .advanced)
        return Group {
            if !fields.isEmpty {
                VStack(alignment: .leading, spacing: 14) {
                    Text("Advanced")
                        .font(.subheadline.weight(.medium))
                        .accessibilityIdentifier("\(descriptor.id).advanced-heading")
                    ForEach(fields, id: \.key) { field in
                        fieldRow(descriptor, field)
                    }
                }
            }
        }
    }

    private func fieldRow(
        _ descriptor: ProviderDescriptorDto,
        _ field: ProviderSettingsField
    ) -> some View {
        SettingsFieldRow(
            label: field.label,
            description: field.description,
            errorText: viewModel.fileError(providerId: descriptor.id, field: field),
            identifier: "\(descriptor.id).\(field.key)"
        ) {
            ProviderFieldControlView(
                viewModel: viewModel,
                providerId: descriptor.id,
                field: field
            )
        }
    }

    private func secretRow(
        _ descriptor: ProviderDescriptorDto,
        _ field: ProviderSecretField
    ) -> some View {
        SettingsFieldRow(
            label: field.label,
            description: field.description,
            errorText: nil,
            identifier: "\(descriptor.id).\(field.key)"
        ) {
            HStack(spacing: 8) {
                SecureField(
                    field.label,
                    text: secretBinding(descriptor: descriptor, field: field),
                    prompt: Text(field.placeholder ?? "Enter secret...")
                )
                .labelsHidden()
                .frame(maxWidth: 320)
                .accessibilityLabel(field.label)
                .accessibilityIdentifier("\(descriptor.id).\(field.key)")
                if viewModel.secretStored(descriptor) {
                    Text("Stored")
                        .font(.caption)
                        .foregroundStyle(.green)
                        .accessibilityIdentifier("\(descriptor.id).stored")
                }
            }
            if viewModel.vaultNoteVisible(providerId: descriptor.id) {
                Text(ProvidersSettingsViewModel.ephemeralVaultNote)
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .fixedSize(horizontal: false, vertical: true)
                    .accessibilityIdentifier("\(descriptor.id).vault-note")
            }
        }
    }

    private func testRow(_ descriptor: ProviderDescriptorDto) -> some View {
        HStack(spacing: 10) {
            Button {
                Task {
                    await viewModel.testConnection(providerId: descriptor.id)
                }
            } label: {
                if viewModel.isTesting(providerId: descriptor.id) {
                    HStack(spacing: 6) {
                        ProgressView()
                            .controlSize(.small)
                        Text("Test Connection")
                    }
                } else {
                    Text("Test Connection")
                }
            }
            .disabled(viewModel.isTesting(providerId: descriptor.id))
            .accessibilityLabel("Test \(descriptor.displayName) connection")
            .accessibilityIdentifier("Test \(descriptor.displayName) connection")
            if let result = viewModel.testResult(descriptor.id) {
                Text(result)
                    .font(.callout)
                    .foregroundStyle(
                        viewModel.isTestResultGreen(result) ? Color.green : Color.red
                    )
                    .textSelection(.enabled)
                    .accessibilityIdentifier("\(descriptor.id) test result")
            }
        }
    }

    private func secretBinding(
        descriptor: ProviderDescriptorDto,
        field: ProviderSecretField
    ) -> Binding<String> {
        Binding(
            get: { viewModel.secretText(providerId: descriptor.id, field: field) },
            set: { newValue in
                Task {
                    await viewModel.changeSecret(
                        providerId: descriptor.id,
                        field: field,
                        text: newValue
                    )
                }
            }
        )
    }
}
