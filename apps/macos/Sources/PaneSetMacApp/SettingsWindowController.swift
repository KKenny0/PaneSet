import AppKit
import Foundation
import PaneSetMacCore

@MainActor
final class SettingsWindowController: NSWindowController {
    private enum Section: Int {
        case appearance = 0
        case hotkeys = 1
        case permissions = 2
    }

    private let preferences: PreferencesStore
    private let mediaCache: AppIconAndThumbnailCache
    private var selectedSection: Section = .appearance
    private var accessibilityTrusted: Bool = false
    private var hotkeyStatuses: [GlobalHotkeyAction: HotkeyRegistrationStatus] = [:]
    private var prefObserverId: UUID?

    var onRecheckPermissions: (() -> Void)?

    init(preferences: PreferencesStore, mediaCache: AppIconAndThumbnailCache) {
        self.preferences = preferences
        self.mediaCache = mediaCache
        let window = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 720, height: 480),
            styleMask: [.titled, .closable, .fullSizeContentView],
            backing: .buffered,
            defer: false
        )
        window.title = "PaneSet 设置"
        window.titlebarAppearsTransparent = true
        window.isReleasedWhenClosed = false
        window.center()
        super.init(window: window)

        prefObserverId = preferences.addObserver { [weak self] in
            self?.render()
        }
        render()
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("init(coder:) has not been implemented")
    }

    deinit {
        if let id = prefObserverId {
            Task { @MainActor [preferences] in
                preferences.removeObserver(id)
            }
        }
    }

    func updateDiagnostics(
        accessibilityTrusted: Bool,
        hotkeyStatuses: [GlobalHotkeyAction: HotkeyRegistrationStatus]
    ) {
        self.accessibilityTrusted = accessibilityTrusted
        self.hotkeyStatuses = hotkeyStatuses
        render()
    }

    func show() {
        render()
        window?.center()
        window?.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
    }

    private func render() {
        guard let window else { return }
        let palette = preferences.currentPalette
        let root = FlippedView(frame: NSRect(x: 0, y: 0, width: 720, height: 480))
        root.wantsLayer = true
        // Navigation and content share settingsCanvas per Panels design specification.
        root.layer?.backgroundColor = NSColor(rgbaHex: palette.settingsCanvas).cgColor

        let sidebarW: CGFloat = 176
        let mark = PaneSetMarkView(frame: NSRect(x: 20, y: 24, width: 20, height: 20))
        mark.tintColor = NSColor(rgbaHex: palette.brand)
        root.addSubview(mark)

        let brand = makeLabel("PaneSet", size: 15, weight: .semibold, color: NSColor(rgbaHex: palette.fg))
        brand.frame = NSRect(x: 48, y: 24, width: 100, height: 20)
        root.addSubview(brand)

        let navItems: [(Section, String)] = [
            (.appearance, "外观"),
            (.hotkeys, "快捷键"),
            (.permissions, "权限与诊断"),
        ]
        var navY: CGFloat = 68
        for (section, title) in navItems {
            let btn = NSButton(frame: NSRect(x: 14, y: navY, width: sidebarW - 28, height: 34))
            btn.isBordered = false
            btn.alignment = .left
            btn.title = "   \(title)"
            btn.font = NSFont.systemFont(ofSize: 13, weight: section == selectedSection ? .semibold : .regular)
            btn.contentTintColor = NSColor(rgbaHex: palette.fg)
            btn.wantsLayer = true
            btn.layer?.cornerRadius = CGFloat(PaneSetTokens.Radius.radiusControl)
            btn.layer?.backgroundColor = section == selectedSection
                ? NSColor(rgbaHex: palette.surfaceHover).cgColor
                : NSColor.clear.cgColor
            btn.tag = section.rawValue
            btn.target = self
            btn.action = #selector(handleSelectSection(_:))
            root.addSubview(btn)
            navY += 40
        }

        let contentX = sidebarW + 24
        let contentW = 720 - contentX - 28

        switch selectedSection {
        case .appearance:
            renderAppearance(in: root, x: contentX, width: contentW, palette: palette)
        case .hotkeys:
            renderHotkeys(in: root, x: contentX, width: contentW, palette: palette)
        case .permissions:
            renderPermissions(in: root, x: contentX, width: contentW, palette: palette)
        }

        window.contentView = root
    }

    private func renderAppearance(in root: NSView, x: CGFloat, width: CGFloat, palette: ThemePalette) {
        let heading = makeLabel("外观", size: 20, weight: .semibold, color: NSColor(rgbaHex: palette.fg))
        heading.frame = NSRect(x: x, y: 24, width: 200, height: 28)
        root.addSubview(heading)

        let themeTitle = makeLabel("主题", size: 13, weight: .semibold, color: NSColor(rgbaHex: palette.fg))
        themeTitle.frame = NSRect(x: x, y: 70, width: 120, height: 20)
        root.addSubview(themeTitle)

        let modes: [ThemeMode] = [.system, .light, .dark]
        let cardW = (width - 24) / 3
        for (idx, mode) in modes.enumerated() {
            let cx = x + CGFloat(idx) * (cardW + 12)
            let isSelected = preferences.themeMode == mode
            let card = NSButton(frame: NSRect(x: cx, y: 98, width: cardW, height: 102))
            card.isBordered = false
            card.title = ""
            card.wantsLayer = true
            card.layer?.cornerRadius = CGFloat(PaneSetTokens.Radius.radiusTile)
            card.layer?.backgroundColor = NSColor(rgbaHex: palette.surfaceSubtle).cgColor
            card.layer?.borderWidth = isSelected ? 2 : 1
            card.layer?.borderColor = NSColor(rgbaHex: isSelected ? palette.focus : palette.rule).cgColor
            card.tag = idx
            card.target = self
            card.action = #selector(handleSelectTheme(_:))

            let previewBar = NSView(frame: NSRect(x: 12, y: 14, width: cardW - 24, height: 48))
            previewBar.wantsLayer = true
            previewBar.layer?.cornerRadius = 6
            let previewHex: UInt32
            switch mode {
            case .light: previewHex = PaneSetTokens.Light.surface
            case .dark: previewHex = PaneSetTokens.Dark.surface
            case .system: previewHex = preferences.systemIsDark ? PaneSetTokens.Dark.surface : PaneSetTokens.Light.surface
            }
            previewBar.layer?.backgroundColor = NSColor(rgbaHex: previewHex).cgColor
            previewBar.layer?.borderWidth = 1
            previewBar.layer?.borderColor = NSColor(rgbaHex: palette.rule).cgColor
            card.addSubview(previewBar)

            let label = makeLabel(
                mode.displayName,
                size: 13,
                weight: isSelected ? .semibold : .regular,
                color: NSColor(rgbaHex: isSelected ? palette.accent : palette.fg)
            )
            label.alignment = .center
            label.frame = NSRect(x: 8, y: 72, width: cardW - 16, height: 20)
            card.addSubview(label)
            root.addSubview(card)
        }

        let sep = NSView(frame: NSRect(x: x, y: 222, width: width, height: 1))
        sep.wantsLayer = true
        sep.layer?.backgroundColor = NSColor(rgbaHex: palette.hairline).cgColor
        root.addSubview(sep)

        let paperTitle = makeLabel("纸白", size: 13, weight: .semibold, color: NSColor(rgbaHex: palette.fg))
        paperTitle.frame = NSRect(x: x, y: 244, width: 60, height: 20)
        root.addSubview(paperTitle)

        let paperDesc = makeLabel("仅用于浅色主题（暖纸底色 #FAFBF8）", size: 12, weight: .regular, color: NSColor(rgbaHex: palette.fgNote))
        paperDesc.frame = NSRect(x: x + 52, y: 245, width: 260, height: 18)
        root.addSubview(paperDesc)

        let paperSwitch = NSSwitch(frame: NSRect(x: x + width - 48, y: 240, width: 44, height: 24))
        paperSwitch.state = preferences.usePaperInLight ? .on : .off
        paperSwitch.target = self
        paperSwitch.action = #selector(handleTogglePaper(_:))
        root.addSubview(paperSwitch)

        let acc = preferences.accessibility
        let accSummary = "辅助功能适配：降低透明度 \(acc.reduceTransparency ? "已开启" : "未开启") · 减少动态效果 \(acc.reduceMotion ? "已开启" : "未开启") · 增强对比度 \(acc.increaseContrast ? "已开启" : "未开启")"
        let accLabel = makeLabel(accSummary, size: 12, weight: .regular, color: NSColor(rgbaHex: palette.fgSoft))
        accLabel.frame = NSRect(x: x, y: 292, width: width, height: 20)
        root.addSubview(accLabel)
    }

    private func renderHotkeys(in root: NSView, x: CGFloat, width: CGFloat, palette: ThemePalette) {
        let heading = makeLabel("快捷键", size: 20, weight: .semibold, color: NSColor(rgbaHex: palette.fg))
        heading.frame = NSRect(x: x, y: 24, width: 200, height: 28)
        root.addSubview(heading)

        var y: CGFloat = 72
        for action in GlobalHotkeyAction.allCases {
            let title = makeLabel(action.title, size: 13, weight: .medium, color: NSColor(rgbaHex: palette.fg))
            title.frame = NSRect(x: x, y: y, width: 160, height: 20)
            root.addSubview(title)

            let keys = makeLabel(action.keyCaps.joined(separator: " "), size: 12, weight: .semibold, color: NSColor(rgbaHex: palette.hintFg))
            keys.frame = NSRect(x: x + 170, y: y, width: 100, height: 20)
            root.addSubview(keys)

            let status = hotkeyStatuses[action]
            let statusStr = status?.registered == false ? (status?.conflictReason ?? "注册冲突") : "已就绪"
            let statusColor = status?.registered == false ? NSColor(rgbaHex: palette.warning) : NSColor(rgbaHex: palette.ok)
            let statusLabel = makeLabel(statusStr, size: 12, weight: .regular, color: statusColor)
            statusLabel.frame = NSRect(x: x + 280, y: y, width: width - 280, height: 20)
            root.addSubview(statusLabel)
            y += 36
        }

        let panelTips = makeLabel(
            "面板内快捷键：字母键选窗 · ⌘F 搜索 · ⌘0/1/2/3 切换布局 · ⌘G 联动 · ⌘O 排序栏 · ⌘S 轮换 · ⌘↑↓ 调序 · ⌘Z 撤销选窗编辑 · Esc 分层退回",
            size: 12,
            weight: .regular,
            color: NSColor(rgbaHex: palette.fgNote)
        )
        panelTips.maximumNumberOfLines = 3
        panelTips.lineBreakMode = .byWordWrapping
        panelTips.frame = NSRect(x: x, y: y + 12, width: width, height: 48)
        root.addSubview(panelTips)
    }

    private func renderPermissions(in root: NSView, x: CGFloat, width: CGFloat, palette: ThemePalette) {
        let heading = makeLabel("权限与诊断", size: 20, weight: .semibold, color: NSColor(rgbaHex: palette.fg))
        heading.frame = NSRect(x: x, y: 24, width: 200, height: 28)
        root.addSubview(heading)

        let axStatus = accessibilityTrusted ? "已授权" : "未授权（需授权后才能移动与排布窗口）"
        let axTitle = makeLabel("辅助功能（Accessibility）：\(axStatus)", size: 13, weight: .semibold, color: NSColor(rgbaHex: accessibilityTrusted ? palette.ok : palette.warning))
        axTitle.frame = NSRect(x: x, y: 72, width: width, height: 20)
        root.addSubview(axTitle)

        let axDesc = makeLabel("位置：系统设置 → 隐私与安全性 → 辅助功能。勾选 PaneSet 后点击下方「重新检测」。", size: 12, weight: .regular, color: NSColor(rgbaHex: palette.fgNote))
        axDesc.frame = NSRect(x: x, y: 96, width: width, height: 20)
        root.addSubview(axDesc)

        let openAxBtn = makeActionButton("打开辅助功能设置", palette: palette, primary: true)
        openAxBtn.frame = NSRect(x: x, y: 124, width: 140, height: 30)
        openAxBtn.target = self
        openAxBtn.action = #selector(handleOpenAxSettings)
        root.addSubview(openAxBtn)

        let recheckBtn = makeActionButton("重新检测", palette: palette, primary: false)
        recheckBtn.frame = NSRect(x: x + 152, y: 124, width: 92, height: 30)
        recheckBtn.target = self
        recheckBtn.action = #selector(handleRecheck)
        root.addSubview(recheckBtn)

        let scAuthorized = mediaCache.isScreenCaptureAuthorized
        let scStatus = scAuthorized ? "已授权（可采集窗口缩略图）" : "未开启（默认使用应用图标卡片，不影响任何选窗与排布功能）"
        let scTitle = makeLabel("屏幕录制（可选）：\(scStatus)", size: 13, weight: .semibold, color: NSColor(rgbaHex: scAuthorized ? palette.ok : palette.fg))
        scTitle.frame = NSRect(x: x, y: 184, width: width, height: 20)
        root.addSubview(scTitle)

        let scDesc = makeLabel("打开窗口总览不会主动弹窗索取录屏权限。仅在你希望看到实时窗口缩略图时，可点击下方按钮手动授权。", size: 12, weight: .regular, color: NSColor(rgbaHex: palette.fgNote))
        scDesc.maximumNumberOfLines = 2
        scDesc.lineBreakMode = .byWordWrapping
        scDesc.frame = NSRect(x: x, y: 208, width: width, height: 34)
        root.addSubview(scDesc)

        let enableThumbBtn = makeActionButton("开启窗口缩略图", palette: palette, primary: false)
        enableThumbBtn.frame = NSRect(x: x, y: 250, width: 136, height: 30)
        enableThumbBtn.target = self
        enableThumbBtn.action = #selector(handleEnableThumbnails)
        root.addSubview(enableThumbBtn)
    }

    private func makeLabel(_ text: String, size: CGFloat, weight: NSFont.Weight, color: NSColor) -> NSTextField {
        let label = NSTextField(labelWithString: text)
        label.font = NSFont.systemFont(ofSize: size, weight: weight)
        label.textColor = color
        return label
    }

    private func makeActionButton(_ title: String, palette: ThemePalette, primary: Bool) -> NSButton {
        let btn = NSButton(title: title, target: nil, action: nil)
        btn.isBordered = false
        btn.wantsLayer = true
        btn.layer?.cornerRadius = CGFloat(PaneSetTokens.Radius.radiusControl)
        btn.layer?.backgroundColor = NSColor(rgbaHex: primary ? palette.action : palette.surfaceSubtle).cgColor
        btn.contentTintColor = NSColor(rgbaHex: primary ? palette.onAction : palette.fg)
        btn.font = NSFont.systemFont(ofSize: 12, weight: .medium)
        return btn
    }

    @objc private func handleSelectSection(_ sender: NSButton) {
        if let sec = Section(rawValue: sender.tag) {
            selectedSection = sec
            render()
        }
    }

    @objc private func handleSelectTheme(_ sender: NSButton) {
        let modes: [ThemeMode] = [.system, .light, .dark]
        guard sender.tag >= 0, sender.tag < modes.count else { return }
        preferences.themeMode = modes[sender.tag]
    }

    @objc private func handleTogglePaper(_ sender: NSSwitch) {
        preferences.usePaperInLight = sender.state == .on
    }

    @objc private func handleOpenAxSettings() {
        if let url = URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility") {
            NSWorkspace.shared.open(url)
        }
    }

    @objc private func handleRecheck() {
        onRecheckPermissions?()
    }

    @objc private func handleEnableThumbnails() {
        mediaCache.requestScreenCaptureAuthorizationByUser()
    }
}

final class FlippedView: NSView {
    override var isFlipped: Bool { true }
}
