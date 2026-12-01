import AppKit
import UniformTypeIdentifiers

protocol CredentialsFilePicking: Sendable {
    @MainActor func pickJSONPath() -> String?
}

struct SystemJSONFilePicker: CredentialsFilePicking {
    @MainActor
    func pickJSONPath() -> String? {
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [UTType.json]
        panel.allowsMultipleSelection = false
        panel.canChooseDirectories = false
        panel.canChooseFiles = true
        guard panel.runModal() == .OK else {
            return nil
        }
        return panel.url?.path
    }
}
