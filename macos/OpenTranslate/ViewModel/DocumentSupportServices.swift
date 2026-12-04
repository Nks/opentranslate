import AppKit
import UniformTypeIdentifiers

protocol DocumentPicking: Sendable {
    @MainActor func pickDocumentPath(formats: [String]) -> String?
}

protocol DocumentRevealing: Sendable {
    @MainActor func reveal(path: String)
}

@MainActor
final class DocumentPanelFilterController: NSObject {
    static let supportedTitle = "Supported documents"
    static let allFilesTitle = "All Files"

    private let panel: NSOpenPanel
    private let supportedTypes: [UTType]
    private let popup = NSPopUpButton(
        frame: NSRect(x: 0, y: 0, width: 220, height: 24),
        pullsDown: false
    )

    init(panel: NSOpenPanel, supportedTypes: [UTType]) {
        self.panel = panel
        self.supportedTypes = supportedTypes
        super.init()
        popup.addItems(withTitles: [Self.supportedTitle, Self.allFilesTitle])
        popup.target = self
        popup.action = #selector(filterChanged(_:))
        applySupported(true)
    }

    var accessoryView: NSView {
        popup.sizeToFit()
        let padding: CGFloat = 12
        let popupFrame = popup.frame
        let container = NSView(
            frame: NSRect(
                x: 0,
                y: 0,
                width: popupFrame.width + padding * 2,
                height: popupFrame.height + padding * 2
            )
        )
        popup.frame = NSRect(
            x: padding,
            y: padding,
            width: popupFrame.width,
            height: popupFrame.height
        )
        container.addSubview(popup)
        return container
    }

    @objc private func filterChanged(_ sender: NSPopUpButton) {
        applySupported(sender.indexOfSelectedItem == 0)
    }

    private func applySupported(_ supported: Bool) {
        panel.allowedContentTypes = supported ? supportedTypes : []
    }
}

struct SystemDocumentOpenPanel: DocumentPicking {
    let folderStore: any LastPickedFolderStoring

    init(folderStore: LastPickedFolderStoring) {
        self.folderStore = folderStore
    }

    @MainActor
    func pickDocumentPath(formats: [String]) -> String? {
        let panel = NSOpenPanel()
        panel.allowsMultipleSelection = false
        panel.canChooseDirectories = false
        panel.canChooseFiles = true
        panel.directoryURL = folderStore.rememberedFolderURL()
        var seenIdentifiers = Set<String>()
        let supportedTypes = formats
            .map { format in
                format.hasPrefix(".") ? String(format.dropFirst()) : format
            }
            .compactMap { `extension` in UTType(filenameExtension: `extension`) }
            .filter { type in seenIdentifiers.insert(type.identifier).inserted }
        var controller: DocumentPanelFilterController?
        if !supportedTypes.isEmpty {
            controller = DocumentPanelFilterController(panel: panel, supportedTypes: supportedTypes)
            panel.accessoryView = controller?.accessoryView
        }
        let response = withExtendedLifetime(controller) {
            panel.runModal()
        }
        guard response == .OK, let pickedURL = panel.url else {
            return nil
        }
        folderStore.rememberFolder(of: pickedURL)
        return pickedURL.path
    }
}

struct SystemFolderRevealer: DocumentRevealing {
    @MainActor
    func reveal(path: String) {
        NSWorkspace.shared.activateFileViewerSelecting([URL(fileURLWithPath: path)])
    }
}
