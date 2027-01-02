import AppKit
import Foundation
import PaneSetMacCore

@MainActor
final class UndoToastController: NSObject {
    enum Mode {
        case undoable(message: String, undoKeyHint: String, onUndo: () -> Void)
        case warning(message: String, actionTitle: String?, onAction: (() -> Void)?)
    }

    private let preferences: PreferencesStore
    private let panel: NSPanel
    private var dismissTimer: Timer?
    private var currentAction: (() -> Void)?
    private var prefObserverId: UUID?
    private var lastMode: Mode?
    private var lastDisplay: DisplayArea?

    init(preferences: PreferencesStore) {
        self.preferences = preferences
        self.panel = NSPanel(
            contentRect: NSRect(x: 0, y: 0, width: 380, height: 48),
            styleMask: [.borderless, .nonactivatingPanel],
            backing: .buffered,
            defer: false
        )
        super.init()

        panel.isFloatingPanel = true
        panel.becomesKeyOnlyIfNeeded = true
        panel.level = .floating
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary]
        panel.backgroundColor = .clear
        panel.isOpaque = false
        panel.hasShadow = true

        prefObserverId = preferences.addObserver { [weak self] in
            guard let self, self.panel.isVisible, let mode = self.lastMode else { return }
            self.render(mode: mode, display: self.lastDisplay)
        }
    }

    deinit {
        if let id = prefObserverId {
            Task { @MainActor [preferences] in
                preferences.removeObserver(id)
            }
        }
    }

    func showUndoable(
        message: String,
        undoKeyHint: String,
        onDisplay display: DisplayArea?,
        onUndo: @escaping () -> Void
    ) {
        present(
            mode: .undoable(message: message, undoKeyHint: undoKeyHint, onUndo: onUndo),
            display: display,
            duration: 5.0
        )
    }

    func showWarning(
        message: String,
        actionTitle: String?,
        onDisplay display: DisplayArea?,
        onAction: (() -> Void)?
    ) {
        present(
            mode: .warning(message: message, actionTitle: actionTitle, onAction: onAction),
            display: display,
            duration: 5.5
        )
    }

    func dismiss() {
        dismissTimer?.invalidate()
        dismissTimer = nil
        currentAction = nil
        lastMode = nil
        panel.orderOut(nil)
    }

    private func present(mode: Mode, display: DisplayArea?, duration: TimeInterval) {
        dismissTimer?.invalidate()
        lastMode = mode
        lastDisplay = display
        render(mode: mode, display: display)

        let animDuration = preferences.currentPalette.effectiveAnimationDuration(
            baseMs: PaneSetTokens.Motion.timeFast,
            accessibility: preferences.accessibility
        )
        if animDuration > 0 {
            panel.alphaValue = 0
            panel.orderFrontRegardless()
            NSAnimationContext.runAnimationGroup { ctx in
                ctx.duration = animDuration
                panel.animator().alphaValue = 1
            }
        } else {
            panel.alphaValue = 1
            panel.orderFrontRegardless()
        }

        dismissTimer = Timer.scheduledTimer(withTimeInterval: duration, repeats: false) { [weak self] _ in
            Task { @MainActor in
                self?.dismiss()
            }
        }
    }

    private func render(mode: Mode, display: DisplayArea?) {
        let palette = preferences.currentPalette
        let acc = preferences.accessibility

        let message: String
        let buttonTitle: String?
        let isWarning: Bool
        switch mode {
        case let .undoable(msg, hint, onUndo):
            message = msg
            buttonTitle = hint.isEmpty ? "撤销" : "撤销  \(hint)"
            currentAction = onUndo
            isWarning = false
        case let .warning(msg, actionTitle, onAction):
            message = msg
            buttonTitle = actionTitle
            currentAction = onAction
            isWarning = true
        }

        let font = NSFont.systemFont(ofSize: 13, weight: .medium)
        let msgWidth = min(380, ceil((message as NSString).size(withAttributes: [.font: font]).width) + 12)
        let btnWidth: CGFloat = buttonTitle.map {
            max(68, ceil(($0 as NSString).size(withAttributes: [.font: NSFont.systemFont(ofSize: 12, weight: .semibold)]).width) + 22)
        } ?? 0
        let totalWidth = max(240, 28 + msgWidth + (btnWidth > 0 ? btnWidth + 16 : 0) + 34)
        let height: CGFloat = 48

        let workArea = display?.workArea ?? fallbackPrimaryWorkArea()
        let primaryHeight = NSScreen.screens.first?.frame.height ?? 1080
        let originX = CGFloat(workArea.x) + (CGFloat(workArea.width) - totalWidth) * 0.5
        let cgBottomY = CGFloat(workArea.bottom) - 24
        let appKitOriginY = primaryHeight - cgBottomY
        panel.setFrame(NSRect(x: originX, y: appKitOriginY, width: totalWidth, height: height), display: false)

        let bounds = NSRect(origin: .zero, size: NSSize(width: totalWidth, height: height))
        let root = FlippedView(frame: bounds)
        root.wantsLayer = true

        let canvas = JoinedPanelsCanvasView(frame: bounds)
        canvas.panelFillColor = isWarning
            ? NSColor(rgbaHex: palette.warningSoft)
            : preferences.effectivePanelFillColor()
        canvas.borderColor = NSColor(
            rgbaHex: isWarning ? palette.warning : palette.effectiveBorderColor(accessibility: acc)
        )
        canvas.panels = [JoinedPanelSpec(rect: bounds.insetBy(dx: 0.5, dy: 0.5), cornerRadius: 14)]
        canvas.joints = []
        root.addSubview(canvas)

        let dot = NSView(frame: NSRect(x: 14, y: 20, width: 8, height: 8))
        dot.wantsLayer = true
        dot.layer?.cornerRadius = 4
        dot.layer?.backgroundColor = NSColor(rgbaHex: isWarning ? palette.warning : palette.ok).cgColor
        root.addSubview(dot)

        let label = NSTextField(labelWithString: message)
        label.font = font
        label.textColor = NSColor(rgbaHex: isWarning ? palette.warning : palette.fg)
        label.lineBreakMode = .byTruncatingTail
        label.frame = NSRect(x: 28, y: 15, width: msgWidth, height: 18)
        root.addSubview(label)

        var rightEdge = totalWidth - 10
        let closeBtn = NSButton(title: "✕", target: self, action: #selector(handleClose))
        closeBtn.isBordered = false
        closeBtn.font = NSFont.systemFont(ofSize: 11, weight: .semibold)
        closeBtn.contentTintColor = NSColor(rgbaHex: palette.fgSoft)
        closeBtn.frame = NSRect(x: rightEdge - 22, y: 12, width: 22, height: 24)
        closeBtn.setAccessibilityRole(.button)
        closeBtn.setAccessibilityLabel("关闭提示条")
        root.addSubview(closeBtn)
        rightEdge -= 28

        if let buttonTitle {
            let actionBtn = NSButton(title: buttonTitle, target: self, action: #selector(handleAction))
            actionBtn.isBordered = false
            actionBtn.wantsLayer = true
            actionBtn.layer?.cornerRadius = CGFloat(PaneSetTokens.Radius.radiusControl)
            actionBtn.layer?.backgroundColor = NSColor(rgbaHex: isWarning ? palette.warning : palette.action).cgColor
            actionBtn.contentTintColor = NSColor(rgbaHex: isWarning ? palette.accentFg : palette.onAction)
            actionBtn.font = NSFont.systemFont(ofSize: 12, weight: .semibold)
            actionBtn.frame = NSRect(x: rightEdge - btnWidth, y: 10, width: btnWidth, height: 28)
            actionBtn.setAccessibilityRole(.button)
            actionBtn.setAccessibilityLabel(buttonTitle)
            root.addSubview(actionBtn)
        }

        panel.contentView = root
    }

    private func fallbackPrimaryWorkArea() -> Rect {
        guard let screen = NSScreen.screens.first else {
            return Rect(x: 0, y: 25, width: 1440, height: 875)
        }
        let v = screen.visibleFrame
        let h = screen.frame.height
        return Rect(
            x: Int32(v.origin.x.rounded()),
            y: Int32((h - (v.origin.y + v.size.height)).rounded()),
            width: Int32(v.size.width.rounded()),
            height: Int32(v.size.height.rounded())
        )
    }

    @objc private func handleAction() {
        let action = currentAction
        dismiss()
        action?()
    }

    @objc private func handleClose() {
        dismiss()
    }
}
