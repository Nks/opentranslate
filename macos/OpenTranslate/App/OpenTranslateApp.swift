import AppKit
import SwiftUI

@main
struct OpenTranslateApp: App {
    @NSApplicationDelegateAdaptor private var appDelegate: OpenTranslateAppDelegate
    @State private var host: CoreHost?
    @State private var session: ProviderSessionModel?
    @State private var viewModel: MainViewModel?
    @State private var quickTranslateRuntime: QuickTranslateRuntime?
    @State private var quickTranslateController: QuickTranslateController?
    @State private var settingsBridge: SettingsDataBridge?
    @State private var historyViewModel: HistoryViewModel?
    @State private var documentsViewModel: DocumentsViewModel?
    @State private var trayVisibility = TrayVisibility()
    @State private var activationRelay = AppActivationRelay()
    @State private var mainRequest = MainWindowRequestPresenter()
    @State private var menuController: MenuBarController?
    @State private var startupFailure: String?

    var body: some Scene {
        MainWindowScene(presenter: mainRequest) {
            content
                .onAppear {
                    appDelegate.startOnce {
                        await self.start()
                    }
                }
        }

        Settings {
            if let settingsBridge {
                SettingsWindowView(
                    bridge: settingsBridge,
                    trustRechecker: quickTranslateController,
                    activationRelay: activationRelay
                )
            } else {
                ProgressView()
                    .frame(width: 520, height: 380)
            }
        }
        .defaultSize(width: 680, height: 520)
        .restorationBehavior(.disabled)

        Window("History", id: "history") {
            if let historyViewModel {
                HistoryView(viewModel: historyViewModel)
            } else {
                ProgressView()
                    .frame(width: 640, height: 480)
            }
        }
        .defaultSize(width: 640, height: 480)
        .restorationBehavior(.disabled)

        Window("Documents", id: "documents") {
            if let documentsViewModel {
                DocumentsView(viewModel: documentsViewModel)
            } else {
                ProgressView()
                    .frame(width: 760, height: 600)
            }
        }
        .defaultSize(width: 760, height: 600)
        .restorationBehavior(.disabled)

        MenuBarExtra(
            "OpenTranslate Desktop",
            systemImage: "character.bubble",
            isInserted: trayVisibility.insertionBinding
        ) {
            TrayMenuContent(controller: menuController)
        }
    }

    @ViewBuilder
    private var content: some View {
        if let viewModel {
            MainView(viewModel: viewModel)
        } else if let startupFailure {
            ContentUnavailableView {
                Label("Error", systemImage: "exclamationmark.triangle")
            } description: {
                Text(startupFailure)
            } actions: {
                Button("Quit OpenTranslate") {
                    NSApplication.shared.terminate(nil)
                }
            }
        } else {
            ProgressView()
                .frame(minWidth: 800, minHeight: 560)
        }
    }

    private func start() async {
        do {
            let madeHost = try CoreHost.makeDefault()
            host = madeHost
            let madeSession = ProviderSessionModel(core: madeHost.core)
            session = madeSession
            let madeMain = MainViewModel(session: madeSession)
            let startupSnapshot = try? await madeHost.core.settingsGet()
            trayVisibility.setVisible(startupSnapshot?.app.showTray ?? true)
            appDelegate.closeBehavior = startupSnapshot?.app.closeBehavior ?? .ask
            let startupShortcuts = startupSnapshot?.app.shortcuts
                ?? AppSettings.defaults().shortcuts
            let madeController = QuickTranslateController(
                core: madeHost.core,
                trust: SystemAccessibilityTrust(),
                promptStore: UserDefaultsAccessibilityPromptStore(),
                alerts: AppKitQuickTranslateAlerts(),
                keys: AppKitChordKeyMonitor(),
                platform: appGetPlatform()
            )
            quickTranslateController = madeController
            madeController.start(
                accelerator: startupShortcuts.quickTranslate,
                enabled: startupShortcuts.quickTranslateEnabled
            )
            let madeFocus = AppKitMainWindowFocus()
            quickTranslateRuntime = QuickTranslateRuntime(
                core: madeHost.core,
                clipboard: PasteboardQuickTranslateClipboard(pasteboard: SystemPasteboard()),
                controller: madeController,
                delivery: QuickTranslateDelivery(
                    focus: madeFocus,
                    request: mainRequest,
                    mainModel: madeMain
                ),
                activationRelay: activationRelay
            )
            madeHost.events.onShortcutReapply = { [weak madeController] accelerator, enabled in
                madeController?.applyFromSettings(accelerator: accelerator, enabled: enabled)
            }
            madeHost.events.onTrayVisibilityChange = { [weak trayVisibility] visible in
                trayVisibility?.setVisible(visible)
            }
            let madeDelegate = appDelegate
            madeHost.events.onCloseBehaviorChange = { [weak madeDelegate] text in
                madeDelegate?.closeBehavior = CloseBehavior(wireText: text)
            }
            documentsViewModel = DocumentsViewModel(
                session: madeSession,
                picker: SystemDocumentOpenPanel(folderStore: UserDefaultsLastPickedFolderStore()),
                revealer: SystemFolderRevealer()
            )
            let madeBridge = SettingsDataBridge(
                core: madeHost.core,
                picker: SystemJSONFilePicker(folderStore: UserDefaultsLastPickedFolderStore()),
                session: madeSession
            )
            settingsBridge = madeBridge
            historyViewModel = HistoryViewModel(
                core: madeHost.core,
                reopen: { [weak madeMain] entry in
                    Task {
                        await madeMain?.loadHistoryEntry(entry)
                    }
                }
            )
            menuController = MenuBarController(
                focus: madeFocus,
                core: madeHost.core,
                request: mainRequest,
                terminator: AppKitTerminator()
            )
            appDelegate.mainFocus = madeFocus
            appDelegate.mainRequest = mainRequest
            await madeSession.bootstrap()
            viewModel = madeMain
        } catch {
            startupFailure = formattedError(error).detail
        }
    }
}

private struct MainWindowScene<Content>: Scene where Content: View {
    let presenter: MainWindowRequestPresenter
    private let content: Content
    @Environment(\.openWindow) private var openWindow

    init(presenter: MainWindowRequestPresenter, @ViewBuilder content: () -> Content) {
        self.presenter = presenter
        self.content = content()
    }

    var body: some Scene {
        Window("OpenTranslate Desktop", id: "main") {
            content
        }
        .defaultSize(width: 960, height: 600)
        .onChange(of: presenter.requestCount) {
            MainActor.assumeIsolated {
                openWindow(id: "main")
            }
        }
    }
}
