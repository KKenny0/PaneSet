import AppKit
import Carbon
import Foundation

@MainActor
public final class FocusableInfoButton: NSButton {
    public override var acceptsFirstResponder: Bool { true }
    public override var canBecomeKeyView: Bool { true }

    public override func drawFocusRingMask() {
        let path = NSBezierPath(roundedRect: bounds.insetBy(dx: 1, dy: 1), xRadius: bounds.height * 0.5, yRadius: bounds.height * 0.5)
        path.fill()
    }
}

@MainActor
public final class ShortcutRecorderButton: NSButton {
    public private(set) var isRecording: Bool = false
    public var actionTitle: String
    public var combo: HotkeyCombo
    public var bindingEnabled: Bool
    public var palette: ThemePalette
    public weak var shiftTabTarget: NSResponder?
    public weak var nextKeyViewTarget: NSResponder?

    public var onRecordCombo: ((HotkeyCombo) -> Void)?
    public var onDisableBinding: (() -> Void)?
    public var onRecordingStateChanged: ((Bool) -> Void)?

    public init(
        frame: NSRect,
        actionTitle: String = "",
        combo: HotkeyCombo,
        bindingEnabled: Bool,
        palette: ThemePalette
    ) {
        self.actionTitle = actionTitle
        self.combo = combo
        self.bindingEnabled = bindingEnabled
        self.palette = palette
        super.init(frame: frame)
        isBordered = false
        wantsLayer = true
        focusRingType = .none
        refreshVisual()
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("init(coder:) has not been implemented")
    }

    public override var acceptsFirstResponder: Bool { true }
    public override var canBecomeKeyView: Bool { true }

    public func beginRecording() {
        window?.makeFirstResponder(self)
        guard !isRecording else { return }
        isRecording = true
        refreshVisual()
        onRecordingStateChanged?(true)
    }

    public func cancelRecording() {
        guard isRecording else { return }
        isRecording = false
        refreshVisual()
        onRecordingStateChanged?(false)
    }

    public override func mouseDown(with event: NSEvent) {
        beginRecording()
    }

    public override func performClick(_ sender: Any?) {
        beginRecording()
    }

    public override func resignFirstResponder() -> Bool {
        if isRecording {
            isRecording = false
            refreshVisual()
            onRecordingStateChanged?(false)
        }
        return super.resignFirstResponder()
    }

    public override func keyDown(with event: NSEvent) {
        if handleKeyEvent(event) {
            return
        }
        super.keyDown(with: event)
    }

    public override func performKeyEquivalent(with event: NSEvent) -> Bool {
        if isRecording && handleKeyEvent(event) {
            return true
        }
        return super.performKeyEquivalent(with: event)
    }

    @discardableResult
    public func handleKeyEvent(_ event: NSEvent) -> Bool {
        let code = Int(event.keyCode)
        let mods = event.modifierFlags.intersection(.deviceIndependentFlagsMask)

        if !isRecording {
            if code == kVK_Return || code == kVK_Space {
                beginRecording()
                return true
            }
            return false
        }

        if code == kVK_Tab {
            cancelRecording()
            if mods.contains(.shift) {
                if let target = shiftTabTarget {
                    window?.makeFirstResponder(target)
                } else {
                    window?.selectPreviousKeyView(self)
                }
            } else {
                if let next = nextKeyViewTarget {
                    window?.makeFirstResponder(next)
                } else {
                    window?.selectNextKeyView(self)
                }
            }
            return true
        }

        if code == kVK_Escape {
            cancelRecording()
            return true
        }

        let hasAnyMod = mods.contains(.control) || mods.contains(.option) || mods.contains(.shift) || mods.contains(.command)
        if (code == kVK_Delete || code == kVK_ForwardDelete) && !hasAnyMod {
            bindingEnabled = false
            cancelRecording()
            onDisableBinding?()
            return true
        }

        if let recorded = HotkeyCombo.from(event: event) {
            combo = recorded
            bindingEnabled = true
            isRecording = false
            refreshVisual()
            onRecordingStateChanged?(false)
            onRecordCombo?(recorded)
            return true
        }

        return true
    }

    public func refreshVisual() {
        layer?.cornerRadius = CGFloat(PaneSetTokens.Radius.radiusControl)
        if isRecording {
            title = "按下快捷键..."
            font = NSFont.systemFont(ofSize: 12, weight: .semibold)
            contentTintColor = NSColor(rgbaHex: palette.accent)
            layer?.backgroundColor = NSColor(rgbaHex: palette.selected).cgColor
            layer?.borderWidth = CGFloat(PaneSetTokens.Shape.focusWidth)
            layer?.borderColor = NSColor(rgbaHex: palette.focus).cgColor
        } else if !bindingEnabled {
            title = "已禁用"
            font = NSFont.systemFont(ofSize: 12, weight: .medium)
            contentTintColor = NSColor(rgbaHex: palette.fgInactive)
            layer?.backgroundColor = NSColor(rgbaHex: palette.surfaceSubtle).cgColor
            layer?.borderWidth = 1
            layer?.borderColor = NSColor(rgbaHex: palette.rule).cgColor
        } else {
            title = combo.displayString
            font = NSFont.monospacedSystemFont(ofSize: 12, weight: .semibold)
            contentTintColor = NSColor(rgbaHex: palette.hintFg)
            layer?.backgroundColor = NSColor(rgbaHex: palette.hintBg).cgColor
            layer?.borderWidth = 1
            layer?.borderColor = NSColor(rgbaHex: palette.rule).cgColor
        }
        setAccessibilityRole(.button)
        setAccessibilityLabel(actionTitle.isEmpty ? "快捷键录制按钮" : "设置「\(actionTitle)」快捷键")
        setAccessibilityValue(isRecording ? "正在录制快捷键" : (bindingEnabled ? combo.displayString : "已禁用"))
        setAccessibilityHelp("按下回车开始录制，按 Shift+Tab 返回说明按钮，按 Delete 禁用")
    }
}

@MainActor
public final class ShortcutRowView: NSView {
    public let action: GlobalHotkeyAction
    public let titleLabel: NSTextField
    public let infoButton: FocusableInfoButton
    public let recorderButton: ShortcutRecorderButton
    public let enableSwitch: NSSwitch
    public private(set) var suggestionButton: NSButton?

    public override var isFlipped: Bool { true }

    public init(
        frame: NSRect,
        action: GlobalHotkeyAction,
        binding: HotkeyBinding,
        palette: ThemePalette,
        isInfoExpanded: Bool,
        conflictText: String?,
        suggestionTitle: String?,
        onToggleInfo: @escaping () -> Void,
        onRecordCombo: @escaping (HotkeyCombo) -> Void,
        onToggleEnabled: @escaping (Bool) -> Void,
        onApplySuggestion: (() -> Void)?
    ) {
        self.action = action
        self.titleLabel = NSTextField(labelWithString: action.title)
        self.infoButton = FocusableInfoButton(frame: NSRect(x: 132, y: 8, width: 22, height: 22))
        self.recorderButton = ShortcutRecorderButton(
            frame: NSRect(x: frame.width - 196, y: 5, width: 136, height: 28),
            actionTitle: action.title,
            combo: binding.combo,
            bindingEnabled: binding.enabled,
            palette: palette
        )
        self.enableSwitch = NSSwitch(frame: NSRect(x: frame.width - 48, y: 7, width: 44, height: 24))
        super.init(frame: frame)

        self.onToggleInfo = onToggleInfo
        self.onToggleEnabled = onToggleEnabled
        self.onApplySuggestion = onApplySuggestion

        titleLabel.font = NSFont.systemFont(ofSize: 13, weight: .medium)
        titleLabel.textColor = NSColor(rgbaHex: palette.fg)
        titleLabel.frame = NSRect(x: 0, y: 10, width: 128, height: 18)
        addSubview(titleLabel)

        infoButton.isBordered = false
        infoButton.title = "ⓘ"
        infoButton.font = NSFont.systemFont(ofSize: 13, weight: .regular)
        infoButton.contentTintColor = NSColor(rgbaHex: isInfoExpanded ? palette.accent : palette.fgNote)
        infoButton.toolTip = action.scopeDescription
        infoButton.setAccessibilityRole(.button)
        infoButton.setAccessibilityLabel("查看「\(action.title)」说明")
        infoButton.setAccessibilityValue(isInfoExpanded ? "已展开" : "已收起")
        infoButton.setAccessibilityHelp(action.scopeDescription)
        infoButton.target = self
        infoButton.action = #selector(handleInfoClicked)
        addSubview(infoButton)

        recorderButton.shiftTabTarget = infoButton
        recorderButton.nextKeyViewTarget = enableSwitch
        recorderButton.onRecordCombo = onRecordCombo
        recorderButton.onDisableBinding = {
            onToggleEnabled(false)
        }
        addSubview(recorderButton)

        enableSwitch.state = binding.enabled ? .on : .off
        enableSwitch.setAccessibilityLabel("启用「\(action.title)」快捷键")
        enableSwitch.target = self
        enableSwitch.action = #selector(handleSwitchChanged(_:))
        addSubview(enableSwitch)

        infoButton.nextKeyView = recorderButton
        recorderButton.nextKeyView = enableSwitch

        var subY: CGFloat = 38
        if isInfoExpanded {
            let desc = NSTextField(labelWithString: action.scopeDescription)
            desc.font = NSFont.systemFont(ofSize: 11, weight: .regular)
            desc.textColor = NSColor(rgbaHex: palette.fgSoft)
            desc.lineBreakMode = .byTruncatingTail
            desc.frame = NSRect(x: 0, y: subY, width: frame.width, height: 16)
            addSubview(desc)
            subY += 20
        }

        if let conflictText {
            let warn = NSTextField(labelWithString: conflictText)
            warn.font = NSFont.systemFont(ofSize: 11, weight: .medium)
            warn.textColor = NSColor(rgbaHex: palette.warning)
            warn.lineBreakMode = .byTruncatingTail
            warn.frame = NSRect(x: 0, y: subY, width: suggestionTitle != nil ? frame.width - 110 : frame.width, height: 16)
            addSubview(warn)

            if let suggestionTitle {
                let btn = NSButton(title: suggestionTitle, target: self, action: #selector(handleSuggestionClicked))
                btn.isBordered = false
                btn.alignment = .right
                btn.font = NSFont.systemFont(ofSize: 11, weight: .semibold)
                btn.contentTintColor = NSColor(rgbaHex: palette.accent)
                btn.frame = NSRect(x: frame.width - 106, y: subY - 2, width: 106, height: 20)
                btn.setAccessibilityRole(.button)
                btn.setAccessibilityLabel("应用「\(action.title)」建议快捷键 \(suggestionTitle)")
                addSubview(btn)
                self.suggestionButton = btn
            }
        }
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("init(coder:) has not been implemented")
    }

    private var onToggleInfo: (() -> Void)?
    private var onToggleEnabled: ((Bool) -> Void)?
    private var onApplySuggestion: (() -> Void)?

    @objc private func handleInfoClicked() {
        onToggleInfo?()
    }

    @objc private func handleSwitchChanged(_ sender: NSSwitch) {
        onToggleEnabled?(sender.state == .on)
    }

    @objc private func handleSuggestionClicked() {
        onApplySuggestion?()
    }
}

@MainActor
public final class SettingsWindowController: NSWindowController {
    public let settings: HotkeySettingsStore
    public let loginItemManager: LoginItemManaging
    public private(set) var selectedSection: SettingsSection = .hotkeys
    public private(set) var sidebarButtons: [SettingsSection: NSButton] = [:]
    public private(set) var shortcutRows: [GlobalHotkeyAction: ShortcutRowView] = [:]
    public private(set) var loginItemSwitch: NSSwitch?
    public private(set) var loginItemStatusLabel: NSTextField?
    public private(set) var loginItemSettingsButton: NSButton?
    public private(set) var resetSectionButton: NSButton?
    public private(set) var lastLoginItemError: String?

    private var accessibilityTrusted: Bool = false
    private var daemonConnected: Bool = false
    private var daemonVersion: String = "0.4.0-alpha.1"
    private var hotkeyStatuses: [GlobalHotkeyAction: HotkeyRegistrationStatus] = [:]
    private var expandedInfoActions: Set<GlobalHotkeyAction> = []
    private var showPanelShortcutsGuide: Bool = false

    private let paletteProvider: () -> ThemePalette
    private let accessibilityProvider: () -> AccessibilityDisplaySettings
    private let screenCaptureAuthorizedProvider: () -> Bool
    private let requestScreenCaptureHandler: () -> Void

    public var onBindingsChanged: (() -> Void)?
    public var onSettingsChanged: (() -> Void)?
    public var onRecheckPermissions: (() -> Void)?

    public init(
        settings: HotkeySettingsStore,
        loginItemManager: LoginItemManaging = SystemLoginItemManager(),
        paletteProvider: @escaping () -> ThemePalette,
        accessibilityProvider: @escaping () -> AccessibilityDisplaySettings,
        screenCaptureAuthorizedProvider: @escaping () -> Bool,
        requestScreenCaptureHandler: @escaping () -> Void
    ) {
        self.settings = settings
        self.loginItemManager = loginItemManager
        self.paletteProvider = paletteProvider
        self.accessibilityProvider = accessibilityProvider
        self.screenCaptureAuthorizedProvider = screenCaptureAuthorizedProvider
        self.requestScreenCaptureHandler = requestScreenCaptureHandler

        let window = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 780, height: 560),
            styleMask: [.titled, .closable, .fullSizeContentView],
            backing: .buffered,
            defer: false
        )
        window.title = "PaneSet 设置"
        window.titlebarAppearsTransparent = true
        window.isReleasedWhenClosed = false
        window.center()
        super.init(window: window)
        render()
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("init(coder:) has not been implemented")
    }

    public func selectSection(_ section: SettingsSection) {
        if selectedSection != section {
            lastLoginItemError = nil
        }
        selectedSection = section
        render()
    }

    public func updateDiagnostics(
        connected: Bool,
        daemonVersion: String,
        accessibilityTrusted: Bool,
        hotkeyStatuses: [GlobalHotkeyAction: HotkeyRegistrationStatus]
    ) {
        self.daemonConnected = connected
        self.daemonVersion = daemonVersion
        self.accessibilityTrusted = accessibilityTrusted
        self.hotkeyStatuses = hotkeyStatuses
        render()
    }

    public func show() {
        render()
        window?.center()
        window?.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
    }

    public func render() {
        guard let window else { return }
        let palette = paletteProvider()
        let acc = accessibilityProvider()
        sidebarButtons.removeAll()
        shortcutRows.removeAll()
        loginItemSwitch = nil
        loginItemStatusLabel = nil
        loginItemSettingsButton = nil
        resetSectionButton = nil

        let winW: CGFloat = 780
        let winH: CGFloat = 560
        let root = FlippedView(frame: NSRect(x: 0, y: 0, width: winW, height: winH))
        root.wantsLayer = true
        root.layer?.backgroundColor = NSColor(rgbaHex: palette.canvas).cgColor

        let pad: CGFloat = 8
        let bottomH: CGFloat = 54
        let jointH: CGFloat = CGFloat(PaneSetTokens.Shape.jointChild)
        let upperRect = CGRect(
            x: pad,
            y: pad,
            width: winW - pad * 2,
            height: winH - pad * 2 - bottomH - jointH
        )
        let lowerRect = CGRect(
            x: pad,
            y: upperRect.maxY + jointH,
            width: winW - pad * 2,
            height: bottomH
        )

        let canvas = JoinedPanelsCanvasView(frame: root.bounds)
        // Why: sidebar and content share settingsCanvas per PaneSet Panels specification.
        canvas.panelFillColor = NSColor(rgbaHex: palette.settingsCanvas)
        canvas.borderColor = NSColor(rgbaHex: palette.effectiveBorderColor(accessibility: acc))
        let panelRadius = CGFloat(PaneSetTokens.Radius.radiusPanel)
        canvas.panels = [
            JoinedPanelSpec(rect: upperRect, cornerRadius: panelRadius),
            JoinedPanelSpec(rect: lowerRect, cornerRadius: panelRadius),
        ]
        canvas.joints = [
            JointConnectionSpec(
                axis: .vertical,
                relation: .child,
                origin: CGPoint(x: upperRect.minX, y: upperRect.maxY),
                span: Double(upperRect.width),
                corner: Double(panelRadius),
                progress: 0
            ),
        ]
        root.addSubview(canvas)

        let sidebarW: CGFloat = 176
        let mark = PaneSetMarkView(frame: NSRect(x: upperRect.minX + 22, y: upperRect.minY + 26, width: 20, height: 20))
        mark.tintColor = NSColor(rgbaHex: palette.brand)
        root.addSubview(mark)

        let brand = makeLabel("PaneSet", size: 15, weight: .semibold, color: NSColor(rgbaHex: palette.fg))
        brand.frame = NSRect(x: upperRect.minX + 50, y: upperRect.minY + 26, width: 100, height: 20)
        root.addSubview(brand)

        let topSections: [SettingsSection] = [.general, .hotkeys, .arrangement, .liveGroup, .appearance]
        var navY = upperRect.minY + 68
        for section in topSections {
            let btn = makeSidebarButton(section: section, selected: selectedSection == section, palette: palette)
            btn.frame = NSRect(x: upperRect.minX + 14, y: navY, width: sidebarW - 22, height: 34)
            root.addSubview(btn)
            navY += 40
        }

        let aboutBtn = makeSidebarButton(section: .about, selected: selectedSection == .about, palette: palette)
        aboutBtn.frame = NSRect(x: lowerRect.minX + 14, y: lowerRect.minY + 10, width: sidebarW - 22, height: 34)
        root.addSubview(aboutBtn)

        let contentX = upperRect.minX + sidebarW + 24
        let contentW = upperRect.maxX - contentX - 28
        let contentTop = upperRect.minY + 24

        let closeBtn = NSButton(title: "✕", target: self, action: #selector(handleCloseWindow))
        closeBtn.isBordered = false
        closeBtn.font = NSFont.systemFont(ofSize: 13, weight: .medium)
        closeBtn.contentTintColor = NSColor(rgbaHex: palette.fgSoft)
        closeBtn.frame = NSRect(x: upperRect.maxX - 36, y: upperRect.minY + 16, width: 24, height: 24)
        closeBtn.setAccessibilityRole(.button)
        closeBtn.setAccessibilityLabel("关闭设置窗口")
        root.addSubview(closeBtn)

        switch selectedSection {
        case .general:
            renderGeneral(in: root, x: contentX, y: contentTop, width: contentW, palette: palette)
        case .hotkeys:
            renderHotkeys(in: root, x: contentX, y: contentTop, width: contentW, palette: palette)
        case .arrangement:
            renderArrangement(in: root, x: contentX, y: contentTop, width: contentW, palette: palette)
        case .liveGroup:
            renderLiveGroup(in: root, x: contentX, y: contentTop, width: contentW, palette: palette)
        case .appearance:
            renderAppearance(in: root, x: contentX, y: contentTop, width: contentW, palette: palette, acc: acc)
        case .about:
            renderAbout(in: root, x: contentX, y: contentTop, width: contentW, palette: palette)
        }

        renderBottomBar(in: root, lowerRect: lowerRect, contentX: contentX, contentW: contentW, palette: palette)

        window.contentView = root
    }

    private func renderBottomBar(
        in root: NSView,
        lowerRect: CGRect,
        contentX: CGFloat,
        contentW: CGFloat,
        palette: ThemePalette
    ) {
        if selectedSection == .hotkeys {
            let guideBtn = NSButton(
                title: showPanelShortcutsGuide ? "▾ 选窗快捷键" : "⌨ 选窗快捷键",
                target: self,
                action: #selector(handleToggleShortcutsGuide)
            )
            guideBtn.isBordered = false
            guideBtn.alignment = .left
            guideBtn.font = NSFont.systemFont(ofSize: 12, weight: .medium)
            guideBtn.contentTintColor = NSColor(rgbaHex: showPanelShortcutsGuide ? palette.accent : palette.fgSoft)
            guideBtn.frame = NSRect(x: contentX, y: lowerRect.minY + 15, width: 124, height: 24)
            guideBtn.setAccessibilityRole(.button)
            guideBtn.setAccessibilityLabel("选窗面板快捷键说明")
            guideBtn.setAccessibilityValue(showPanelShortcutsGuide ? "已展开" : "已收起")
            root.addSubview(guideBtn)
        }

        if selectedSection != .about {
            let resetBtn = NSButton(
                title: "↺ 恢复此页默认设置",
                target: self,
                action: #selector(handleResetSectionDefaults)
            )
            resetBtn.isBordered = false
            resetBtn.alignment = .right
            resetBtn.font = NSFont.systemFont(ofSize: 12, weight: .medium)
            resetBtn.contentTintColor = NSColor(rgbaHex: palette.fg)
            resetBtn.frame = NSRect(x: contentX + contentW - 148, y: lowerRect.minY + 15, width: 148, height: 24)
            resetBtn.setAccessibilityRole(.button)
            resetBtn.setAccessibilityLabel("恢复「\(selectedSection.title)」默认设置")
            root.addSubview(resetBtn)
            resetSectionButton = resetBtn
        }
    }

    private func renderGeneral(in root: NSView, x: CGFloat, y: CGFloat, width: CGFloat, palette: ThemePalette) {
        let heading = makeLabel("常规", size: 20, weight: .semibold, color: NSColor(rgbaHex: palette.fg))
        heading.frame = NSRect(x: x, y: y, width: 200, height: 28)
        root.addSubview(heading)

        let rowY = y + 48
        let iconTitle = makeLabel("显示菜单栏图标", size: 13, weight: .semibold, color: NSColor(rgbaHex: palette.fg))
        iconTitle.frame = NSRect(x: x, y: rowY, width: 200, height: 20)
        root.addSubview(iconTitle)

        let iconDesc = makeLabel("在系统菜单栏保留快速入口、恢复记录与设置入口。", size: 12, weight: .regular, color: NSColor(rgbaHex: palette.fgNote))
        iconDesc.frame = NSRect(x: x, y: rowY + 22, width: width - 64, height: 18)
        root.addSubview(iconDesc)

        let iconSwitch = NSSwitch(frame: NSRect(x: x + width - 48, y: rowY + 4, width: 44, height: 24))
        iconSwitch.state = settings.showMenuBarIcon ? .on : .off
        iconSwitch.setAccessibilityLabel("显示菜单栏图标")
        iconSwitch.target = self
        iconSwitch.action = #selector(handleToggleMenuBarIcon(_:))
        root.addSubview(iconSwitch)

        addSeparator(in: root, x: x, y: rowY + 52, width: width, palette: palette)

        let loginY = rowY + 68
        let liveLoginState = loginItemManager.currentState()
        let displayLoginState: LoginItemRegistrationState = lastLoginItemError.map { .error($0) } ?? liveLoginState

        let loginTitle = makeLabel("登录时自动启动", size: 13, weight: .semibold, color: NSColor(rgbaHex: palette.fg))
        loginTitle.frame = NSRect(x: x, y: loginY, width: 200, height: 20)
        root.addSubview(loginTitle)

        let loginSwitch = NSSwitch(frame: NSRect(x: x + width - 48, y: loginY + 4, width: 44, height: 24))
        loginSwitch.state = liveLoginState.isSwitchOn ? .on : .off
        loginSwitch.setAccessibilityLabel("登录时自动启动")
        loginSwitch.setAccessibilityValue(liveLoginState.isSwitchOn ? "已开启" : "已关闭")
        loginSwitch.target = self
        loginSwitch.action = #selector(handleToggleLoginItem(_:))
        root.addSubview(loginSwitch)
        loginItemSwitch = loginSwitch

        let loginStatusColor: UInt32
        switch displayLoginState {
        case .enabled:
            loginStatusColor = palette.ok
        case .requiresApproval, .error:
            loginStatusColor = palette.warning
        case .notRegistered, .notFound:
            loginStatusColor = palette.fgNote
        }

        let loginStatus = makeLabel(
            displayLoginState.statusDescription,
            size: 12,
            weight: .regular,
            color: NSColor(rgbaHex: loginStatusColor)
        )
        loginStatus.maximumNumberOfLines = 2
        loginStatus.lineBreakMode = .byWordWrapping
        let loginStatusHeight: CGFloat = liveLoginState == .requiresApproval ? 18 : 34
        loginStatus.frame = NSRect(x: x, y: loginY + 22, width: width - 64, height: loginStatusHeight)
        root.addSubview(loginStatus)
        loginItemStatusLabel = loginStatus

        let daemonY: CGFloat
        if liveLoginState == .requiresApproval {
            let openLoginBtn = makeActionButton("打开登录项设置…", palette: palette, primary: false)
            openLoginBtn.frame = NSRect(x: x, y: loginY + 46, width: 132, height: 26)
            openLoginBtn.target = self
            openLoginBtn.action = #selector(handleOpenLoginItemsSettings)
            root.addSubview(openLoginBtn)
            loginItemSettingsButton = openLoginBtn
            addSeparator(in: root, x: x, y: loginY + 84, width: width, palette: palette)
            daemonY = loginY + 100
        } else {
            addSeparator(in: root, x: x, y: loginY + 64, width: width, palette: palette)
            daemonY = loginY + 80
        }

        let daemonTitle = makeLabel("守护进程状态", size: 13, weight: .semibold, color: NSColor(rgbaHex: palette.fg))
        daemonTitle.frame = NSRect(x: x, y: daemonY, width: 200, height: 20)
        root.addSubview(daemonTitle)

        let statusStr = daemonConnected
            ? "panesetd 已连接（\(daemonVersion)），窗口快照与活组由守护进程维护。"
            : "panesetd 尚未连接，可在「关于与诊断」重新检测。"
        let statusLbl = makeLabel(statusStr, size: 12, weight: .regular, color: NSColor(rgbaHex: daemonConnected ? palette.ok : palette.warning))
        statusLbl.frame = NSRect(x: x, y: daemonY + 24, width: width, height: 20)
        root.addSubview(statusLbl)

        addSeparator(in: root, x: x, y: daemonY + 56, width: width, palette: palette)

        let tipY = daemonY + 72
        let tipTitle = makeLabel("快捷键打开设置", size: 13, weight: .semibold, color: NSColor(rgbaHex: palette.fg))
        tipTitle.frame = NSRect(x: x, y: tipY, width: 200, height: 20)
        root.addSubview(tipTitle)

        let tipDesc = makeLabel("在窗口总览或应用激活时按 ⌘, 即可打开本设置窗口。", size: 12, weight: .regular, color: NSColor(rgbaHex: palette.fgNote))
        tipDesc.frame = NSRect(x: x, y: tipY + 24, width: width, height: 18)
        root.addSubview(tipDesc)
    }

    private func renderHotkeys(in root: NSView, x: CGFloat, y: CGFloat, width: CGFloat, palette: ThemePalette) {
        let heading = makeLabel("快捷键", size: 20, weight: .semibold, color: NSColor(rgbaHex: palette.fg))
        heading.frame = NSRect(x: x, y: y, width: 200, height: 28)
        root.addSubview(heading)

        let sub = makeLabel("键盘选窗", size: 13, weight: .semibold, color: NSColor(rgbaHex: palette.fg))
        sub.frame = NSRect(x: x, y: y + 40, width: 140, height: 18)
        root.addSubview(sub)

        let editTip = makeLabel("点击键位编辑 · Shift+Tab 回到说明", size: 11, weight: .regular, color: NSColor(rgbaHex: palette.fgNote))
        editTip.alignment = .right
        editTip.frame = NSRect(x: x + width - 220, y: y + 41, width: 220, height: 16)
        root.addSubview(editTip)

        var rowY = y + 64
        for action in GlobalHotkeyAction.allCases {
            let binding = settings.binding(for: action)
            let isInfoExpanded = expandedInfoActions.contains(action)
            let hint = settings.conflictHint(for: action)
            let regStatus = hotkeyStatuses[action]
            let conflictText: String?
            if let regStatus, !regStatus.registered, !regStatus.disabled, let reason = regStatus.conflictReason {
                conflictText = reason
            } else {
                conflictText = hint?.message
            }
            let rowHeight: CGFloat = 38 + (isInfoExpanded ? 20 : 0) + (conflictText != nil ? 20 : 0)
            let row = ShortcutRowView(
                frame: NSRect(x: x, y: rowY, width: width, height: rowHeight),
                action: action,
                binding: binding,
                palette: palette,
                isInfoExpanded: isInfoExpanded,
                conflictText: conflictText,
                suggestionTitle: hint?.suggestionTitle,
                onToggleInfo: { [weak self] in
                    guard let self else { return }
                    if self.expandedInfoActions.contains(action) {
                        self.expandedInfoActions.remove(action)
                    } else {
                        self.expandedInfoActions.insert(action)
                    }
                    self.render()
                },
                onRecordCombo: { [weak self] combo in
                    guard let self else { return }
                    self.settings.setCombo(combo, for: action)
                    self.onBindingsChanged?()
                    self.onSettingsChanged?()
                    self.render()
                },
                onToggleEnabled: { [weak self] enabled in
                    guard let self else { return }
                    self.settings.setEnabled(enabled, for: action)
                    self.onBindingsChanged?()
                    self.onSettingsChanged?()
                    self.render()
                },
                onApplySuggestion: hint?.suggestedCombo.map { suggested in
                    { [weak self] in
                        guard let self else { return }
                        self.settings.setCombo(suggested, for: action)
                        self.onBindingsChanged?()
                        self.onSettingsChanged?()
                        self.render()
                    }
                }
            )
            shortcutRows[action] = row
            root.addSubview(row)
            rowY += rowHeight + 2
        }

        if showPanelShortcutsGuide {
            let guide = makeLabel(
                "选窗面板内：字母键选窗 · ⌘F 搜索 · ⌘0/1/2/3 布局 · ⌘G 联动 · ⌘O 排序 · ⌘R 替换活组槽位 · ⌘S 轮换 · ⌘, 设置 · Esc 退回",
                size: 11,
                weight: .regular,
                color: NSColor(rgbaHex: palette.fgSoft)
            )
            guide.maximumNumberOfLines = 2
            guide.lineBreakMode = .byWordWrapping
            guide.frame = NSRect(x: x, y: rowY + 2, width: width, height: 30)
            root.addSubview(guide)
            rowY += 34
        } else {
            addSeparator(in: root, x: x, y: rowY + 4, width: width, palette: palette)
            rowY += 14
        }

        renderDragModifierBlock(in: root, x: x, y: rowY, width: width, palette: palette)
    }

    private func renderArrangement(in root: NSView, x: CGFloat, y: CGFloat, width: CGFloat, palette: ThemePalette) {
        let heading = makeLabel("窗口排布", size: 20, weight: .semibold, color: NSColor(rgbaHex: palette.fg))
        heading.frame = NSRect(x: x, y: y, width: 200, height: 28)
        root.addSubview(heading)

        let secTitle = makeLabel("布局与间距", size: 13, weight: .semibold, color: NSColor(rgbaHex: palette.fg))
        secTitle.frame = NSRect(x: x, y: y + 42, width: 160, height: 18)
        root.addSubview(secTitle)

        let layoutLabel = makeLabel("默认布局", size: 13, weight: .medium, color: NSColor(rgbaHex: palette.fg))
        layoutLabel.frame = NSRect(x: x, y: y + 76, width: 100, height: 20)
        root.addSubview(layoutLabel)

        let layouts = ArrangementKind.allCases
        let chipW: CGFloat = 68
        let startX = x + width - CGFloat(layouts.count) * (chipW + 6) + 6
        for (idx, kind) in layouts.enumerated() {
            let btn = makeSegmentChip(
                title: kind.displayName,
                selected: settings.defaultArrangement == kind,
                palette: palette
            )
            btn.frame = NSRect(x: startX + CGFloat(idx) * (chipW + 6), y: y + 70, width: chipW, height: 32)
            btn.tag = idx
            btn.target = self
            btn.action = #selector(handleSelectDefaultArrangement(_:))
            root.addSubview(btn)
        }

        addSeparator(in: root, x: x, y: y + 114, width: width, palette: palette)

        let gapLabel = makeLabel("窗口间距  \(settings.defaultGap) px", size: 13, weight: .medium, color: NSColor(rgbaHex: palette.fg))
        gapLabel.frame = NSRect(x: x, y: y + 132, width: 160, height: 20)
        root.addSubview(gapLabel)

        let gapOptions: [Int32] = [0, 6, 12, 16, 24]
        let gapBtnW: CGFloat = 52
        let gapStartX = x + width - CGFloat(gapOptions.count) * (gapBtnW + 6) + 6
        for gap in gapOptions {
            let idx = gapOptions.firstIndex(of: gap) ?? 0
            let btn = makeSegmentChip(
                title: "\(gap)",
                selected: settings.defaultGap == gap,
                palette: palette
            )
            btn.frame = NSRect(x: gapStartX + CGFloat(idx) * (gapBtnW + 6), y: y + 126, width: gapBtnW, height: 32)
            btn.tag = Int(gap)
            btn.target = self
            btn.action = #selector(handleSelectGap(_:))
            root.addSubview(btn)
        }

        addSeparator(in: root, x: x, y: y + 174, width: width, palette: palette)

        renderDragModifierBlock(in: root, x: x, y: y + 190, width: width, palette: palette)
    }

    private func renderDragModifierBlock(in root: NSView, x: CGFloat, y: CGFloat, width: CGFloat, palette: ThemePalette) {
        let dragTitle = makeLabel("拖动排布", size: 13, weight: .semibold, color: NSColor(rgbaHex: palette.fg))
        dragTitle.frame = NSRect(x: x, y: y, width: 120, height: 20)
        root.addSubview(dragTitle)

        let dragSwitch = NSSwitch(frame: NSRect(x: x + width - 48, y: y - 2, width: 44, height: 24))
        dragSwitch.state = settings.dragEnabled ? .on : .off
        dragSwitch.setAccessibilityLabel("启用拖动排布")
        dragSwitch.target = self
        dragSwitch.action = #selector(handleToggleDragEnabled(_:))
        root.addSubview(dragSwitch)

        let desc = makeLabel(
            "按住 \(settings.dragModifier.displayLabel) 拖动标题栏。先松鼠标投放，先松修饰键继续移动。",
            size: 12,
            weight: .regular,
            color: NSColor(rgbaHex: palette.fgNote)
        )
        desc.frame = NSRect(x: x, y: y + 24, width: width, height: 18)
        root.addSubview(desc)

        let modOptions: [(DragModifierMask, String)] = [
            (.control, "⌃ Control"),
            (.option, "⌥ Option"),
            (.shift, "⇧ Shift"),
            (.command, "⌘ Command"),
        ]
        let btnW: CGFloat = 92
        for (idx, item) in modOptions.enumerated() {
            let isSelected = settings.dragModifier.contains(item.0)
            let btn = NSButton(title: item.1, target: self, action: #selector(handleToggleDragModifier(_:)))
            btn.isBordered = false
            btn.wantsLayer = true
            btn.layer?.cornerRadius = CGFloat(PaneSetTokens.Radius.radiusControl)
            btn.layer?.backgroundColor = NSColor(rgbaHex: isSelected ? palette.action : palette.surfaceSubtle).cgColor
            btn.contentTintColor = NSColor(rgbaHex: isSelected ? palette.onAction : palette.fg)
            btn.font = NSFont.systemFont(ofSize: 12, weight: isSelected ? .semibold : .medium)
            btn.tag = Int(item.0.rawValue)
            btn.frame = NSRect(x: x + CGFloat(idx) * (btnW + 8), y: y + 48, width: btnW, height: 30)
            btn.setAccessibilityRole(.button)
            btn.setAccessibilityLabel("拖动排布修饰键 \(item.1)")
            btn.setAccessibilityValue(isSelected ? "已选中" : "未选中")
            root.addSubview(btn)
        }

        let switchHint = makeLabel("拖动时按 1–6、滚动滚轮或划过模板切换布局。", size: 11, weight: .regular, color: NSColor(rgbaHex: palette.fgNote))
        switchHint.frame = NSRect(x: x, y: y + 84, width: width, height: 16)
        root.addSubview(switchHint)
    }

    private func renderLiveGroup(in root: NSView, x: CGFloat, y: CGFloat, width: CGFloat, palette: ThemePalette) {
        let heading = makeLabel("活组", size: 20, weight: .semibold, color: NSColor(rgbaHex: palette.fg))
        heading.frame = NSRect(x: x, y: y, width: 200, height: 28)
        root.addSubview(heading)

        let linkTitle = makeLabel("排布后联动", size: 13, weight: .semibold, color: NSColor(rgbaHex: palette.fg))
        linkTitle.frame = NSRect(x: x, y: y + 46, width: 200, height: 20)
        root.addSubview(linkTitle)

        let linkDesc = makeLabel("同组窗口一起置前，拖动中缝可联动调整大小，支持 33% / 50% / 67% 磁吸档位。", size: 12, weight: .regular, color: NSColor(rgbaHex: palette.fgNote))
        linkDesc.frame = NSRect(x: x, y: y + 70, width: width, height: 20)
        root.addSubview(linkDesc)

        addSeparator(in: root, x: x, y: y + 104, width: width, palette: palette)

        let defaultTitle = makeLabel("默认创建活组", size: 13, weight: .semibold, color: NSColor(rgbaHex: palette.fg))
        defaultTitle.frame = NSRect(x: x, y: y + 122, width: 200, height: 20)
        root.addSubview(defaultTitle)

        let defaultDesc = makeLabel("打开选窗总览时默认勾选「联动」，排布后自动显示中缝把手与活组工具条。", size: 12, weight: .regular, color: NSColor(rgbaHex: palette.fgNote))
        defaultDesc.frame = NSRect(x: x, y: y + 146, width: width - 64, height: 18)
        root.addSubview(defaultDesc)

        let defaultSwitch = NSSwitch(frame: NSRect(x: x + width - 48, y: y + 122, width: 44, height: 24))
        defaultSwitch.state = settings.defaultCreateLiveGroup ? .on : .off
        defaultSwitch.setAccessibilityLabel("默认创建活组")
        defaultSwitch.target = self
        defaultSwitch.action = #selector(handleToggleDefaultLiveGroup(_:))
        root.addSubview(defaultSwitch)

        addSeparator(in: root, x: x, y: y + 180, width: width, palette: palette)

        let syncTitle = makeLabel("同步滚动", size: 13, weight: .semibold, color: NSColor(rgbaHex: palette.fg))
        syncTitle.frame = NSRect(x: x, y: y + 198, width: 200, height: 20)
        root.addSubview(syncTitle)

        let syncDesc = makeLabel(
            "在活组工具条中开启同步滚动。macOS 端仅对通过白名单验证的应用组合启用；未支持组合会在工具条提示原因。",
            size: 12,
            weight: .regular,
            color: NSColor(rgbaHex: palette.fgNote)
        )
        syncDesc.maximumNumberOfLines = 2
        syncDesc.lineBreakMode = .byWordWrapping
        syncDesc.frame = NSRect(x: x, y: y + 222, width: width, height: 34)
        root.addSubview(syncDesc)
    }

    private func renderAppearance(
        in root: NSView,
        x: CGFloat,
        y: CGFloat,
        width: CGFloat,
        palette: ThemePalette,
        acc: AccessibilityDisplaySettings
    ) {
        let heading = makeLabel("外观", size: 20, weight: .semibold, color: NSColor(rgbaHex: palette.fg))
        heading.frame = NSRect(x: x, y: y, width: 200, height: 28)
        root.addSubview(heading)

        let themeTitle = makeLabel("主题", size: 13, weight: .semibold, color: NSColor(rgbaHex: palette.fg))
        themeTitle.frame = NSRect(x: x, y: y + 46, width: 120, height: 20)
        root.addSubview(themeTitle)

        let modes: [ThemeMode] = [.system, .light, .dark]
        let cardW = (width - 24) / 3
        for (idx, mode) in modes.enumerated() {
            let cx = x + CGFloat(idx) * (cardW + 12)
            let isSelected = settings.themeMode == mode
            let card = NSButton(frame: NSRect(x: cx, y: y + 74, width: cardW, height: 102))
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
            card.setAccessibilityRole(.button)
            card.setAccessibilityLabel("主题 \(mode.displayName)")
            card.setAccessibilityValue(isSelected ? "已选中" : "未选中")

            let previewBar = NSView(frame: NSRect(x: 12, y: 14, width: cardW - 24, height: 48))
            previewBar.wantsLayer = true
            previewBar.layer?.cornerRadius = 6
            let previewHex: UInt32
            switch mode {
            case .light: previewHex = PaneSetTokens.Light.surface
            case .dark: previewHex = PaneSetTokens.Dark.surface
            case .system: previewHex = palette.resolved == .dark ? PaneSetTokens.Dark.surface : PaneSetTokens.Light.surface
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

        addSeparator(in: root, x: x, y: y + 194, width: width, palette: palette)

        let opacityTitle = makeLabel("背景透明度", size: 13, weight: .semibold, color: NSColor(rgbaHex: palette.fg))
        opacityTitle.frame = NSRect(x: x, y: y + 214, width: 100, height: 20)
        root.addSubview(opacityTitle)

        let slider = NSSlider(
            value: Double(settings.backgroundTransparencyPercent),
            minValue: 0,
            maxValue: 60,
            target: self,
            action: #selector(handleTransparencySlider(_:))
        )
        slider.frame = NSRect(x: x + width - 210, y: y + 212, width: 156, height: 22)
        slider.setAccessibilityLabel("背景透明度")
        slider.setAccessibilityValue("\(settings.backgroundTransparencyPercent)%")
        root.addSubview(slider)

        let pctLabel = makeLabel("\(settings.backgroundTransparencyPercent)%", size: 12, weight: .semibold, color: NSColor(rgbaHex: palette.accent))
        pctLabel.alignment = .right
        pctLabel.frame = NSRect(x: x + width - 48, y: y + 214, width: 48, height: 18)
        root.addSubview(pctLabel)

        let opacityDesc = makeLabel("仅调整面板背景，文字、图标与窗口预览保持清晰。", size: 12, weight: .regular, color: NSColor(rgbaHex: palette.fgNote))
        opacityDesc.frame = NSRect(x: x, y: y + 240, width: width, height: 18)
        root.addSubview(opacityDesc)

        addSeparator(in: root, x: x, y: y + 272, width: width, palette: palette)

        let paperTitle = makeLabel("纸白", size: 13, weight: .semibold, color: NSColor(rgbaHex: palette.fg))
        paperTitle.frame = NSRect(x: x, y: y + 292, width: 52, height: 20)
        root.addSubview(paperTitle)

        let paperDesc = makeLabel("仅用于浅色主题（暖纸底色 #FAFBF8）", size: 12, weight: .regular, color: NSColor(rgbaHex: palette.fgNote))
        paperDesc.frame = NSRect(x: x + 52, y: y + 293, width: 280, height: 18)
        root.addSubview(paperDesc)

        let paperSwitch = NSSwitch(frame: NSRect(x: x + width - 48, y: y + 288, width: 44, height: 24))
        paperSwitch.state = settings.usePaperInLight ? .on : .off
        paperSwitch.setAccessibilityLabel("浅色主题使用纸白")
        paperSwitch.target = self
        paperSwitch.action = #selector(handleTogglePaper(_:))
        root.addSubview(paperSwitch)

        let accSummary = "辅助功能适配：降低透明度 \(acc.reduceTransparency ? "已开启" : "未开启") · 减少动态效果 \(acc.reduceMotion ? "已开启" : "未开启") · 增强对比度 \(acc.increaseContrast ? "已开启" : "未开启")"
        let accLabel = makeLabel(accSummary, size: 11, weight: .regular, color: NSColor(rgbaHex: palette.fgSoft))
        accLabel.frame = NSRect(x: x, y: y + 336, width: width, height: 18)
        root.addSubview(accLabel)
    }

    private func renderAbout(in root: NSView, x: CGFloat, y: CGFloat, width: CGFloat, palette: ThemePalette) {
        let heading = makeLabel("关于与诊断", size: 20, weight: .semibold, color: NSColor(rgbaHex: palette.fg))
        heading.frame = NSRect(x: x, y: y, width: 200, height: 28)
        root.addSubview(heading)

        let versionLabel = makeLabel(
            "PaneSet macOS 原生版 · 守护进程 \(daemonConnected ? "已连接 (\(daemonVersion))" : "未连接")",
            size: 12,
            weight: .regular,
            color: NSColor(rgbaHex: palette.fgSoft)
        )
        versionLabel.frame = NSRect(x: x, y: y + 34, width: width, height: 18)
        root.addSubview(versionLabel)

        let axStatus = accessibilityTrusted ? "已授权" : "未授权（需授权后才能移动与排布窗口）"
        let axTitle = makeLabel("辅助功能（Accessibility）：\(axStatus)", size: 13, weight: .semibold, color: NSColor(rgbaHex: accessibilityTrusted ? palette.ok : palette.warning))
        axTitle.frame = NSRect(x: x, y: y + 66, width: width, height: 20)
        root.addSubview(axTitle)

        let axDesc = makeLabel("位置：系统设置 → 隐私与安全性 → 辅助功能。勾选 PaneSet 后点击下方「重新检测」。", size: 12, weight: .regular, color: NSColor(rgbaHex: palette.fgNote))
        axDesc.frame = NSRect(x: x, y: y + 90, width: width, height: 18)
        root.addSubview(axDesc)

        let openAxBtn = makeActionButton("打开辅助功能设置", palette: palette, primary: true)
        openAxBtn.frame = NSRect(x: x, y: y + 116, width: 140, height: 30)
        openAxBtn.target = self
        openAxBtn.action = #selector(handleOpenAxSettings)
        root.addSubview(openAxBtn)

        let recheckBtn = makeActionButton("重新检测", palette: palette, primary: false)
        recheckBtn.frame = NSRect(x: x + 152, y: y + 116, width: 92, height: 30)
        recheckBtn.target = self
        recheckBtn.action = #selector(handleRecheck)
        root.addSubview(recheckBtn)

        let scAuthorized = screenCaptureAuthorizedProvider()
        let scStatus = scAuthorized ? "已授权（可采集窗口缩略图）" : "未开启（默认使用应用图标卡片，不影响任何选窗与排布功能）"
        let scTitle = makeLabel("屏幕录制（可选）：\(scStatus)", size: 13, weight: .semibold, color: NSColor(rgbaHex: scAuthorized ? palette.ok : palette.fg))
        scTitle.frame = NSRect(x: x, y: y + 170, width: width, height: 20)
        root.addSubview(scTitle)

        let scDesc = makeLabel("打开窗口总览、拖动排布或活组不会自动弹窗索取录屏权限。仅在你希望看到实时窗口缩略图时可手动开启。", size: 12, weight: .regular, color: NSColor(rgbaHex: palette.fgNote))
        scDesc.maximumNumberOfLines = 2
        scDesc.lineBreakMode = .byWordWrapping
        scDesc.frame = NSRect(x: x, y: y + 194, width: width, height: 34)
        root.addSubview(scDesc)

        let enableThumbBtn = makeActionButton("开启窗口缩略图", palette: palette, primary: false)
        enableThumbBtn.frame = NSRect(x: x, y: y + 234, width: 136, height: 30)
        enableThumbBtn.target = self
        enableThumbBtn.action = #selector(handleEnableThumbnails)
        root.addSubview(enableThumbBtn)

        addSeparator(in: root, x: x, y: y + 280, width: width, palette: palette)

        let diagTitle = makeLabel("快捷键注册诊断", size: 13, weight: .semibold, color: NSColor(rgbaHex: palette.fg))
        diagTitle.frame = NSRect(x: x, y: y + 294, width: 200, height: 18)
        root.addSubview(diagTitle)

        var dy = y + 318
        for action in GlobalHotkeyAction.allCases {
            let binding = settings.binding(for: action)
            let st = hotkeyStatuses[action]
            let statusText: String
            let colorHex: UInt32
            if !binding.enabled || st?.disabled == true {
                statusText = "已禁用"
                colorHex = palette.fgInactive
            } else if st?.registered == false {
                statusText = st?.conflictReason ?? "冲突"
                colorHex = palette.warning
            } else {
                statusText = "已就绪 (\(binding.combo.compactDisplay))"
                colorHex = palette.ok
            }
            let row = makeLabel("\(action.title)：\(statusText)", size: 11, weight: .regular, color: NSColor(rgbaHex: colorHex))
            row.frame = NSRect(x: x, y: dy, width: width, height: 16)
            root.addSubview(row)
            dy += 20
        }
    }

    private func makeSidebarButton(section: SettingsSection, selected: Bool, palette: ThemePalette) -> NSButton {
        let btn = NSButton(title: "  \(section.title)", target: self, action: #selector(handleSelectSection(_:)))
        btn.isBordered = false
        btn.alignment = .left
        btn.imagePosition = .imageLeft
        if let sym = NSImage(systemSymbolName: section.symbolName, accessibilityDescription: section.title) {
            btn.image = sym
        }
        btn.font = NSFont.systemFont(ofSize: 13, weight: selected ? .semibold : .regular)
        btn.contentTintColor = NSColor(rgbaHex: palette.fg)
        btn.wantsLayer = true
        btn.layer?.cornerRadius = CGFloat(PaneSetTokens.Radius.radiusControl)
        btn.layer?.backgroundColor = selected
            ? NSColor(rgbaHex: palette.surfaceHover).cgColor
            : NSColor.clear.cgColor
        btn.tag = section.rawValue
        btn.setAccessibilityRole(.button)
        btn.setAccessibilityLabel(section.title)
        btn.setAccessibilityValue(selected ? "已选中" : "未选中")
        sidebarButtons[section] = btn
        return btn
    }

    private func makeSegmentChip(title: String, selected: Bool, palette: ThemePalette) -> NSButton {
        let btn = NSButton(title: title, target: nil, action: nil)
        btn.isBordered = false
        btn.wantsLayer = true
        btn.layer?.cornerRadius = CGFloat(PaneSetTokens.Radius.radiusControl)
        btn.layer?.backgroundColor = NSColor(rgbaHex: selected ? palette.surfaceRaised : palette.surfaceSubtle).cgColor
        btn.layer?.borderWidth = selected ? 1.5 : 1
        btn.layer?.borderColor = NSColor(rgbaHex: selected ? palette.focus : palette.rule).cgColor
        btn.contentTintColor = NSColor(rgbaHex: selected ? palette.fg : palette.fgSoft)
        btn.font = NSFont.systemFont(ofSize: 12, weight: selected ? .semibold : .regular)
        btn.setAccessibilityRole(.button)
        btn.setAccessibilityLabel(title)
        btn.setAccessibilityValue(selected ? "已选中" : "未选中")
        return btn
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

    private func addSeparator(in root: NSView, x: CGFloat, y: CGFloat, width: CGFloat, palette: ThemePalette) {
        let sep = NSView(frame: NSRect(x: x, y: y, width: width, height: 1))
        sep.wantsLayer = true
        sep.layer?.backgroundColor = NSColor(rgbaHex: palette.hairline).cgColor
        root.addSubview(sep)
    }

    @objc private func handleSelectSection(_ sender: NSButton) {
        if let sec = SettingsSection(rawValue: sender.tag) {
            if selectedSection != sec {
                lastLoginItemError = nil
            }
            selectedSection = sec
            render()
        }
    }

    @objc private func handleCloseWindow() {
        window?.close()
    }

    @objc private func handleToggleShortcutsGuide() {
        showPanelShortcutsGuide.toggle()
        render()
    }

    @objc private func handleResetSectionDefaults() {
        settings.resetSectionDefaults(selectedSection)
        if selectedSection == .general {
            lastLoginItemError = nil
            if loginItemManager.currentState().isSwitchOn {
                let updated = loginItemManager.setEnabled(false)
                if case let .error(message) = updated {
                    lastLoginItemError = message
                }
                settings.setLaunchAtLogin(loginItemManager.currentState().isSwitchOn)
            }
        }
        onBindingsChanged?()
        onSettingsChanged?()
        render()
    }

    @objc private func handleToggleMenuBarIcon(_ sender: NSSwitch) {
        settings.setShowMenuBarIcon(sender.state == .on)
        onSettingsChanged?()
    }

    @objc private func handleToggleLoginItem(_ sender: NSSwitch) {
        let updated = loginItemManager.setEnabled(sender.state == .on)
        if case let .error(message) = updated {
            lastLoginItemError = message
        } else {
            lastLoginItemError = nil
        }
        settings.setLaunchAtLogin(loginItemManager.currentState().isSwitchOn)
        onSettingsChanged?()
        render()
    }

    @objc private func handleOpenLoginItemsSettings() {
        loginItemManager.openSystemLoginItemsSettings()
    }

    @objc private func handleSelectDefaultArrangement(_ sender: NSButton) {
        let all = ArrangementKind.allCases
        guard sender.tag >= 0, sender.tag < all.count else { return }
        settings.setDefaultArrangement(all[sender.tag])
        onSettingsChanged?()
        render()
    }

    @objc private func handleSelectGap(_ sender: NSButton) {
        settings.setDefaultGap(Int32(sender.tag))
        onSettingsChanged?()
        render()
    }

    @objc private func handleToggleDragEnabled(_ sender: NSSwitch) {
        settings.setDragEnabled(sender.state == .on)
        onSettingsChanged?()
        render()
    }

    @objc private func handleToggleDragModifier(_ sender: NSButton) {
        let bit = DragModifierMask(rawValue: UInt8(clamping: sender.tag))
        settings.toggleDragModifierBit(bit)
        onSettingsChanged?()
        render()
    }

    @objc private func handleToggleDefaultLiveGroup(_ sender: NSSwitch) {
        settings.setDefaultCreateLiveGroup(sender.state == .on)
        onSettingsChanged?()
    }

    @objc private func handleSelectTheme(_ sender: NSButton) {
        let modes: [ThemeMode] = [.system, .light, .dark]
        guard sender.tag >= 0, sender.tag < modes.count else { return }
        settings.setThemeMode(modes[sender.tag])
        onSettingsChanged?()
        render()
    }

    @objc private func handleTransparencySlider(_ sender: NSSlider) {
        settings.setBackgroundTransparencyPercent(Int(sender.doubleValue.rounded()))
        onSettingsChanged?()
        render()
    }

    @objc private func handleTogglePaper(_ sender: NSSwitch) {
        settings.setUsePaperInLight(sender.state == .on)
        onSettingsChanged?()
        render()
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
        requestScreenCaptureHandler()
        render()
    }
}
