import Foundation

enum MainWindowCloseChoice {
    case hide
    case quit
    case cancel

    var closeBehavior: CloseBehavior? {
        switch self {
        case .hide:
            return .hide
        case .quit:
            return .quit
        case .cancel:
            return nil
        }
    }
}

@MainActor
protocol MainWindowHiding: AnyObject {
    func hideMainWindow()
}

@MainActor
protocol CloseChoicePresenting: AnyObject {
    func presentChoices(onResponse: @escaping @MainActor (MainWindowCloseChoice, Bool) -> Void)
}

@MainActor
protocol CloseBehaviorPersisting: AnyObject {
    func persistCloseBehavior(_ behavior: CloseBehavior) async
}

@MainActor
final class MainWindowCloseCoordinator {
    private let core: CoreObjectProtocol
    private let trayVisibility: TrayVisibility
    private let hider: any MainWindowHiding
    private let alerts: any CloseChoicePresenting
    private let persister: any CloseBehaviorPersisting
    private let terminator: any AppTerminating

    private(set) var isQuitting = false

    init(
        core: CoreObjectProtocol,
        trayVisibility: TrayVisibility,
        hider: any MainWindowHiding,
        alerts: any CloseChoicePresenting,
        persister: any CloseBehaviorPersisting,
        terminator: any AppTerminating
    ) {
        self.core = core
        self.trayVisibility = trayVisibility
        self.hider = hider
        self.alerts = alerts
        self.persister = persister
        self.terminator = terminator
    }

    func markQuitting() {
        isQuitting = true
    }

    func decideClose() -> Bool {
        switch core.windowCloseDecision(
            isQuitting: isQuitting,
            trayActive: trayVisibility.visible
        ) {
        case .allow:
            return true
        case .hide:
            hider.hideMainWindow()
            return false
        case .ask:
            alerts.presentChoices { [weak self] choice, remember in
                Task {
                    await self?.respond(choice: choice, remember: remember)
                }
            }
            return false
        }
    }

    func respond(choice: MainWindowCloseChoice, remember: Bool) async {
        if remember, let behavior = choice.closeBehavior {
            await persister.persistCloseBehavior(behavior)
        }
        switch choice {
        case .quit:
            markQuitting()
            terminator.terminateApplication()
        case .hide:
            hider.hideMainWindow()
        case .cancel:
            break
        }
    }
}
