import AppKit
import Foundation
import PaneSetMacCore

@MainActor
final class StatusBarController: NSObject {
    private let statusItem: NSStatusItem
    private let popover = NSPopover()
    private let preferences: PreferencesStore
    private let trayView: TrayPopoverView
    private var prefObserverId: UUID?

    var onAction: ((GlobalHotkeyAction) -> Void)?
    var onRestoreSnapshot: ((Int, SnapshotSummary) -> Void)?
    var onRefreshRequested: (() -> Void)?
    var onOpenSettings: (() -> Void)?
    var onQuit: (() -> Void)?

    private var latestState: TrayPopoverView.State

    init(preferences: PreferencesStore) {
        self.preferences = preferences
        self.statusItem = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
        self.latestState = TrayPopoverView.State(
            connected: false,
            accessibilityTrusted: false,
            snapshots: [],
            hotkeyStatuses: [:],
            palette: preferences.currentPalette,
            accessibility: preferences.accessibility
        )
        self.trayView = TrayPopoverView(state: latestState)
        super.init()

        if let button = statusItem.button {
            button.image = PaneSetMarkGeometry.makeTemplateStatusImage(size: 16)
            button.toolTip = "PaneSet"
            button.target = self
            button.action = #selector(togglePopover)
        }

        let vc = NSViewController()
        vc.view = trayView
        popover.contentViewController = vc
        popover.behavior = .transient

        trayView.onAction = { [weak self] action in
            self?.popover.performClose(nil)
            self?.onAction?(action)
        }
        trayView.onRestoreSnapshot = { [weak self] steps, snap in
            self?.popover.performClose(nil)
            self?.onRestoreSnapshot?(steps, snap)
        }
        trayView.onOpenAccessibilitySettings = {
            if let url = URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility") {
                NSWorkspace.shared.open(url)
            }
        }
        trayView.onRecheckStatus = { [weak self] in
            self?.onRefreshRequested?()
        }
        trayView.onOpenSettings = { [weak self] in
            self?.popover.performClose(nil)
            self?.onOpenSettings?()
        }
        trayView.onQuit = { [weak self] in
            self?.popover.performClose(nil)
            self?.onQuit?()
        }

        prefObserverId = preferences.addObserver { [weak self] in
            self?.applyThemeUpdate()
        }
    }

    deinit {
        if let id = prefObserverId {
            Task { @MainActor [preferences] in
                preferences.removeObserver(id)
            }
        }
    }

    func update(
        connected: Bool,
        accessibilityTrusted: Bool,
        snapshots: [SnapshotSummary],
        hotkeyStatuses: [GlobalHotkeyAction: HotkeyRegistrationStatus]
    ) {
        latestState = TrayPopoverView.State(
            connected: connected,
            accessibilityTrusted: accessibilityTrusted,
            snapshots: snapshots,
            hotkeyStatuses: hotkeyStatuses,
            palette: preferences.currentPalette,
            accessibility: preferences.accessibility
        )
        trayView.update(state: latestState)
        popover.contentSize = trayView.frame.size
    }

    private func applyThemeUpdate() {
        latestState.palette = preferences.currentPalette
        latestState.accessibility = preferences.accessibility
        trayView.update(state: latestState)
        popover.contentSize = trayView.frame.size
    }

    @objc private func togglePopover() {
        guard let button = statusItem.button else { return }
        if popover.isShown {
            popover.performClose(nil)
        } else {
            onRefreshRequested?()
            popover.contentSize = trayView.frame.size
            popover.show(relativeTo: button.bounds, of: button, preferredEdge: .minY)
        }
    }
}
