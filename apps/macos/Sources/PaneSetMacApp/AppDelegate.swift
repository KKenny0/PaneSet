import AppKit
import ApplicationServices
import Darwin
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
    private var undoToast: UndoToastController?
    private var dragMonitor: DragMonitorController?
    private var liveGroupChrome: LiveGroupChromeController?
    private var stageOutputWindow: StageOutputWindowController?
    private var prefObserverId: UUID?
    private var signalSources: [DispatchSourceSignal] = []

    func applicationDidFinishLaunching(_ notification: Notification) {
        NSApp.setActivationPolicy(.accessory)
        installTerminationSignalHandlers()
        installMainMenu()

        let config = DaemonLaunchConfig.fromProcessEnvironment()
        let supervisor = DaemonSupervisor(config: config)
        self.supervisor = supervisor
        _ = try? supervisor.ensureRunning()

        let undoToast = UndoToastController(preferences: preferences)
        let statusBar = StatusBarController(preferences: preferences)
        let overviewPanel = OverviewPanelController(preferences: preferences, mediaCache: mediaCache)
        let settingsWindow = SettingsWindowController(
            settings: preferences.settings,
            paletteProvider: { [preferences] in preferences.currentPalette },
            accessibilityProvider: { [preferences] in preferences.accessibility },
            screenCaptureAuthorizedProvider: { [mediaCache] in mediaCache.isScreenCaptureAuthorized },
            requestScreenCaptureHandler: { [mediaCache] in mediaCache.requestScreenCaptureAuthorizationByUser() }
        )
        let dragMonitor = DragMonitorController(
            preferences: preferences,
            toast: undoToast,
            clientProvider: { [weak self] in
                guard let supervisor = self?.supervisor else { return nil }
                _ = try? supervisor.ensureRunning()
                return supervisor.client
            }
        )
        let liveGroupChrome = LiveGroupChromeController(
            preferences: preferences,
            toast: undoToast,
            clientProvider: { [weak self] in
                guard let supervisor = self?.supervisor else { return nil }
                _ = try? supervisor.ensureRunning()
                return supervisor.client
            }
        )
        let stageOutputWindow = StageOutputWindowController(mediaCache: mediaCache)

        self.undoToast = undoToast
        self.statusBar = statusBar
        self.overviewPanel = overviewPanel
        self.settingsWindow = settingsWindow
        self.dragMonitor = dragMonitor
        self.liveGroupChrome = liveGroupChrome
        self.stageOutputWindow = stageOutputWindow

        let disableGlobalHotkeys = ProcessInfo.processInfo.environment["PANESET_DISABLE_GLOBAL_HOTKEYS"] == "1"

        hotkeyManager.onAction = { [weak self] action in
            self?.performAction(action)
        }
        if !disableGlobalHotkeys {
            _ = hotkeyManager.register(preferences.settings.bindings)
        }

        statusBar.setVisible(preferences.showMenuBarIcon)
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
            self?.openSettingsWindow()
        }
        statusBar.onExitStage = { [weak self] in
            self?.exitStageMode()
        }
        statusBar.onQuit = {
            NSApp.terminate(nil)
        }

        overviewPanel.onOpenSettings = { [weak self] in
            self?.openSettingsWindow()
        }
        overviewPanel.onStageStartRequested = { [weak self] allowIds in
            self?.enterStageMode(allow: allowIds)
        }
        stageOutputWindow.onExitRequested = { [weak self] in
            self?.exitStageMode()
        }
        overviewPanel.onArrangementCommitted = { [weak self] report, display in
            guard let self else { return }
            self.refreshStatus()
            if report.allSucceeded {
                self.showUndoToast(message: report.notice.isEmpty ? "已完成窗口排布" : report.notice, display: display)
            }
        }
        overviewPanel.onLiveGroupReplaced = { [weak self] updatedGroup, display in
            guard let self else { return }
            self.liveGroupChrome?.update(group: updatedGroup)
            self.refreshStatus()
            self.showUndoToast(message: "已替换活组槽位", display: display)
        }

        dragMonitor.onPlacementCommitted = { [weak self] in
            self?.refreshStatus()
        }
        dragMonitor.onLiveGroupReplaced = { [weak self] updatedGroup in
            self?.liveGroupChrome?.update(group: updatedGroup)
            self?.refreshStatus()
        }
        liveGroupChrome.onGroupChanged = { [weak self] in
            self?.refreshStatus()
        }

        settingsWindow.onBindingsChanged = { [weak self] in
            guard let self else { return }
            if !disableGlobalHotkeys {
                _ = self.hotkeyManager.register(self.preferences.settings.bindings)
            }
            self.refreshStatus()
        }
        settingsWindow.onSettingsChanged = { [weak self] in
            guard let self else { return }
            self.statusBar?.setVisible(self.preferences.showMenuBarIcon)
            self.refreshStatus()
        }
        settingsWindow.onRecheckPermissions = { [weak self] in
            self?.refreshStatus()
        }

        prefObserverId = preferences.addObserver { [weak self] in
            self?.settingsWindow?.render()
        }

        if !disableGlobalHotkeys {
            dragMonitor.start()
        }
        refreshStatus()
    }

    func applicationWillTerminate(_ notification: Notification) {
        for source in signalSources {
            source.cancel()
        }
        signalSources.removeAll()
        dragMonitor?.stop()
        liveGroupChrome?.hideAll()
        if stageOutputWindow?.isActive == true {
            stageOutputWindow?.stopAndClose(exitDaemonStage: true)
        } else if let stage = try? supervisor?.client.stageStatus(), stage.phase != .idle {
            _ = try? supervisor?.client.stageExit()
        }
        undoToast?.dismiss()
        hotkeyManager.unregisterAll()
        supervisor?.shutdownIfOwned()
    }

    private func enterStageMode(allow: [WindowId]) {
        guard let supervisor, !allow.isEmpty else { return }
        _ = try? supervisor.ensureRunning()
        let client = supervisor.client
        do {
            let check = try client.stageCheck(allow: allow)
            guard check.watchdogReady else {
                undoToast?.showWarning(
                    message: "看门狗保护未就绪，已取消进入演示",
                    actionTitle: nil,
                    onDisplay: nil,
                    onAction: nil
                )
                refreshStatus()
                return
            }
            let status = try client.stageEnter(allow: allow)
            guard !status.sources.isEmpty else {
                _ = try? client.stageExit()
                undoToast?.showWarning(
                    message: "未获取到可采集的演示窗口身份",
                    actionTitle: nil,
                    onDisplay: nil,
                    onAction: nil
                )
                refreshStatus()
                return
            }
            stageOutputWindow?.present(sources: status.sources, client: client)
            refreshStatus()
        } catch {
            undoToast?.showWarning(
                message: error.localizedDescription,
                actionTitle: nil,
                onDisplay: nil,
                onAction: nil
            )
            refreshStatus()
        }
    }

    private func exitStageMode() {
        stageOutputWindow?.stopAndClose(exitDaemonStage: false)
        if let client = supervisor?.client {
            do {
                _ = try client.stageExit()
            } catch {
                undoToast?.showWarning(
                    message: "退出演示未完成，请在恢复权限后重试：\(error.localizedDescription)",
                    actionTitle: nil,
                    onDisplay: nil,
                    onAction: nil
                )
            }
        }
        refreshStatus()
    }

    private func installTerminationSignalHandlers() {
        // Why: POSIX SIGTERM/SIGINT otherwise bypasses NSApp.terminate and orphans panesetd.
        for sig in [SIGTERM, SIGINT] {
            Darwin.signal(sig, SIG_IGN)
            let source = DispatchSource.makeSignalSource(signal: sig, queue: .main)
            source.setEventHandler {
                NSApp.terminate(nil)
            }
            source.resume()
            signalSources.append(source)
        }
    }

    private func installMainMenu() {
        let mainMenu = NSMenu()
        let appItem = NSMenuItem()
        let appMenu = NSMenu()
        let settingsItem = NSMenuItem(
            title: "偏好设置…",
            action: #selector(handleOpenSettingsMenu),
            keyEquivalent: ","
        )
        settingsItem.target = self
        appMenu.addItem(settingsItem)
        appMenu.addItem(.separator())
        let saveReviewItem = NSMenuItem(
            title: "保存审阅布局…",
            action: #selector(handleSaveReviewBundleMenu),
            keyEquivalent: "s"
        )
        saveReviewItem.keyEquivalentModifierMask = [.command, .shift]
        saveReviewItem.target = self
        appMenu.addItem(saveReviewItem)
        let restoreReviewItem = NSMenuItem(
            title: "恢复审阅布局…",
            action: #selector(handleRestoreReviewBundleMenu),
            keyEquivalent: "o"
        )
        restoreReviewItem.keyEquivalentModifierMask = [.command, .shift]
        restoreReviewItem.target = self
        appMenu.addItem(restoreReviewItem)
        appMenu.addItem(.separator())
        let quitItem = NSMenuItem(
            title: "退出 PaneSet",
            action: #selector(NSApplication.terminate(_:)),
            keyEquivalent: "q"
        )
        appMenu.addItem(quitItem)
        appItem.submenu = appMenu
        mainMenu.addItem(appItem)
        NSApp.mainMenu = mainMenu
    }

    @objc private func handleOpenSettingsMenu() {
        openSettingsWindow()
    }

    @objc private func handleSaveReviewBundleMenu() {
        guard let supervisor else { return }
        _ = try? supervisor.ensureRunning()
        let client = supervisor.client
        do {
            let overview = try client.overview()
            let eligible = overview.windows.filter { !$0.minimized && !$0.elevated && !$0.hiddenByPaneset }
            let targetIds = Array(eligible.prefix(2).map(\.id))
            guard targetIds.count >= 2 else {
                undoToast?.showWarning(
                    message: "至少需要 2 扇可用窗口才可保存审阅布局",
                    actionTitle: nil,
                    onDisplay: nil,
                    onAction: nil
                )
                return
            }
            let displayId = eligible.first?.displayId
            let bundle = try client.prepareReview(
                windowIds: targetIds,
                displayId: displayId,
                layout: preferences.defaultArrangement,
                gap: preferences.defaultGap
            )
            let panel = NSSavePanel()
            panel.nameFieldStringValue = "PaneSet.paneset-review.json"
            panel.canCreateDirectories = true
            guard panel.runModal() == .OK, let url = panel.url else { return }
            let encoder = JSONEncoder()
            encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
            try encoder.encode(bundle).write(to: url, options: .atomic)
            showUndoToast(message: "已保存审阅布局（不含窗口标题与内容）", display: nil)
        } catch {
            undoToast?.showWarning(
                message: error.localizedDescription,
                actionTitle: nil,
                onDisplay: nil,
                onAction: nil
            )
        }
    }

    @objc private func handleRestoreReviewBundleMenu() {
        guard let supervisor else { return }
        _ = try? supervisor.ensureRunning()
        let panel = NSOpenPanel()
        panel.canChooseFiles = true
        panel.canChooseDirectories = false
        panel.allowsMultipleSelection = false
        guard panel.runModal() == .OK, let url = panel.url else { return }
        do {
            let data = try Data(contentsOf: url)
            let bundle = try JSONDecoder().decode(ReviewBundle.self, from: data)
            let report = try supervisor.client.restoreReview(bundle: bundle)
            refreshStatus()
            if report.allSucceeded {
                showUndoToast(message: report.notice.isEmpty ? "已恢复审阅布局" : report.notice, display: nil)
            } else {
                undoToast?.showWarning(
                    message: report.notice,
                    actionTitle: nil,
                    onDisplay: nil,
                    onAction: nil
                )
            }
        } catch {
            undoToast?.showWarning(
                message: error.localizedDescription,
                actionTitle: nil,
                onDisplay: nil,
                onAction: nil
            )
        }
    }

    private func openSettingsWindow() {
        refreshStatus()
        settingsWindow?.show()
    }

    private func showUndoToast(message: String, display: DisplayArea?) {
        let undoHint = preferences.settings.binding(for: .undoLastArrange).combo.compactDisplay
        undoToast?.showUndoable(
            message: message,
            undoKeyHint: undoHint,
            onDisplay: display
        ) { [weak self] in
            guard let client = self?.supervisor?.client else { return }
            _ = try? client.undo(steps: 1)
            self?.refreshStatus()
        }
    }

    private func refreshStatus() {
        guard let supervisor else { return }
        _ = try? supervisor.ensureRunning()

        let status = try? supervisor.client.status()
        let snapshots = (try? supervisor.client.listSnapshots()) ?? []
        let stageStatus = try? supervisor.client.stageStatus()
        let connected = status != nil
        let axTrusted = status?.capabilities.accessibilityTrusted ?? AXIsProcessTrusted()
        let stageActive = (stageStatus?.phase == .active || stageStatus?.phase == .recoveryPending)
            || (stageOutputWindow?.isActive == true)

        statusBar?.update(
            connected: connected,
            accessibilityTrusted: axTrusted,
            stageActive: stageActive,
            snapshots: snapshots,
            bindings: preferences.settings.bindings,
            hotkeyStatuses: hotkeyManager.statuses
        )
        settingsWindow?.updateDiagnostics(
            connected: connected,
            daemonVersion: status?.version ?? "0.4.0-alpha.1",
            accessibilityTrusted: axTrusted,
            hotkeyStatuses: hotkeyManager.statuses
        )
        liveGroupChrome?.refresh()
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
            if let report = try? client.arrangeScreen(
                displayId: nil,
                kind: preferences.defaultArrangement,
                gap: preferences.defaultGap,
                fallbackDisplay: nil
            ), report.allSucceeded {
                showUndoToast(message: report.notice.isEmpty ? "已排布当前屏幕" : report.notice, display: nil)
            }
            refreshStatus()
        case .arrangeMruTwo:
            if let report = try? client.arrangeMru(
                count: 2,
                displayId: nil,
                kind: .columns,
                gap: preferences.defaultGap
            ), report.allSucceeded {
                showUndoToast(message: report.notice.isEmpty ? "已并排最近两窗" : report.notice, display: nil)
            }
            refreshStatus()
        case .undoLastArrange:
            _ = try? client.undo(steps: 1)
            refreshStatus()
        }
    }
}
