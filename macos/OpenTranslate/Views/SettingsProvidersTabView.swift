import SwiftUI

struct SettingsProvidersTabView: View {
    let viewModel: ProvidersSettingsViewModel

    var body: some View {
        Form {
            ForEach(viewModel.descriptors, id: \.id) { descriptor in
                Section {
                    providerRows(descriptor)
                } header: {
                    Text(descriptor.displayName)
                        .accessibilityIdentifier("\(descriptor.id) heading")
                } footer: {
                    Text(descriptor.description)
                        .accessibilityIdentifier("\(descriptor.id) description")
                }
            }
            if !viewModel.hasDescriptors {
                ContentUnavailableView {
                    Label("No providers registered.", systemImage: "exclamationmark.triangle")
                } description: {
                    EmptyView()
                }
                .accessibilityIdentifier("No providers registered.")
            }
        }
        .formStyle(.grouped)
    }

    @ViewBuilder
    private func providerRows(_ descriptor: ProviderDescriptorDto) -> some View {
        generalRows(descriptor)
        credentialsRows(descriptor)
        advancedRows(descriptor)
        testRow(descriptor)
    }

    @ViewBuilder
    private func generalRows(_ descriptor: ProviderDescriptorDto) -> some View {
        let fields = viewModel.visibleFields(descriptor, group: .general)
        if !fields.isEmpty {
            groupHeading("General", identifier: "\(descriptor.id).general-heading")
            ForEach(fields, id: \.key) { field in
                fieldRow(descriptor, field)
            }
        }
    }

    @ViewBuilder
    private func credentialsRows(_ descriptor: ProviderDescriptorDto) -> some View {
        if !descriptor.secretFields.isEmpty {
            groupHeading("Credentials", identifier: "\(descriptor.id).credentials-heading")
            ForEach(descriptor.secretFields, id: \.key) { field in
                secretRow(descriptor, field)
            }
        }
    }

    @ViewBuilder
    private func advancedRows(_ descriptor: ProviderDescriptorDto) -> some View {
        let fields = viewModel.visibleFields(descriptor, group: .advanced)
        if !fields.isEmpty {
            groupHeading("Advanced", identifier: "\(descriptor.id).advanced-heading")
            ForEach(fields, id: \.key) { field in
                fieldRow(descriptor, field)
            }
        }
    }

    private func groupHeading(_ text: String, identifier: String) -> some View {
        Text(text)
            .font(.headline)
            .accessibilityIdentifier(identifier)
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
                        viewModel.isTestResultGreen(providerId: descriptor.id)
                            ? Color.green
                            : Color.red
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
