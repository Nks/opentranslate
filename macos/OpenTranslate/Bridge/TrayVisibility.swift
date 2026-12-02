import Foundation
import Observation
import SwiftUI

@MainActor
@Observable
final class TrayVisibility {
    private(set) var visible = false

    func setVisible(_ newValue: Bool) {
        if visible != newValue {
            visible = newValue
        }
    }

    var insertionBinding: Binding<Bool> {
        Binding(
            get: { self.visible },
            set: { self.setVisible($0) }
        )
    }
}
