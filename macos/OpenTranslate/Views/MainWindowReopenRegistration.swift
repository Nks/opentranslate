import SwiftUI

struct MainWindowReopenRegistration: View {
    let reopener: MainWindowReopener
    @Environment(\.openWindow) private var openWindow

    var body: some View {
        Color.clear
            .frame(width: 0, height: 0)
            .onAppear {
                MainActor.assumeIsolated {
                    reopener.reopen = { [openWindow] in
                        openWindow(id: "main")
                    }
                }
            }
    }
}
