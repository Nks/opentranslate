import AppKit
import UniformTypeIdentifiers

protocol CredentialsFilePicking: Sendable {
    @MainActor func pickJSONPath() -> String?
}

struct SystemJSONFilePicker: CredentialsFilePicking {
    let folderStore: any LastPickedFolderStoring

    init(folderStore: LastPickedFolderStoring) {
        self.folderStore = folderStore
    }

    @MainActor
    func pickJSONPath() -> String? {
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [UTType.json]
        panel.allowsMultipleSelection = false
        panel.canChooseDirectories = false
        panel.canChooseFiles = true
        panel.directoryURL = folderStore.rememberedFolderURL()
        guard panel.runModal() == .OK, let pickedURL = panel.url else {
            return nil
        }
        folderStore.rememberFolder(of: pickedURL)
        return pickedURL.path
    }
}
