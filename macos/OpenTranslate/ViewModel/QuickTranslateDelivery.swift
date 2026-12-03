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
final class QuickTranslateDelivery: QuickTranslateDelivering {
    private let focus: any MainWindowFocusing
    private let request: MainWindowRequestPresenter
    private let mainModel: MainViewModel

    init(
        focus: any MainWindowFocusing,
        request: MainWindowRequestPresenter,
        mainModel: MainViewModel
    ) {
        self.focus = focus
        self.request = request
        self.mainModel = mainModel
    }

    func deliver(text: String) {
        request.requestOpen()
        focus.focusMainWindow()
        mainModel.receiveQuickTranslateText(text)
    }
}
