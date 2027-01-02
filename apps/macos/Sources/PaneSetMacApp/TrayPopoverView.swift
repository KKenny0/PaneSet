import AppKit
import Foundation
import PaneSetMacCore

@MainActor
final class TrayPopoverView: NSView {
    struct State {
        var connected: Bool
        var accessibilityTrusted: Bool
        var stageActive: Bool
        var snapshots: [SnapshotSummary]
        var bindings: [HotkeyBinding]
        var hotkeyStatuses: [GlobalHotkeyAction: HotkeyRegistrationStatus]
        var palette: ThemePalette
        var accessibility: AccessibilityDisplaySettings
        var transparencyPercent: Int = 0
    }

    var onAction: ((GlobalHotkeyAction) -> Void)?
    var onRestoreSnapshot: ((Int, SnapshotSummary) -> Void)?
    var onOpenAccessibilitySettings: (() -> Void)?
    var onRecheckStatus: (() -> Void)?
    var onOpenSettings: (() -> Void)?
    var onExitStage: (() -> Void)?
    var onQuit: (() -> Void)?

    private var state: State
    private let canvasView = JoinedPanelsCanvasView()
    private let contentStack = NSStackView()

    init(state: State) {
        self.state = state
        super.init(frame: NSRect(x: 0, y: 0, width: 312, height: 460))
        wantsLayer = true
        addSubview(canvasView)
        rebuild()
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("init(coder:) has not been implemented")
    }

    override var isFlipped: Bool { true }

    override func performKeyEquivalent(with event: NSEvent) -> Bool {
        let mods = event.modifierFlags.intersection(.deviceIndependentFlagsMask)
        if mods == .command, event.charactersIgnoringModifiers == "," {
            onOpenSettings?()
            return true
        }
        return super.performKeyEquivalent(with: event)
    }

    func update(state: State) {
        self.state = state
        rebuild()
    }

    private func rebuild() {
        subviews.forEach { $0.removeFromSuperview() }
        layer?.backgroundColor = NSColor(rgbaHex: state.palette.canvas).cgColor

        let width: CGFloat = 312
        let pad: CGFloat = 12
        let cardWidth = width - pad * 2
        let palette = state.palette
        let acc = state.accessibility

        var y: CGFloat = 12

        let header = NSView(frame: NSRect(x: pad, y: y, width: cardWidth, height: 28))
        let mark = PaneSetMarkView(frame: NSRect(x: 2, y: 4, width: 20, height: 20))
        mark.tintColor = NSColor(rgbaHex: palette.brand)
        header.addSubview(mark)

        let title = makeLabel("PaneSet", size: 15, weight: .semibold, color: NSColor(rgbaHex: palette.fg))
        title.frame = NSRect(x: 28, y: 4, width: 84, height: 20)
        header.addSubview(title)

        let statusText: String
        let statusColor: NSColor
        if !state.connected {
            statusText = "● 未连接"
            statusColor = NSColor(rgbaHex: palette.warning)
        } else if !state.accessibilityTrusted {
            statusText = "● 需辅助功能权限"
            statusColor = NSColor(rgbaHex: palette.warning)
        } else {
            statusText = "● 已连接"
            statusColor = NSColor(rgbaHex: palette.ok)
        }
        let statusLabel = makeLabel(statusText, size: 12, weight: .medium, color: statusColor)
        statusLabel.alignment = .right
        statusLabel.frame = NSRect(x: cardWidth - 140, y: 6, width: 138, height: 18)
        statusLabel.setAccessibilityLabel("连接与权限状态：\(statusText)")
        header.addSubview(statusLabel)
        addSubview(header)
        y += 36

        var bannerHeight: CGFloat = 0
        if !state.accessibilityTrusted {
            bannerHeight = 74
            let banner = NSView(frame: NSRect(x: pad, y: y, width: cardWidth, height: bannerHeight))
            banner.wantsLayer = true
            banner.layer?.backgroundColor = NSColor(rgbaHex: palette.warningSoft).cgColor
            banner.layer?.cornerRadius = 10

            let tip = makeLabel(
                "需在「系统设置 → 隐私与安全性 → 辅助功能」勾选 PaneSet 后方可移动窗口，授权后点击重新检测即可生效。",
                size: 11,
                weight: .regular,
                color: NSColor(rgbaHex: palette.warning)
            )
            tip.maximumNumberOfLines = 2
            tip.lineBreakMode = .byWordWrapping
            tip.frame = NSRect(x: 10, y: 8, width: cardWidth - 20, height: 32)
            banner.addSubview(tip)

            let openBtn = makeSmallButton("打开系统设置", palette: palette, primary: true)
            openBtn.frame = NSRect(x: 10, y: 44, width: 104, height: 22)
            openBtn.target = self
            openBtn.action = #selector(handleOpenAccessibility)
            banner.addSubview(openBtn)

            let recheckBtn = makeSmallButton("重新检测", palette: palette, primary: false)
            recheckBtn.frame = NSRect(x: 122, y: 44, width: 76, height: 22)
            recheckBtn.target = self
            recheckBtn.action = #selector(handleRecheck)
            banner.addSubview(recheckBtn)

            addSubview(banner)
            y += bannerHeight + 10
        }

        if state.stageActive {
            let stageBannerH: CGFloat = 42
            let stageBanner = NSView(frame: NSRect(x: pad, y: y, width: cardWidth, height: stageBannerH))
            stageBanner.wantsLayer = true
            stageBanner.layer?.backgroundColor = NSColor(rgbaHex: palette.surfaceRaised).cgColor
            stageBanner.layer?.cornerRadius = 10

            let stageLabel = makeLabel("● 零泄密演示运行中", size: 12, weight: .semibold, color: NSColor(rgbaHex: palette.fg))
            stageLabel.frame = NSRect(x: 10, y: 12, width: cardWidth - 110, height: 18)
            stageBanner.addSubview(stageLabel)

            let exitBtn = makeSmallButton("退出演示", palette: palette, primary: true)
            exitBtn.frame = NSRect(x: cardWidth - 88, y: 10, width: 78, height: 22)
            exitBtn.target = self
            exitBtn.action = #selector(handleExitStage)
            stageBanner.addSubview(exitBtn)

            addSubview(stageBanner)
            y += stageBannerH + 10
        }

        let actionsCardTop = y
        let rowHeight: CGFloat = 40
        let actions = GlobalHotkeyAction.allCases
        let bindingsByAction = Dictionary(uniqueKeysWithValues: state.bindings.map { ($0.action, $0) })
        var actionsHeight: CGFloat = 8
        for action in actions {
            let status = state.hotkeyStatuses[action]
            let hasConflict = status?.registered == false && status?.disabled != true
            actionsHeight += hasConflict ? (rowHeight + 16) : rowHeight
        }
        actionsHeight += 6
        let actionsCardRect = CGRect(x: pad, y: actionsCardTop, width: cardWidth, height: actionsHeight)

        let jointGap: CGFloat = CGFloat(PaneSetTokens.Shape.jointPair)
        let restoreCardTop = actionsCardRect.maxY + jointGap
        let visibleSnapshots = Array(state.snapshots.prefix(4))
        let restoreCardHeight: CGFloat = visibleSnapshots.isEmpty ? 84 : (46 + CGFloat(visibleSnapshots.count) * 34)
        let restoreCardRect = CGRect(x: pad, y: restoreCardTop, width: cardWidth, height: restoreCardHeight)

        let totalHeight = restoreCardRect.maxY + 46
        frame = NSRect(x: 0, y: 0, width: width, height: totalHeight)

        canvasView.frame = bounds
        canvasView.panelFillColor = NSColor(
            rgbaHex: palette.effectivePanelFill(
                accessibility: acc,
                transparencyPercent: state.transparencyPercent
            )
        )
        canvasView.borderColor = NSColor(rgbaHex: palette.effectiveBorderColor(accessibility: acc))
        canvasView.panels = [
            JoinedPanelSpec(rect: actionsCardRect, cornerRadius: CGFloat(PaneSetTokens.Radius.radiusPanel)),
            JoinedPanelSpec(rect: restoreCardRect, cornerRadius: CGFloat(PaneSetTokens.Radius.radiusPanel)),
        ]
        canvasView.joints = [
            JointConnectionSpec(
                axis: .vertical,
                relation: .pair,
                origin: CGPoint(x: actionsCardRect.minX, y: actionsCardRect.maxY),
                span: Double(cardWidth),
                corner: PaneSetTokens.Radius.radiusPanel,
                progress: 0
            ),
        ]
        addSubview(canvasView, positioned: .below, relativeTo: nil)

        var rowY = actionsCardRect.minY + 6
        for (idx, action) in actions.enumerated() {
            let binding = bindingsByAction[action] ?? HotkeyBinding(action: action, combo: action.defaultCombo, enabled: true)
            let status = state.hotkeyStatuses[action]
            let conflict = (status?.registered == false && status?.disabled != true) ? status?.conflictReason : nil
            let h: CGFloat = conflict != nil ? (rowHeight + 16) : rowHeight
            let row = makeActionRow(
                action: action,
                binding: binding,
                conflict: conflict,
                frame: NSRect(x: actionsCardRect.minX + 8, y: rowY, width: cardWidth - 16, height: h),
                palette: palette
            )
            addSubview(row)
            rowY += h
            if idx < actions.count - 1 {
                let sep = NSView(frame: NSRect(x: actionsCardRect.minX + 12, y: rowY - 1, width: cardWidth - 24, height: 1))
                sep.wantsLayer = true
                sep.layer?.backgroundColor = NSColor(rgbaHex: palette.hairline).cgColor
                addSubview(sep)
            }
        }

        let restoreTitle = makeLabel("恢复窗口", size: 13, weight: .semibold, color: NSColor(rgbaHex: palette.fg))
        restoreTitle.frame = NSRect(x: restoreCardRect.minX + 14, y: restoreCardRect.minY + 12, width: 120, height: 18)
        addSubview(restoreTitle)

        let countLabel = makeLabel("\(state.snapshots.count) 条记录", size: 12, weight: .regular, color: NSColor(rgbaHex: palette.fgNote))
        countLabel.alignment = .right
        countLabel.frame = NSRect(x: restoreCardRect.maxX - 104, y: restoreCardRect.minY + 12, width: 90, height: 18)
        addSubview(countLabel)

        if visibleSnapshots.isEmpty {
            let emptyLabel = makeLabel("暂无排布记录", size: 13, weight: .regular, color: NSColor(rgbaHex: palette.fgNote))
            emptyLabel.frame = NSRect(x: restoreCardRect.minX + 14, y: restoreCardRect.minY + 44, width: cardWidth - 28, height: 20)
            addSubview(emptyLabel)
        } else {
            var snapY = restoreCardRect.minY + 38
            for (idx, snap) in visibleSnapshots.enumerated() {
                let btn = NSButton(frame: NSRect(x: restoreCardRect.minX + 10, y: snapY, width: cardWidth - 20, height: 30))
                btn.isBordered = false
                btn.alignment = .left
                btn.title = "  \(snap.label)（\(snap.windowCount) 窗）"
                btn.font = NSFont.systemFont(ofSize: 12, weight: .medium)
                btn.contentTintColor = NSColor(rgbaHex: palette.fg)
                btn.tag = idx
                btn.target = self
                btn.action = #selector(handleSnapshotClick(_:))
                btn.setAccessibilityRole(.button)
                btn.setAccessibilityLabel("恢复快照 \(snap.label)，共 \(snap.windowCount) 扇窗口")
                addSubview(btn)
                snapY += 34
            }
        }

        let footerY = restoreCardRect.maxY + 10
        let settingsBtn = makeFooterButton("外观与设置", color: NSColor(rgbaHex: palette.fg), action: #selector(handleOpenSettings))
        settingsBtn.frame = NSRect(x: pad, y: footerY, width: 96, height: 26)
        addSubview(settingsBtn)

        let refreshBtn = makeFooterButton("刷新", color: NSColor(rgbaHex: palette.fg), action: #selector(handleRecheck))
        refreshBtn.frame = NSRect(x: width * 0.5 - 32, y: footerY, width: 64, height: 26)
        addSubview(refreshBtn)

        let quitBtn = makeFooterButton("退出", color: NSColor(rgbaHex: palette.alert), action: #selector(handleQuit))
        quitBtn.frame = NSRect(x: width - pad - 60, y: footerY, width: 60, height: 26)
        addSubview(quitBtn)
    }

    private func makeActionRow(
        action: GlobalHotkeyAction,
        binding: HotkeyBinding,
        conflict: String?,
        frame: NSRect,
        palette: ThemePalette
    ) -> NSView {
        let container = NSView(frame: frame)
        let btn = NSButton(frame: NSRect(x: 0, y: 2, width: frame.width, height: 34))
        btn.isBordered = false
        btn.alignment = .left
        btn.title = "  \(action.title)"
        btn.font = NSFont.systemFont(ofSize: 13, weight: .medium)
        btn.contentTintColor = NSColor(rgbaHex: palette.fg)
        btn.tag = Int(action.rawValue)
        btn.target = self
        btn.action = #selector(handleActionClick(_:))
        btn.setAccessibilityRole(.button)
        btn.setAccessibilityLabel(action.title)
        btn.setAccessibilityValue(binding.enabled ? binding.combo.displayString : "已禁用")
        container.addSubview(btn)

        let caps = binding.enabled ? binding.combo.keyCaps : ["已禁用"]
        var capRight = frame.width - 4
        for cap in caps.reversed() {
            let capW = max(22, CGFloat(cap.count) * 8 + 12)
            let capLabel = NSTextField(labelWithString: cap)
            capLabel.alignment = .center
            capLabel.font = NSFont.systemFont(ofSize: 11, weight: .medium)
            capLabel.textColor = NSColor(rgbaHex: binding.enabled ? palette.hintFg : palette.fgInactive)
            capLabel.wantsLayer = true
            capLabel.layer?.backgroundColor = NSColor(rgbaHex: palette.hintBg).cgColor
            capLabel.layer?.cornerRadius = CGFloat(PaneSetTokens.Radius.radiusKey)
            capLabel.layer?.borderWidth = 0.5
            capLabel.layer?.borderColor = NSColor(rgbaHex: palette.rule).cgColor
            capLabel.frame = NSRect(x: capRight - capW, y: 8, width: capW, height: 22)
            container.addSubview(capLabel)
            capRight -= (capW + 4)
        }

        if let conflict {
            let warn = makeLabel("热键冲突：\(conflict)", size: 10, weight: .regular, color: NSColor(rgbaHex: palette.warning))
            warn.frame = NSRect(x: 8, y: 36, width: frame.width - 12, height: 15)
            container.addSubview(warn)
        }
        return container
    }

    private func makeLabel(_ text: String, size: CGFloat, weight: NSFont.Weight, color: NSColor) -> NSTextField {
        let label = NSTextField(labelWithString: text)
        label.font = NSFont.systemFont(ofSize: size, weight: weight)
        label.textColor = color
        return label
    }

    private func makeSmallButton(_ title: String, palette: ThemePalette, primary: Bool) -> NSButton {
        let btn = NSButton(title: title, target: nil, action: nil)
        btn.isBordered = false
        btn.wantsLayer = true
        btn.layer?.cornerRadius = 6
        btn.layer?.backgroundColor = NSColor(rgbaHex: primary ? palette.action : palette.surfaceRaised).cgColor
        btn.contentTintColor = NSColor(rgbaHex: primary ? palette.onAction : palette.fg)
        btn.font = NSFont.systemFont(ofSize: 11, weight: .medium)
        return btn
    }

    private func makeFooterButton(_ title: String, color: NSColor, action: Selector) -> NSButton {
        let btn = NSButton(title: title, target: self, action: action)
        btn.isBordered = false
        btn.font = NSFont.systemFont(ofSize: 13, weight: .medium)
        btn.contentTintColor = color
        return btn
    }

    @objc private func handleActionClick(_ sender: NSButton) {
        if let action = GlobalHotkeyAction(rawValue: UInt32(sender.tag)) {
            onAction?(action)
        }
    }

    @objc private func handleSnapshotClick(_ sender: NSButton) {
        let visible = Array(state.snapshots.prefix(4))
        guard sender.tag >= 0, sender.tag < visible.count else { return }
        onRestoreSnapshot?(sender.tag + 1, visible[sender.tag])
    }

    @objc private func handleOpenAccessibility() {
        onOpenAccessibilitySettings?()
    }

    @objc private func handleRecheck() {
        onRecheckStatus?()
    }

    @objc private func handleOpenSettings() {
        onOpenSettings?()
    }

    @objc private func handleExitStage() {
        onExitStage?()
    }

    @objc private func handleQuit() {
        onQuit?()
    }
}
