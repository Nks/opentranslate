import Foundation

final class CoreQuickTranslateEvents: QuickTranslateEvents {
    private let delivery: any QuickTranslateDelivering

    init(delivery: any QuickTranslateDelivering) {
        self.delivery = delivery
    }

    func onQuickTranslateText(text: String) {
        let delivery = self.delivery
        Task { @MainActor in
            delivery.deliver(text: text)
        }
    }
}
