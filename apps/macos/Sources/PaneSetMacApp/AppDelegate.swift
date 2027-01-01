import AppKit
import ApplicationServices
import Foundation
import PaneSetMacCore

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    private let preferences = PreferencesStore()
    private let mediaCache = AppIconAndThumbnailCache()
    private let hotkeyManager = GlobalHotkeyManager()
    private var supervisor: DaemonSupervisor?
    private var statusBar: StatusBarController?
    private var overviewPanel: OverviewPanelController?
    private var settingsWindow: SettingsWindowController?

    func applicationDidFinishLaunching(_ notification: Notification) {
        NSApp.setActivationPolicy(.accessory)

        let config = DaemonLaunchConfig.fromProcessEnvironment()
        let supervisor = DaemonSupervisor(config: config)
        self.supervisor = supervisor
        _ = try? supervisor.ensureRunning()

        let statusBar = StatusBarController(preferences: preferences)
        let overviewPanel = OverviewPanelController(preferences: preferences, mediaCache: mediaCache)
        let settingsWindow = SettingsWindowController(preferences: preferences, mediaCache: mediaCache)
        self.statusBar = statusBar
        self.overviewPanel = overviewPanel
        self.settingsWindow = settingsWindow

        hotkeyManager.onAction = { [weak self] action in
            self?.performAction(action)
        }
        _ = hotkeyManager.registerDefaults()

        statusBar.onAction = { [weak self] action in
            self?.performAction(action)
        }
        statusBar.onRestoreSnapshot = { [weak self] steps, _ in
            guard let client = self?.supervisor?.client else { return }
            _ = try? client.undo(steps: max(1, steps))
            self?.refreshStatus()
        }
        statusBar.onRefreshRequested = { [weak self] in
            self?.refreshStatus()
        }
        statusBar.onOpenSettings = { [weak self] in
            self?.refreshStatus()
            self?.settingsWindow?.show()
        }
        statusBar.onQuit = {
            NSApp.terminate(nil)
        }

        overviewPanel.onOpenSettings = { [weak self] in
            self?.refreshStatus()
            self?.settingsWindow?.show()
        }
        overviewPanel.onArrangementCommitted = { [weak self] _ in
            self?.refreshStatus()
        }

        settingsWindow.onRecheckPermissions = { [weak self] in
            self?.refreshStatus()
        }

        refreshStatus()
    }

    func applicationWillTerminate(_ notification: Notification) {
        hotkeyManager.unregisterAll()
        supervisor?.shutdownIfOwned()
    }

    private func refreshStatus() {
        guard let supervisor else { return }
        _ = try? supervisor.ensureRunning()

        let status = try? supervisor.client.status()
        let snapshots = (try? supervisor.client.listSnapshots()) ?? []
        let connected = status != nil
        let axTrusted = status?.capabilities.accessibilityTrusted ?? AXIsProcessTrusted()

        statusBar?.update(
            connected: connected,
            accessibilityTrusted: axTrusted,
            snapshots: snapshots,
            hotkeyStatuses: hotkeyManager.statuses
        )
        settingsWindow?.updateDiagnostics(
            accessibilityTrusted: axTrusted,
            hotkeyStatuses: hotkeyManager.statuses
        )
    }

    private func performAction(_ action: GlobalHotkeyAction) {
        guard let supervisor else { return }
        _ = try? supervisor.ensureRunning()
        let client = supervisor.client

        switch action {
        case .currentScreenSelect:
            if overviewPanel?.isVisible == true {
                overviewPanel?.dismiss(restorePreviousFocus: true)
            } else {
                overviewPanel?.present(client: client, scope: .currentDisplay)
            }
        case .openOverview:
            if overviewPanel?.isVisible == true {
                overviewPanel?.dismiss(restorePreviousFocus: true)
            } else {
                overviewPanel?.present(client: client, scope: .all)
            }
        case .arrangeCurrentScreen:
            _ = try? client.arrangeScreen(displayId: nil, kind: .automatic, gap: nil, fallbackDisplay: nil)
            refreshStatus()
        case .arrangeMruTwo:
            _ = try? client.arrangeMru(count: 2, displayId: nil, kind: .columns, gap: nil)
            refreshStatus()
        case .undoLastArrange:
            _ = try? client.undo(steps: 1)
            refreshStatus()
        }
    }
}
