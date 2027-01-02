import AppKit
import CoreGraphics
import Foundation
import PaneSetMacCore

@MainActor
final class LiveGroupChromeController: NSObject {
    private let preferences: PreferencesStore
    private let toast: UndoToastController
    private let clientProvider: () -> PaneSetRPCClientProtocol?

    private var activeGroup: LiveGroupInfo?
    private var seamPanels: [SeamHandlePanel] = []
    private let readoutPanel: NSPanel
    private let toolbarPanel: NSPanel
    private var parkedToolbarOriginByGroupId: [UInt64: CGPoint] = [:]
    private var hoverActionCaption: String?
    private var lastStreamSentAt: TimeInterval = 0
    private var prefObserverId: UUID?

    var onGroupChanged: (() -> Void)?

    init(
        preferences: PreferencesStore,
        toast: UndoToastController,
        clientProvider: @escaping () -> PaneSetRPCClientProtocol?
    ) {
        self.preferences = preferences
        self.toast = toast
        self.clientProvider = clientProvider

        self.readoutPanel = NSPanel(
            contentRect: NSRect(x: 0, y: 0, width: 220, height: 34),
            styleMask: [.borderless, .nonactivatingPanel],
            backing: .buffered,
            defer: false
        )
        self.toolbarPanel = NSPanel(
            contentRect: NSRect(x: 0, y: 0, width: 420, height: 42),
            styleMask: [.borderless, .nonactivatingPanel],
            backing: .buffered,
            defer: false
        )
        super.init()

        configureFloatingPanel(readoutPanel, ignoresMouse: true)
        configureFloatingPanel(toolbarPanel, ignoresMouse: false)

        prefObserverId = preferences.addObserver { [weak self] in
            self?.renderCurrentGroup()
        }
        NSWorkspace.shared.notificationCenter.addObserver(
            self,
            selector: #selector(handleWorkspaceActivated),
            name: NSWorkspace.didActivateApplicationNotification,
            object: nil
        )
    }

    deinit {
        if let id = prefObserverId {
            Task { @MainActor [preferences] in
                preferences.removeObserver(id)
            }
        }
    }

    @objc private func handleWorkspaceActivated() {
        refresh()
    }

    func refresh() {
        guard let client = clientProvider() else {
            update(group: nil)
            return
        }
        let group = try? client.liveGroupGet()
        update(group: group)
    }

    func update(group: LiveGroupInfo?) {
        activeGroup = group
        if group == nil {
            hideAll()
            return
        }
        renderCurrentGroup()
    }

    func hideAll() {
        for panel in seamPanels {
            panel.orderOut(nil)
        }
        seamPanels.removeAll()
        readoutPanel.orderOut(nil)
        toolbarPanel.orderOut(nil)
    }

    private func configureFloatingPanel(_ panel: NSPanel, ignoresMouse: Bool) {
        panel.isFloatingPanel = true
        panel.becomesKeyOnlyIfNeeded = true
        panel.level = .floating
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .ignoresCycle]
        panel.backgroundColor = .clear
        panel.isOpaque = false
        panel.hasShadow = !ignoresMouse
        panel.ignoresMouseEvents = ignoresMouse
    }

    private func renderCurrentGroup() {
        guard let group = activeGroup else {
            hideAll()
            return
        }
        renderSeams(for: group)
        renderToolbar(for: group)
    }

    private func renderSeams(for group: LiveGroupInfo) {
        let palette = preferences.currentPalette
        while seamPanels.count > group.seams.count {
            let extra = seamPanels.removeLast()
            extra.orderOut(nil)
        }
        while seamPanels.count < group.seams.count {
            let panel = SeamHandlePanel()
            configureFloatingPanel(panel, ignoresMouse: false)
            seamPanels.append(panel)
        }

        let primaryHeight = NSScreen.screens.first?.frame.height ?? 1080
        let seamWidth = max(12, min(16, CGFloat(group.gap)))

        for (idx, seam) in group.seams.enumerated() {
            let panel = seamPanels[idx]
            let frameX = CGFloat(seam.x) - seamWidth * 0.5
            let appKitOriginY = primaryHeight - CGFloat(seam.y + seam.height)
            let frame = NSRect(x: frameX, y: appKitOriginY, width: seamWidth, height: CGFloat(seam.height))
            panel.setFrame(frame, display: false)
            panel.configure(
                seamIndex: seam.index,
                palette: palette,
                onDragMoved: { [weak self] pointerX, pointerY in
                    self?.handleSeamDrag(seamIndex: seam.index, pointerX: pointerX, pointerY: pointerY, commit: false)
                },
                onDragEnded: { [weak self] pointerX, pointerY in
                    self?.handleSeamDrag(seamIndex: seam.index, pointerX: pointerX, pointerY: pointerY, commit: true)
                }
            )
            if !panel.isVisible {
                panel.orderFrontRegardless()
            }
        }
    }

    private func handleSeamDrag(seamIndex: Int, pointerX: Int32, pointerY: Int32, commit: Bool) {
        guard let group = activeGroup,
              let preview = LiveGroupCalculator.previewSeam(
                  group: group,
                  seamIndex: seamIndex,
                  pointerX: pointerX
              )
        else {
            if commit {
                readoutPanel.orderOut(nil)
            }
            return
        }

        if seamIndex < seamPanels.count {
            let seamPanel = seamPanels[seamIndex]
            var frame = seamPanel.frame
            frame.origin.x = CGFloat(preview.seamX) - frame.width * 0.5
            seamPanel.setFrame(frame, display: false)
        }

        if commit {
            readoutPanel.orderOut(nil)
            guard let client = clientProvider() else { return }
            if let (_, updated) = try? client.liveGroupResize(
                seamIndex: seamIndex,
                ratioBps: preview.ratioBps,
                commit: true
            ) {
                update(group: updated)
                onGroupChanged?()
            }
        } else {
            showReadoutBadge(preview: preview, pointerY: pointerY)
            let now = ProcessInfo.processInfo.systemUptime
            if now - lastStreamSentAt >= 0.025 {
                lastStreamSentAt = now
                if let client = clientProvider() {
                    _ = try? client.liveGroupResize(
                        seamIndex: seamIndex,
                        ratioBps: preview.ratioBps,
                        commit: false
                    )
                }
            }
        }
    }

    private func showReadoutBadge(preview: LiveGroupSeamPreview, pointerY: Int32) {
        let palette = preferences.currentPalette
        let acc = preferences.accessibility

        let text = preview.detentLabel.map { "\(preview.readoutText)  ·  \($0)" } ?? preview.readoutText
        let font = NSFont.monospacedDigitSystemFont(ofSize: 12, weight: .semibold)
        let textWidth = ceil((text as NSString).size(withAttributes: [.font: font]).width)
        let width = max(180, textWidth + 28)
        let height: CGFloat = 32

        let primaryHeight = NSScreen.screens.first?.frame.height ?? 1080
        let cgX = CGFloat(preview.seamX) - width * 0.5
        let cgY = CGFloat(pointerY) - 48
        let appKitY = primaryHeight - (cgY + height)
        readoutPanel.setFrame(NSRect(x: cgX, y: appKitY, width: width, height: height), display: false)

        let bounds = NSRect(origin: .zero, size: NSSize(width: width, height: height))
        let root = FlippedView(frame: bounds)
        let canvas = JoinedPanelsCanvasView(frame: bounds)
        canvas.panelFillColor = preferences.effectivePanelFillColor()
        canvas.borderColor = NSColor(rgbaHex: preview.detentLabel != nil ? palette.accent : palette.effectiveBorderColor(accessibility: acc))
        canvas.panels = [JoinedPanelSpec(rect: bounds.insetBy(dx: 0.5, dy: 0.5), cornerRadius: 10)]
        canvas.joints = []
        root.addSubview(canvas)

        let label = NSTextField(labelWithString: text)
        label.alignment = .center
        label.font = font
        label.textColor = NSColor(rgbaHex: preview.detentLabel != nil ? palette.accent : palette.fg)
        label.frame = NSRect(x: 8, y: 7, width: width - 16, height: 18)
        root.addSubview(label)

        readoutPanel.contentView = root
        if !readoutPanel.isVisible {
            readoutPanel.orderFrontRegardless()
        }
    }

    private func renderToolbar(for group: LiveGroupInfo) {
        let palette = preferences.currentPalette
        let acc = preferences.accessibility

        let statusWidth: CGFloat = 172
        let jointWidth: CGFloat = CGFloat(PaneSetTokens.Shape.jointTight)
        let actionsWidth: CGFloat = 248
        let height: CGFloat = 40
        let totalWidth = statusWidth + jointWidth + actionsWidth
        let toolbarSize = CGSize(width: totalWidth, height: height)

        let defaultOrigin = CGPoint(
            x: CGFloat(group.workArea.x) + (CGFloat(group.workArea.width) - totalWidth) * 0.5,
            y: CGFloat(group.workArea.y) + 14
        )
        let preferredOrigin = parkedToolbarOriginByGroupId[group.id] ?? defaultOrigin
        let clampedCGOrigin = LiveGroupCalculator.clampToolbarOrigin(
            origin: preferredOrigin,
            toolbarSize: toolbarSize,
            workArea: group.workArea,
            seams: group.seams
        )
        parkedToolbarOriginByGroupId[group.id] = clampedCGOrigin

        let primaryHeight = NSScreen.screens.first?.frame.height ?? 1080
        let appKitOriginY = primaryHeight - (clampedCGOrigin.y + height)
        toolbarPanel.setFrame(
            NSRect(x: clampedCGOrigin.x, y: appKitOriginY, width: totalWidth, height: height),
            display: false
        )

        let bounds = NSRect(origin: .zero, size: toolbarSize)
        let root = FlippedView(frame: bounds)
        let statusRect = CGRect(x: 0.5, y: 0.5, width: statusWidth - 0.5, height: height - 1)
        let actionsRect = CGRect(x: statusWidth + jointWidth, y: 0.5, width: actionsWidth - 0.5, height: height - 1)

        let canvas = JoinedPanelsCanvasView(frame: bounds)
        canvas.panelFillColor = preferences.effectivePanelFillColor()
        canvas.borderColor = NSColor(rgbaHex: palette.effectiveBorderColor(accessibility: acc))
        let radius = CGFloat(PaneSetTokens.Radius.radiusTray)
        canvas.panels = [
            JoinedPanelSpec(rect: statusRect, cornerRadius: radius),
            JoinedPanelSpec(rect: actionsRect, cornerRadius: radius),
        ]
        canvas.joints = [
            JointConnectionSpec(
                axis: .horizontal,
                relation: .tight,
                origin: CGPoint(x: statusRect.maxX, y: statusRect.minY),
                span: Double(statusRect.height),
                corner: Double(radius),
                progress: 0
            ),
        ]
        root.addSubview(canvas)

        let grip = ToolbarDragGripView(frame: NSRect(x: 8, y: 6, width: 20, height: 28))
        grip.dotColor = NSColor(rgbaHex: palette.fgInactive)
        grip.setAccessibilityElement(true)
        grip.setAccessibilityRole(.handle)
        grip.setAccessibilityLabel("拖动活组工具条")
        grip.onDragDelta = { [weak self] dx, dy in
            self?.moveToolbarBy(dx: dx, dy: dy)
        }
        root.addSubview(grip)

        let ratioText = group.seams.first.map { LiveGroupCalculator.formatCompactRatio(ratioBps: $0.ratioBps) } ?? "活组"
        let ratioLabel = NSTextField(labelWithString: ratioText)
        ratioLabel.font = NSFont.monospacedDigitSystemFont(ofSize: 12, weight: .semibold)
        ratioLabel.textColor = NSColor(rgbaHex: palette.fg)
        ratioLabel.frame = NSRect(x: 32, y: 11, width: 52, height: 18)
        root.addSubview(ratioLabel)

        let stateCaption: String
        if let hover = hoverActionCaption {
            stateCaption = hover
        } else if group.syncScroll {
            stateCaption = "同步滚动"
        } else if !group.syncScrollEligible {
            stateCaption = "已联动"
        } else {
            stateCaption = "已联动"
        }
        let captionLabel = NSTextField(labelWithString: stateCaption)
        captionLabel.font = NSFont.systemFont(ofSize: 11, weight: .medium)
        captionLabel.textColor = NSColor(rgbaHex: group.syncScroll ? palette.accent : palette.fgNote)
        captionLabel.lineBreakMode = .byTruncatingTail
        captionLabel.frame = NSRect(x: 86, y: 12, width: 78, height: 16)
        root.addSubview(captionLabel)

        let syncEnabled = group.syncScrollEligible || group.syncScroll
        let syncBtn = makeToolbarButton(
            title: "同步滚动",
            active: group.syncScroll,
            enabledStyle: syncEnabled,
            palette: palette,
            frame: NSRect(x: actionsRect.minX + 8, y: 6, width: 74, height: 28),
            action: #selector(handleSyncScroll)
        )
        syncBtn.toolTip = syncEnabled
            ? "开启或关闭同组同步滚动"
            : (group.syncScrollReason ?? "当前应用组合暂不支持同步滚动")
        syncBtn.onHoverChanged = { [weak self] hovering in
            self?.hoverActionCaption = hovering
                ? (syncEnabled ? "切换同步滚动" : "暂不支持同步")
                : nil
            self?.renderCurrentGroup()
        }
        root.addSubview(syncBtn)

        let swapBtn = makeToolbarButton(
            title: "交换位置",
            active: false,
            enabledStyle: true,
            palette: palette,
            frame: NSRect(x: actionsRect.minX + 86, y: 6, width: 74, height: 28),
            action: #selector(handleSwap)
        )
        swapBtn.onHoverChanged = { [weak self] hovering in
            self?.hoverActionCaption = hovering ? "互换窗口位置" : nil
            self?.renderCurrentGroup()
        }
        root.addSubview(swapBtn)

        let dissolveBtn = makeToolbarButton(
            title: "恢复原位",
            active: false,
            enabledStyle: true,
            palette: palette,
            frame: NSRect(x: actionsRect.minX + 164, y: 6, width: 76, height: 28),
            action: #selector(handleDissolve)
        )
        dissolveBtn.onHoverChanged = { [weak self] hovering in
            self?.hoverActionCaption = hovering ? "解除并恢复" : nil
            self?.renderCurrentGroup()
        }
        root.addSubview(dissolveBtn)

        toolbarPanel.contentView = root
        if !toolbarPanel.isVisible {
            toolbarPanel.orderFrontRegardless()
        }
    }

    private func moveToolbarBy(dx: CGFloat, dy: CGFloat) {
        guard let group = activeGroup else { return }
        let current = parkedToolbarOriginByGroupId[group.id] ?? CGPoint(
            x: CGFloat(group.workArea.x) + 12,
            y: CGFloat(group.workArea.y) + 14
        )
        let candidate = CGPoint(x: current.x + dx, y: current.y + dy)
        let clamped = LiveGroupCalculator.clampToolbarOrigin(
            origin: candidate,
            toolbarSize: toolbarPanel.frame.size,
            workArea: group.workArea,
            seams: group.seams
        )
        parkedToolbarOriginByGroupId[group.id] = clamped
        let primaryHeight = NSScreen.screens.first?.frame.height ?? 1080
        let appKitOriginY = primaryHeight - (clamped.y + toolbarPanel.frame.height)
        toolbarPanel.setFrameOrigin(NSPoint(x: clamped.x, y: appKitOriginY))
    }

    private func makeToolbarButton(
        title: String,
        active: Bool,
        enabledStyle: Bool,
        palette: ThemePalette,
        frame: NSRect,
        action: Selector
    ) -> HoverActionButton {
        let btn = HoverActionButton(frame: frame)
        btn.title = title
        btn.isBordered = false
        btn.wantsLayer = true
        btn.layer?.cornerRadius = CGFloat(PaneSetTokens.Radius.radiusControl)
        btn.font = NSFont.systemFont(ofSize: 12, weight: active ? .semibold : .medium)
        if active {
            btn.layer?.backgroundColor = NSColor(rgbaHex: palette.selected).cgColor
            btn.contentTintColor = NSColor(rgbaHex: palette.selectedFg)
        } else if enabledStyle {
            btn.layer?.backgroundColor = NSColor(rgbaHex: palette.surfaceSubtle).cgColor
            btn.contentTintColor = NSColor(rgbaHex: palette.fg)
        } else {
            btn.layer?.backgroundColor = NSColor(rgbaHex: palette.surfaceSubtle).withAlphaComponent(0.6).cgColor
            btn.contentTintColor = NSColor(rgbaHex: palette.fgInactive)
        }
        btn.target = self
        btn.action = action
        btn.setAccessibilityRole(.button)
        btn.setAccessibilityLabel(title)
        btn.setAccessibilityValue(active ? "已开启" : (enabledStyle ? "可用" : "暂不支持"))
        return btn
    }

    @objc private func handleSyncScroll() {
        guard let group = activeGroup else { return }
        if !group.syncScrollEligible && !group.syncScroll {
            toast.showWarning(
                message: group.syncScrollReason ?? "当前应用组合暂不支持同步滚动",
                actionTitle: nil,
                onDisplay: nil,
                onAction: nil
            )
            return
        }
        guard let client = clientProvider() else { return }
        do {
            let updated = try client.liveGroupSyncScroll(enabled: !group.syncScroll)
            update(group: updated)
            onGroupChanged?()
        } catch {
            toast.showWarning(
                message: error.localizedDescription,
                actionTitle: nil,
                onDisplay: nil,
                onAction: nil
            )
        }
    }

    @objc private func handleSwap() {
        guard let client = clientProvider() else { return }
        if let (_, updated) = try? client.liveGroupSwap() {
            update(group: updated)
            onGroupChanged?()
        }
    }

    @objc private func handleDissolve() {
        guard let client = clientProvider() else { return }
        if let (report, _) = try? client.liveGroupDissolve(restore: true) {
            update(group: nil)
            onGroupChanged?()
            if !report.notice.isEmpty {
                toast.showWarning(
                    message: report.notice,
                    actionTitle: nil,
                    onDisplay: nil,
                    onAction: nil
                )
            }
        }
    }
}

@MainActor
private final class SeamHandlePanel: NSPanel {
    private let handleView = SeamHandleView()

    init() {
        super.init(
            contentRect: NSRect(x: 0, y: 0, width: 12, height: 400),
            styleMask: [.borderless, .nonactivatingPanel],
            backing: .buffered,
            defer: false
        )
        contentView = handleView
    }

    func configure(
        seamIndex: Int,
        palette: ThemePalette,
        onDragMoved: @escaping (Int32, Int32) -> Void,
        onDragEnded: @escaping (Int32, Int32) -> Void
    ) {
        handleView.frame = NSRect(origin: .zero, size: frame.size)
        handleView.palette = palette
        handleView.onDragMoved = onDragMoved
        handleView.onDragEnded = onDragEnded
        handleView.setAccessibilityElement(true)
        handleView.setAccessibilityRole(.splitter)
        handleView.setAccessibilityLabel("活组中缝 \(seamIndex + 1) 调整把手")
        handleView.needsDisplay = true
    }
}

@MainActor
private final class SeamHandleView: NSView {
    var palette: ThemePalette = .palette(for: .light)
    var onDragMoved: ((Int32, Int32) -> Void)?
    var onDragEnded: ((Int32, Int32) -> Void)?

    private var isHovered: Bool = false
    private var isDragging: Bool = false
    private var trackingArea: NSTrackingArea?

    override var isFlipped: Bool { true }

    override func updateTrackingAreas() {
        super.updateTrackingAreas()
        if let trackingArea {
            removeTrackingArea(trackingArea)
        }
        let area = NSTrackingArea(
            rect: bounds,
            options: [.mouseEnteredAndExited, .activeAlways, .inVisibleRect],
            owner: self,
            userInfo: nil
        )
        addTrackingArea(area)
        trackingArea = area
    }

    override func resetCursorRects() {
        addCursorRect(bounds, cursor: .resizeLeftRight)
    }

    override func mouseEntered(with event: NSEvent) {
        isHovered = true
        NSCursor.resizeLeftRight.set()
        needsDisplay = true
    }

    override func mouseExited(with event: NSEvent) {
        isHovered = false
        if !isDragging {
            NSCursor.arrow.set()
        }
        needsDisplay = true
    }

    override func mouseDown(with event: NSEvent) {
        isDragging = true
        NSCursor.resizeLeftRight.set()
        needsDisplay = true
        let pt = currentCGPointer()
        onDragMoved?(pt.x, pt.y)
    }

    override func mouseDragged(with event: NSEvent) {
        let pt = currentCGPointer()
        onDragMoved?(pt.x, pt.y)
    }

    override func mouseUp(with event: NSEvent) {
        isDragging = false
        let pt = currentCGPointer()
        onDragEnded?(pt.x, pt.y)
        if !isHovered {
            NSCursor.arrow.set()
        }
        needsDisplay = true
    }

    private func currentCGPointer() -> (x: Int32, y: Int32) {
        let loc = NSEvent.mouseLocation
        let primaryHeight = NSScreen.screens.first?.frame.height ?? 1080
        return (Int32(loc.x.rounded()), Int32((primaryHeight - loc.y).rounded()))
    }

    override func draw(_ dirtyRect: NSRect) {
        guard let ctx = NSGraphicsContext.current?.cgContext else { return }
        guard isHovered || isDragging else { return }
        ctx.saveGState()

        let pillW: CGFloat = isDragging ? 5 : 4
        let pillH: CGFloat = min(56, max(24, bounds.height * 0.14))
        let pillRect = CGRect(
            x: (bounds.width - pillW) * 0.5,
            y: (bounds.height - pillH) * 0.5,
            width: pillW,
            height: pillH
        )
        let path = CGPath(roundedRect: pillRect, cornerWidth: pillW * 0.5, cornerHeight: pillW * 0.5, transform: nil)
        ctx.addPath(path)
        ctx.setFillColor(NSColor(rgbaHex: isDragging ? palette.accent : palette.edge).cgColor)
        ctx.fillPath()
        ctx.restoreGState()
    }
}

@MainActor
private final class ToolbarDragGripView: NSView {
    var dotColor: NSColor = .secondaryLabelColor {
        didSet { needsDisplay = true }
    }
    var onDragDelta: ((CGFloat, CGFloat) -> Void)?
    private var lastScreenPoint: NSPoint?

    override var isFlipped: Bool { true }

    override func mouseDown(with event: NSEvent) {
        lastScreenPoint = NSEvent.mouseLocation
    }

    override func mouseDragged(with event: NSEvent) {
        let current = NSEvent.mouseLocation
        if let last = lastScreenPoint {
            let dx = current.x - last.x
            let dy = last.y - current.y
            onDragDelta?(dx, dy)
        }
        lastScreenPoint = current
    }

    override func mouseUp(with event: NSEvent) {
        lastScreenPoint = nil
    }

    override func draw(_ dirtyRect: NSRect) {
        guard let ctx = NSGraphicsContext.current?.cgContext else { return }
        ctx.setFillColor(dotColor.cgColor)
        let dotSize: CGFloat = 2.5
        let startX: CGFloat = (bounds.width - 7.5) * 0.5
        let startY: CGFloat = (bounds.height - 13.5) * 0.5
        for col in 0..<2 {
            for row in 0..<3 {
                let rect = CGRect(
                    x: startX + CGFloat(col) * 5.0,
                    y: startY + CGFloat(row) * 5.5,
                    width: dotSize,
                    height: dotSize
                )
                ctx.fillEllipse(in: rect)
            }
        }
    }
}

@MainActor
private final class HoverActionButton: NSButton {
    var onHoverChanged: ((Bool) -> Void)?
    private var trackingArea: NSTrackingArea?

    override func updateTrackingAreas() {
        super.updateTrackingAreas()
        if let trackingArea {
            removeTrackingArea(trackingArea)
        }
        let area = NSTrackingArea(
            rect: bounds,
            options: [.mouseEnteredAndExited, .activeAlways, .inVisibleRect],
            owner: self,
            userInfo: nil
        )
        addTrackingArea(area)
        trackingArea = area
    }

    override func mouseEntered(with event: NSEvent) {
        onHoverChanged?(true)
    }

    override func mouseExited(with event: NSEvent) {
        onHoverChanged?(false)
    }
}
