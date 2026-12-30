#if PHASEGLASS_SPARKLE
  import Combine
  import Sparkle
  import SwiftUI

  @MainActor final class AppUpdates: ObservableObject {
    private let controller = SPUStandardUpdaterController(
      startingUpdater: true, updaterDelegate: nil, userDriverDelegate: nil)
    private var updater: SPUUpdater { controller.updater }

    @Published private(set) var available = false
    @Published private(set) var checks = false
    @Published private(set) var installs = false

    init() {
      updater.publisher(for: \.canCheckForUpdates).assign(to: &$available)
      updater.publisher(for: \.automaticallyChecksForUpdates).assign(to: &$checks)
      updater.publisher(for: \.automaticallyDownloadsUpdates).assign(to: &$installs)
    }

    @ViewBuilder var menu: some View {
      Button("Check for Updates…") { self.updater.checkForUpdates() }.disabled(!available)
      Menu("Update Settings") {
        Toggle("Check Automatically", isOn: Binding(
          get: { self.checks },
          set: { self.updater.automaticallyChecksForUpdates = $0 }))
        Toggle("Install Automatically", isOn: Binding(
          get: { self.checks && self.installs },
          set: { self.updater.automaticallyDownloadsUpdates = $0 }))
          .disabled(!checks)
      }
    }
  }
#endif
