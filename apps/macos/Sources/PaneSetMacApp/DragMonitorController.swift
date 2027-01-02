import AppKit
import ApplicationServices
import Carbon
import CoreGraphics
import Foundation
import PaneSetMacCore

@MainActor
final class DragMonitorController {
    private struct HitWindowSnapshot {
        let windowId: WindowId
        let ownerPID: UInt32
        let initialBounds: Rect
    }

    private let preferences: PreferencesStore
    private let overlay: DragOverlayController
    private let toast: UndoToastController
    private let stateMachine = DragPlacementStateMachine()
    private let clientProvider: () -> PaneSetRPCClientProtocol?

    private var globalMonitors: [Any] = []
    private var localMonitors: [Any] = []
    private var cachedDisplays: [DisplayArea] = []
    private var trackedHit: HitWindowSnapshot?
    private var didHydrateDaemonContext: Bool = false

    var onPlacementCommitted: (() -> Void)?
    var onLiveGroupReplaced: ((LiveGroupInfo?) -> Void)?

    init(
        preferences: PreferencesStore,
        toast: UndoToastController,
        clientProvider: @escaping () -> PaneSetRPCClientProtocol?
    ) {
        self.preferences = preferences
        self.overlay = DragOverlayController(preferences: preferences)
        self.toast = toast
        self.clientProvider = clientProvider
    }

    func start() {
        stop()
        let mask: NSEvent.EventTypeMask = [
            .leftMouseDown,
            .leftMouseDragged,
            .leftMouseUp,
            .rightMouseDown,
            .flagsChanged,
            .scrollWheel,
            .keyDown,
        ]
        if let global = NSEvent.addGlobalMonitorForEvents(matching: mask, handler: { [weak self] event in
            Task { @MainActor in
                self?.handleEvent(event)
            }
        }) {
            globalMonitors.append(global)
        }
        if let local = NSEvent.addLocalMonitorForEvents(matching: mask, handler: { [weak self] event in
            self?.handleEvent(event)
            return event
        }) {
            localMonitors.append(local)
        }
    }

    func stop() {
        for monitor in globalMonitors {
            NSEvent.removeMonitor(monitor)
        }
        for monitor in localMonitors {
            NSEvent.removeMonitor(monitor)
        }
        globalMonitors.removeAll()
        localMonitors.removeAll()
        overlay.hide()
    }

    private func handleEvent(_ event: NSEvent) {
        switch event.type {
        case .leftMouseDown:
            handleLeftMouseDown(event)
        case .leftMouseDragged:
            handleLeftMouseDragged(event)
        case .leftMouseUp:
            handleLeftMouseUp(event)
        case .rightMouseDown:
            if stateMachine.isSessionActive {
                stateMachine.cancelBySecondaryClick()
                overlay.hide()
            }
        case .flagsChanged:
            handleFlagsChanged(event)
        case .scrollWheel:
            handleScrollWheel(event)
        case .keyDown:
            handleKeyDown(event)
        default:
            break
        }
    }

    private func handleLeftMouseDown(_ event: NSEvent) {
        guard preferences.dragEnabled else { return }
        // Why: sample displays and front-to-back CGWindowList in-process so ordinary mouse clicks
        // across macOS never perform synchronous IPC to panesetd.
        cachedDisplays = Self.localDisplayAreas()
        let pointer = currentCGPointerLocation()
        guard let hit = topmostStandardWindow(at: pointer),
              let display = displayContaining(pointer) ?? cachedDisplays.first
        else {
            trackedHit = nil
            didHydrateDaemonContext = false
            return
        }

        trackedHit = hit
        didHydrateDaemonContext = false
        let preDrag = PreDragSnapshot(
            bounds: hit.initialBounds,
            normalBounds: nil,
            displayId: display.id,
            maximized: false
        )
        stateMachine.beginDrag(
            windowId: hit.windowId,
            preDrag: preDrag,
            pointer: pointer,
            activeModifiers: Self.dragModifiers(from: event.modifierFlags),
            configuredModifier: preferences.dragModifier,
            dragEnabled: preferences.dragEnabled,
            display: display,
            gap: preferences.defaultGap
        )
    }

    private func handleLeftMouseDragged(_ event: NSEvent) {
        guard stateMachine.isSessionActive, let hit = trackedHit else { return }
        let pointer = currentCGPointerLocation()
        let liveBounds = queryCGWindowBounds(windowId: hit.windowId) ?? hit.initialBounds

        if !didHydrateDaemonContext,
           (liveBounds.x != hit.initialBounds.x || liveBounds.y != hit.initialBounds.y)
        {
            hydrateDaemonDragContext(for: hit)
        }

        guard let display = displayContaining(pointer) ?? cachedDisplays.first else {
            return
        }

        stateMachine.updateDrag(
            windowId: hit.windowId,
            windowBounds: liveBounds,
            pointer: pointer,
            activeModifiers: Self.dragModifiers(from: event.modifierFlags),
            configuredModifier: preferences.dragModifier,
            dragEnabled: preferences.dragEnabled,
            display: display,
            gap: preferences.defaultGap
        )
        syncOverlay(display: display)
    }

    private func hydrateDaemonDragContext(for hit: HitWindowSnapshot) {
        didHydrateDaemonContext = true
        guard let client = clientProvider(), let overview = try? client.overview() else {
            return
        }
        if !overview.displays.isEmpty {
            cachedDisplays = overview.displays
        }
        guard let daemonWin = overview.windows.first(where: { $0.id == hit.windowId }) else {
            return
        }
        let enrichedPreDrag = PreDragSnapshot(
            bounds: hit.initialBounds,
            normalBounds: daemonWin.normalBounds,
            displayId: daemonWin.displayId,
            maximized: daemonWin.maximized
        )
        stateMachine.enrichPreDrag(enrichedPreDrag)
        let activeGroup = try? client.liveGroupGet()
        stateMachine.configureReplacementSlots(
            sourceWindow: daemonWin,
            group: activeGroup,
            allWindows: overview.windows
        )
    }

    private func handleFlagsChanged(_ event: NSEvent) {
        guard stateMachine.isSessionActive else { return }
        let pointer = currentCGPointerLocation()
        guard let display = displayContaining(pointer) ?? cachedDisplays.first else {
            overlay.hide()
            return
        }
        stateMachine.updateModifiers(
            activeModifiers: Self.dragModifiers(from: event.modifierFlags),
            configuredModifier: preferences.dragModifier,
            dragEnabled: preferences.dragEnabled,
            pointer: pointer,
            display: display,
            gap: preferences.defaultGap
        )
        syncOverlay(display: display)
    }

    private func handleScrollWheel(_ event: NSEvent) {
        guard stateMachine.isOverlayVisible else { return }
        let delta = event.scrollingDeltaY
        guard abs(delta) > 0.5 else { return }
        let step = delta > 0 ? -1 : 1
        let pointer = currentCGPointerLocation()
        if stateMachine.stepTemplate(delta: step, pointer: pointer, gap: preferences.defaultGap),
           let display = displayContaining(pointer) ?? cachedDisplays.first
        {
            syncOverlay(display: display)
        }
    }

    private func handleKeyDown(_ event: NSEvent) {
        guard stateMachine.isSessionActive else { return }
        if Int(event.keyCode) == kVK_Escape {
            stateMachine.cancelByEscape()
            overlay.hide()
            return
        }
        if stateMachine.isOverlayVisible,
           let digit = HotkeyCombo.digitValue(for: UInt32(event.keyCode))
        {
            let pointer = currentCGPointerLocation()
            if stateMachine.selectTemplateByDigit(
                digit,
                isComposing: false,
                pointer: pointer,
                gap: preferences.defaultGap
            ),
               let display = displayContaining(pointer) ?? cachedDisplays.first
            {
                syncOverlay(display: display)
            }
        }
    }

    private func handleLeftMouseUp(_ event: NSEvent) {
        guard stateMachine.isSessionActive else { return }
        let pointer = currentCGPointerLocation()
        let currentDisplay = displayContaining(pointer)
        let decision = stateMachine.finishDrag(
            activeModifiers: Self.dragModifiers(from: event.modifierFlags),
            configuredModifier: preferences.dragModifier,
            dragEnabled: preferences.dragEnabled,
            pointer: pointer,
            currentDisplayId: currentDisplay?.id,
            currentWindowId: trackedHit?.windowId
        )
        overlay.hide()
        trackedHit = nil
        didHydrateDaemonContext = false

        switch decision {
        case .none, .passthrough, .cancelled:
            break
        case let .blocked(reason):
            toast.showWarning(
                message: reason.notice,
                actionTitle: nil,
                onDisplay: currentDisplay,
                onAction: nil
            )
        case let .commit(windowId, displayId, template, zoneIndex, _, preDrag):
            commitPlacement(
                windowId: windowId,
                displayId: displayId,
                template: template,
                zoneIndex: zoneIndex,
                preDrag: preDrag,
                display: currentDisplay
            )
        case let .replaceLiveGroupSlot(groupId, targetId, sourceId, slotIndex, guardValue, preDrag):
            commitLiveGroupReplacement(
                groupId: groupId,
                targetId: targetId,
                sourceId: sourceId,
                slotIndex: slotIndex,
                guardValue: guardValue,
                preDrag: preDrag,
                display: currentDisplay
            )
        }
    }

    private func commitPlacement(
        windowId: WindowId,
        displayId: DisplayId,
        template: ZoneTemplate,
        zoneIndex: Int,
        preDrag: PreDragSnapshot,
        display: DisplayArea?
    ) {
        guard let client = clientProvider() else { return }
        do {
            let report = try client.placeWindow(
                windowId: windowId,
                displayId: displayId,
                template: template,
                zoneIndex: zoneIndex,
                gap: preferences.defaultGap,
                preDrag: preDrag
            )
            if report.allSucceeded {
                let captions = LayoutCalculator.zoneCaptions(for: template)
                let caption = zoneIndex < captions.count ? captions[zoneIndex] : "分区 \(zoneIndex + 1)"
                let undoHint = preferences.settings.binding(for: .undoLastArrange).combo.compactDisplay
                toast.showUndoable(
                    message: "已投放至 \(template.label) · \(caption)",
                    undoKeyHint: undoHint,
                    onDisplay: display
                ) { [weak self] in
                    guard let client = self?.clientProvider() else { return }
                    _ = try? client.undo(steps: 1)
                    self?.onPlacementCommitted?()
                }
                onPlacementCommitted?()
            } else {
                let detail = report.outcomes.first(where: { !$0.success && !$0.message.isEmpty })?.message ?? report.notice
                showOperationWarning(detail: detail, display: display)
            }
        } catch {
            showOperationWarning(detail: error.localizedDescription, display: display)
        }
    }

    private func commitLiveGroupReplacement(
        groupId: UInt64,
        targetId: WindowId,
        sourceId: WindowId,
        slotIndex: Int,
        guardValue: ReplacementGuard,
        preDrag: PreDragSnapshot,
        display: DisplayArea?
    ) {
        guard let client = clientProvider() else { return }
        do {
            let updatedGroup = try client.liveGroupReplace(
                guard: guardValue,
                groupId: groupId,
                targetId: targetId,
                windowId: sourceId,
                preDrag: preDrag
            )
            let undoHint = preferences.settings.binding(for: .undoLastArrange).combo.compactDisplay
            toast.showUndoable(
                message: "已替换活组槽位 \(slotIndex + 1)",
                undoKeyHint: undoHint,
                onDisplay: display
            ) { [weak self] in
                guard let client = self?.clientProvider() else { return }
                _ = try? client.undo(steps: 1)
                self?.onPlacementCommitted?()
            }
            onLiveGroupReplaced?(updatedGroup)
            onPlacementCommitted?()
        } catch {
            showOperationWarning(detail: error.localizedDescription, display: display)
        }
    }

    private func showOperationWarning(detail: String, display: DisplayArea?) {
        let needsAx = !AXIsProcessTrusted() || detail.contains("辅助功能")
        toast.showWarning(
            message: detail,
            actionTitle: needsAx ? "打开辅助功能设置" : nil,
            onDisplay: display,
            onAction: needsAx ? {
                if let url = URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility") {
                    NSWorkspace.shared.open(url)
                }
            } : nil
        )
    }

    private func syncOverlay(display: DisplayArea) {
        if stateMachine.isOverlayVisible, let view = stateMachine.currentView {
            overlay.update(
                view: view,
                display: display,
                hitZoneIndex: stateMachine.hitZoneIndex,
                replacementSlots: stateMachine.replacementSlots,
                hitReplacementSlotIndex: stateMachine.hitReplacementSlotIndex,
                modifierLabel: preferences.dragModifier.displayLabel
            )
        } else {
            overlay.hide()
        }
    }

    private func displayContaining(_ point: Point) -> DisplayArea? {
        cachedDisplays.first { $0.bounds.contains(point) }
    }

    private func currentCGPointerLocation() -> Point {
        let loc = NSEvent.mouseLocation
        let primaryHeight = NSScreen.screens.first?.frame.height ?? 1080
        return Point(x: Int32(loc.x.rounded()), y: Int32((primaryHeight - loc.y).rounded()))
    }

    private func topmostStandardWindow(at pointer: Point) -> HitWindowSnapshot? {
        let ownPID = Int(ProcessInfo.processInfo.processIdentifier)
        guard let list = CGWindowListCopyWindowInfo(
            [.optionOnScreenOnly, .excludeDesktopElements],
            kCGNullWindowID
        ) as? [[String: Any]] else {
            return nil
        }

        for entry in list {
            guard let layer = entry[kCGWindowLayer as String] as? Int,
                  layer == 0,
                  let ownerPID = entry[kCGWindowOwnerPID as String] as? Int,
                  ownerPID > 0,
                  ownerPID != ownPID,
                  let windowNumber = entry[kCGWindowNumber as String] as? UInt64,
                  windowNumber > 0
            else {
                continue
            }
            if let alpha = entry[kCGWindowAlpha as String] as? Double, alpha <= 0.01 {
                continue
            }
            guard let boundsDict = entry[kCGWindowBounds as String] as? NSDictionary else {
                continue
            }
            var cgRect = CGRect.zero
            guard CGRectMakeWithDictionaryRepresentation(boundsDict, &cgRect) else {
                continue
            }
            let rect = Rect(
                x: Int32(cgRect.origin.x.rounded()),
                y: Int32(cgRect.origin.y.rounded()),
                width: Int32(cgRect.size.width.rounded()),
                height: Int32(cgRect.size.height.rounded())
            )
            guard rect.width >= 120, rect.height >= 80 else {
                continue
            }
            if rect.contains(pointer) {
                return HitWindowSnapshot(
                    windowId: windowNumber,
                    ownerPID: UInt32(ownerPID),
                    initialBounds: rect
                )
            }
        }
        return nil
    }

    private static func localDisplayAreas() -> [DisplayArea] {
        let screens = NSScreen.screens
        let primaryHeight = screens.first?.frame.height ?? 1080
        let numberKey = NSDeviceDescriptionKey("NSScreenNumber")

        return screens.enumerated().map { index, screen in
            let id = (screen.deviceDescription[numberKey] as? NSNumber)?.uint64Value ?? UInt64(index + 1)
            let frame = screen.frame
            let visible = screen.visibleFrame
            let bounds = Rect(
                x: Int32(frame.origin.x.rounded()),
                y: Int32((primaryHeight - (frame.origin.y + frame.size.height)).rounded()),
                width: Int32(frame.size.width.rounded()),
                height: Int32(frame.size.height.rounded())
            )
            let workArea = Rect(
                x: Int32(visible.origin.x.rounded()),
                y: Int32((primaryHeight - (visible.origin.y + visible.size.height)).rounded()),
                width: Int32(visible.size.width.rounded()),
                height: Int32(visible.size.height.rounded())
            )
            return DisplayArea(
                id: id,
                name: screen.localizedName,
                workArea: workArea,
                bounds: bounds,
                scaleFactor: Double(screen.backingScaleFactor),
                isPrimary: index == 0
            )
        }
    }

    private func queryCGWindowBounds(windowId: WindowId) -> Rect? {
        guard let wid = CGWindowID(exactly: windowId) else { return nil }
        guard let list = CGWindowListCopyWindowInfo(.optionIncludingWindow, wid) as? [[String: Any]],
              let first = list.first,
              let boundsDict = first[kCGWindowBounds as String] as? NSDictionary
        else {
            return nil
        }
        var rect = CGRect.zero
        guard CGRectMakeWithDictionaryRepresentation(boundsDict, &rect) else {
            return nil
        }
        return Rect(
            x: Int32(rect.origin.x.rounded()),
            y: Int32(rect.origin.y.rounded()),
            width: Int32(rect.size.width.rounded()),
            height: Int32(rect.size.height.rounded())
        )
    }

    static func dragModifiers(from flags: NSEvent.ModifierFlags) -> DragModifierMask {
        let masked = flags.intersection(.deviceIndependentFlagsMask)
        var result: DragModifierMask = []
        if masked.contains(.control) { result.insert(.control) }
        if masked.contains(.option) { result.insert(.option) }
        if masked.contains(.shift) { result.insert(.shift) }
        if masked.contains(.command) { result.insert(.command) }
        return result
    }
}
