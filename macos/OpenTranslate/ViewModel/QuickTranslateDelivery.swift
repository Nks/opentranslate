import Foundation

@MainActor
protocol MainWindowFocusing: AnyObject, Sendable {
    func focusMainWindow()
}

@MainActor
protocol QuickTranslateDelivering: AnyObject, Sendable {
    func deliver(text: String)
}

@MainActor
final class MainWindowReopener {
    var reopen: (() -> Void)?
}

@MainActor
final class QuickTranslateDelivery: QuickTranslateDelivering {
    private let focus: any MainWindowFocusing
    private let mainModel: MainViewModel

    init(focus: any MainWindowFocusing, mainModel: MainViewModel) {
        self.focus = focus
        self.mainModel = mainModel
    }

    func deliver(text: String) {
        focus.focusMainWindow()
        mainModel.receiveQuickTranslateText(text)
    }
}
