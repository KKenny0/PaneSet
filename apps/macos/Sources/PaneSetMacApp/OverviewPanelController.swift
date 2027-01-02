import AppKit
import Carbon
import Foundation
import PaneSetMacCore

@MainActor
private final class OverviewHUDPanel: NSPanel {
    var onKeyEvent: ((NSEvent) -> Bool)?

    override var canBecomeKey: Bool { true }
    override var canBecomeMain: Bool { true }

    override func keyDown(with event: NSEvent) {
        if onKeyEvent?(event) == true {
            return
        }
        super.keyDown(with: event)
    }

    override func performKeyEquivalent(with event: NSEvent) -> Bool {
        if onKeyEvent?(event) == true {
            return true
        }
        return super.performKeyEquivalent(with: event)
    }
}

@MainActor
final class OverviewPanelController: NSObject, NSTextFieldDelegate {
    private let panel: OverviewHUDPanel
    private let preferences: PreferencesStore
    private let mediaCache: AppIconAndThumbnailCache
    private let viewModel = OverviewViewModel()
    private var rpcClient: PaneSetRPCClientProtocol?
    private var prefObserverId: UUID?

    private weak var searchFieldRef: NSTextField?
    private var currentColumns: Int = 3

    var onOpenSettings: (() -> Void)?
    var onArrangementCommitted: ((OperationReport, DisplayArea?) -> Void)?
    var onLiveGroupReplaced: ((LiveGroupInfo?, DisplayArea?) -> Void)?
    var onStageStartRequested: (([WindowId]) -> Void)?

    init(preferences: PreferencesStore, mediaCache: AppIconAndThumbnailCache) {
        self.preferences = preferences
        self.mediaCache = mediaCache
        self.panel = OverviewHUDPanel(
            contentRect: NSRect(x: 0, y: 0, width: 1020, height: 700),
            styleMask: [.borderless, .nonactivatingPanel],
            backing: .buffered,
            defer: false
        )
        super.init()

        panel.isFloatingPanel = true
        panel.level = .floating
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary]
        panel.backgroundColor = .clear
        panel.isOpaque = false
        panel.hasShadow = true
        panel.onKeyEvent = { [weak self] event in
            self?.handlePanelKeyEvent(event) ?? false
        }

        prefObserverId = preferences.addObserver { [weak self] in
            guard let self, self.panel.isVisible else { return }
            self.render()
        }
    }

    deinit {
        if let id = prefObserverId {
            Task { @MainActor [preferences] in
                preferences.removeObserver(id)
            }
        }
    }

    var isVisible: Bool {
        panel.isVisible
    }

    func present(
        client: PaneSetRPCClientProtocol,
        scope: OverviewScope
    ) {
        self.rpcClient = client
        let ownPID = ProcessInfo.processInfo.processIdentifier
        let frontApp = NSWorkspace.shared.frontmostApplication
        let previousPID: Int32? = (frontApp != nil && frontApp?.processIdentifier != ownPID)
            ? frontApp?.processIdentifier
            : nil

        let pointer = currentCGPointerLocation()
        guard let overview = try? client.hudOverview() else {
            return
        }
        let activeGroup = try? client.liveGroupGet()

        mediaCache.clearThumbnails()
        viewModel.open(
            overview: overview,
            scope: scope,
            previousFrontmostPID: previousPID,
            pointerLocation: pointer,
            screenCaptureAuthorized: mediaCache.isScreenCaptureAuthorized,
            activeLiveGroup: activeGroup,
            defaultLayout: preferences.defaultArrangement,
            defaultGap: preferences.defaultGap,
            defaultCreateLiveGroup: preferences.defaultCreateLiveGroup
        )

        positionPanelOnTargetScreen()
        render()

        let duration = preferences.currentPalette.effectiveAnimationDuration(
            baseMs: PaneSetTokens.Motion.timeFast,
            accessibility: preferences.accessibility
        )
        if duration > 0 {
            panel.alphaValue = 0
            panel.makeKeyAndOrderFront(nil)
            NSApp.activate(ignoringOtherApps: true)
            NSAnimationContext.runAnimationGroup { ctx in
                ctx.duration = duration
                panel.animator().alphaValue = 1
            }
        } else {
            panel.alphaValue = 1
            panel.makeKeyAndOrderFront(nil)
            NSApp.activate(ignoringOtherApps: true)
        }
        panel.makeFirstResponder(nil)
    }

    func dismiss(restorePreviousFocus: Bool) {
        let targetPID = viewModel.previousFrontmostPID
        panel.orderOut(nil)
        if restorePreviousFocus, let pid = targetPID,
           let app = NSRunningApplication(processIdentifier: pid)
        {
            app.activate()
        }
    }

    private func resolveTargetNSScreen() -> NSScreen? {
        if let targetId = viewModel.targetDisplay?.id {
            let key = NSDeviceDescriptionKey("NSScreenNumber")
            if let matched = NSScreen.screens.first(where: { screen in
                (screen.deviceDescription[key] as? NSNumber)?.uint64Value == targetId
            }) {
                return matched
            }
        }
        return NSScreen.main ?? NSScreen.screens.first
    }

    private func positionPanelOnTargetScreen() {
        let screen = resolveTargetNSScreen()
        let visible = screen?.visibleFrame ?? NSRect(x: 0, y: 0, width: 1280, height: 800)
        let width = min(CGFloat(PaneSetTokens.Size.shellMax), max(840, visible.width * 0.78))
        let height = min(760, max(560, visible.height * 0.78))
        let origin = NSPoint(
            x: visible.midX - width * 0.5,
            y: visible.midY - height * 0.5
        )
        panel.setFrame(NSRect(origin: origin, size: NSSize(width: width, height: height)), display: false)
    }

    private func currentCGPointerLocation() -> Point {
        let loc = NSEvent.mouseLocation
        let primaryHeight = NSScreen.screens.first?.frame.height ?? 1080
        return Point(x: Int32(loc.x), y: Int32(primaryHeight - loc.y))
    }

    private func isSearchFieldComposing() -> Bool {
        guard let editor = panel.firstResponder as? NSTextView else {
            return false
        }
        return editor.hasMarkedText()
    }

    private func handlePanelKeyEvent(_ event: NSEvent) -> Bool {
        let isComposing = isSearchFieldComposing()
        let modifiers = event.modifierFlags.intersection(.deviceIndependentFlagsMask)
        let hasCommand = modifiers.contains(.command)
        let hasShift = modifiers.contains(.shift)

        let keyInput: OverviewKeyInput?
        switch Int(event.keyCode) {
        case kVK_Return, kVK_ANSI_KeypadEnter:
            keyInput = .enter
        case kVK_Escape:
            keyInput = .escape
        case kVK_Tab:
            keyInput = .tab(shift: hasShift)
        case kVK_UpArrow:
            keyInput = .arrowUp(command: hasCommand)
        case kVK_DownArrow:
            keyInput = .arrowDown(command: hasCommand)
        case kVK_LeftArrow:
            keyInput = .arrowLeft
        case kVK_RightArrow:
            keyInput = .arrowRight
        default:
            if let chars = event.charactersIgnoringModifiers, !chars.isEmpty {
                keyInput = .character(chars, command: hasCommand)
            } else {
                keyInput = nil
            }
        }

        guard let input = keyInput else { return false }
        let outcome = viewModel.handleKey(
            input,
            isComposing: isComposing,
            columns: currentColumns,
            rpcClient: rpcClient
        )

        switch outcome {
        case .passToIME, .passToTextField:
            return false
        case .focusSearchField:
            render()
            if let field = searchFieldRef {
                panel.makeFirstResponder(field)
            }
            return true
        case .openSettings:
            onOpenSettings?()
            return true
        case .handled, .validationFailed, .submissionFailed:
            render()
            if viewModel.focusArea != .searchField {
                panel.makeFirstResponder(nil)
            }
            return true
        case let .submitted(report):
            let display = viewModel.targetDisplay
            dismiss(restorePreviousFocus: false)
            onArrangementCommitted?(report, display)
            return true
        case let .replacedLiveGroup(updatedGroup):
            let display = viewModel.targetDisplay
            dismiss(restorePreviousFocus: false)
            onLiveGroupReplaced?(updatedGroup, display)
            return true
        case let .dismissedAndRestoreFocus(pid):
            panel.orderOut(nil)
            if let pid, let app = NSRunningApplication(processIdentifier: pid) {
                app.activate()
            }
            return true
        }
    }

    func controlTextDidChange(_ obj: Notification) {
        guard let field = obj.object as? NSTextField else { return }
        if isSearchFieldComposing() { return }
        viewModel.setSearchQuery(field.stringValue)
        render(preserveSearchFocus: true)
    }

    private func render(preserveSearchFocus: Bool = false) {
        let palette = preferences.currentPalette
        let acc = preferences.accessibility
        let bounds = NSRect(origin: .zero, size: panel.frame.size)

        let root = FlippedView(frame: bounds)
        root.wantsLayer = true
        root.layer?.cornerRadius = CGFloat(PaneSetTokens.Radius.radiusShell)
        root.layer?.masksToBounds = true
        root.layer?.backgroundColor = NSColor(rgbaHex: palette.canvas).cgColor

        if !acc.reduceTransparency {
            let effect = NSVisualEffectView(frame: bounds)
            effect.material = palette.resolved == .dark ? .hudWindow : .popover
            effect.blendingMode = .behindWindow
            effect.state = .active
            effect.alphaValue = 0.72
            root.addSubview(effect)
        }

        let outerPad: CGFloat = 14
        let footerH: CGFloat = 44
        let sidebarW: CGFloat = viewModel.isSortSidebarOpen ? 296 : 0
        let jointH = CGFloat(PaneSetTokens.Shape.jointRow)
        let jointV = CGFloat(PaneSetTokens.Shape.jointPair)

        let mainRect: CGRect
        let bottomBarRect: CGRect?
        let sidebarRect: CGRect?

        if viewModel.isSortSidebarOpen {
            let usableH = bounds.height - outerPad * 2 - footerH - 8
            mainRect = CGRect(
                x: outerPad,
                y: outerPad,
                width: bounds.width - outerPad * 2 - sidebarW - jointH,
                height: usableH
            )
            sidebarRect = CGRect(
                x: mainRect.maxX + jointH,
                y: outerPad,
                width: sidebarW,
                height: usableH
            )
            bottomBarRect = nil
        } else {
            let barH: CGFloat = 68
            let mainH = bounds.height - outerPad * 2 - footerH - barH - jointV - 8
            mainRect = CGRect(x: outerPad, y: outerPad, width: bounds.width - outerPad * 2, height: mainH)
            bottomBarRect = CGRect(x: outerPad, y: mainRect.maxY + jointV, width: mainRect.width, height: barH)
            sidebarRect = nil
        }

        let joinedCanvas = JoinedPanelsCanvasView(frame: bounds)
        joinedCanvas.panelFillColor = preferences.effectivePanelFillColor()
        joinedCanvas.borderColor = NSColor(rgbaHex: palette.effectiveBorderColor(accessibility: acc))
        let panelRadius = CGFloat(PaneSetTokens.Radius.radiusPanel)
        var panelSpecs = [JoinedPanelSpec(rect: mainRect, cornerRadius: panelRadius)]
        var jointSpecs: [JointConnectionSpec] = []

        if let bar = bottomBarRect {
            panelSpecs.append(JoinedPanelSpec(rect: bar, cornerRadius: panelRadius))
            jointSpecs.append(JointConnectionSpec(
                axis: .vertical,
                relation: .pair,
                origin: CGPoint(x: mainRect.minX, y: mainRect.maxY),
                span: Double(mainRect.width),
                corner: Double(panelRadius),
                progress: 0
            ))
        }
        if let side = sidebarRect {
            panelSpecs.append(JoinedPanelSpec(rect: side, cornerRadius: panelRadius))
            jointSpecs.append(JointConnectionSpec(
                axis: .horizontal,
                relation: .pair,
                origin: CGPoint(x: mainRect.maxX, y: mainRect.minY),
                span: Double(mainRect.height),
                corner: Double(panelRadius),
                progress: 0
            ))
        }
        joinedCanvas.panels = panelSpecs
        joinedCanvas.joints = jointSpecs
        root.addSubview(joinedCanvas)

        renderTopBar(in: root, rect: CGRect(x: mainRect.minX + 16, y: mainRect.minY + 12, width: mainRect.width - 32, height: 38), palette: palette)
        renderCardGrid(
            in: root,
            rect: CGRect(x: mainRect.minX + 16, y: mainRect.minY + 60, width: mainRect.width - 32, height: mainRect.height - 74),
            palette: palette
        )

        if let bar = bottomBarRect {
            renderCollapsedBottomBar(in: root, rect: bar, palette: palette)
        }
        if let side = sidebarRect {
            renderSortSidebar(in: root, rect: side, palette: palette)
        }

        let footerRect = CGRect(
            x: outerPad,
            y: bounds.height - outerPad - footerH + 4,
            width: bounds.width - outerPad * 2,
            height: footerH - 4
        )
        renderFooterHints(in: root, rect: footerRect, palette: palette)

        panel.contentView = root
        if preserveSearchFocus, let field = searchFieldRef {
            panel.makeFirstResponder(field)
            field.currentEditor()?.selectedRange = NSRange(location: field.stringValue.utf16.count, length: 0)
        }
    }

    private func renderTopBar(in root: NSView, rect: CGRect, palette: ThemePalette) {
        var x = rect.minX
        let mark = PaneSetMarkView(frame: NSRect(x: x, y: rect.minY + 8, width: 22, height: 22))
        mark.tintColor = NSColor(rgbaHex: palette.brand)
        root.addSubview(mark)
        x += 30

        if !viewModel.isSortSidebarOpen {
            let title = makeLabel("选窗排布", size: 16, weight: .semibold, color: NSColor(rgbaHex: palette.fg))
            title.frame = NSRect(x: x, y: rect.minY + 8, width: 76, height: 22)
            root.addSubview(title)
            x += 84
        }

        let allBtn = makeChipButton("全部", selected: viewModel.scope == .all, palette: palette)
        allBtn.frame = NSRect(x: x, y: rect.minY + 4, width: 48, height: 28)
        allBtn.target = self
        allBtn.action = #selector(handleScopeAll)
        root.addSubview(allBtn)
        x += 52

        let curBtn = makeChipButton("本屏", selected: viewModel.scope == .currentDisplay, palette: palette)
        curBtn.frame = NSRect(x: x, y: rect.minY + 4, width: 48, height: 28)
        curBtn.target = self
        curBtn.action = #selector(handleScopeCurrent)
        root.addSubview(curBtn)
        x += 60

        for (idx, display) in viewModel.displays.prefix(3).enumerated() {
            let name = viewModel.displayName(for: display.id)
            let isSelected = viewModel.targetDisplay?.id == display.id
            let chip = makeChipButton(name, selected: isSelected, palette: palette)
            chip.frame = NSRect(x: x, y: rect.minY + 4, width: 58, height: 28)
            chip.tag = idx
            chip.target = self
            chip.action = #selector(handleSelectDisplay(_:))
            root.addSubview(chip)
            x += 62
        }

        let searchW: CGFloat = min(220, max(140, rect.maxX - x - 150))
        let searchField = NSTextField(frame: NSRect(x: rect.maxX - searchW, y: rect.minY + 4, width: searchW, height: 30))
        searchField.placeholderString = "搜索窗口  ⌘F"
        searchField.stringValue = viewModel.searchQuery
        searchField.font = NSFont.systemFont(ofSize: 13)
        searchField.textColor = NSColor(rgbaHex: palette.fg)
        searchField.isBezeled = false
        searchField.drawsBackground = true
        searchField.backgroundColor = NSColor(rgbaHex: palette.surfaceSubtle)
        searchField.wantsLayer = true
        searchField.layer?.cornerRadius = CGFloat(PaneSetTokens.Radius.radiusControl)
        searchField.layer?.borderWidth = viewModel.focusArea == .searchField ? 2 : 1
        searchField.layer?.borderColor = NSColor(rgbaHex: viewModel.focusArea == .searchField ? palette.focus : palette.rule).cgColor
        searchField.delegate = self
        searchField.setAccessibilityLabel("搜索窗口")
        root.addSubview(searchField)
        self.searchFieldRef = searchField

        let recent3 = makePlainButton("最近 3 窗", color: NSColor(rgbaHex: palette.fgSoft))
        recent3.frame = NSRect(x: searchField.frame.minX - 72, y: rect.minY + 6, width: 66, height: 24)
        recent3.target = self
        recent3.action = #selector(handleRecentThree)
        root.addSubview(recent3)

        let recent2 = makePlainButton("最近 2 窗", color: NSColor(rgbaHex: palette.fgSoft))
        recent2.frame = NSRect(x: recent3.frame.minX - 70, y: rect.minY + 6, width: 66, height: 24)
        recent2.target = self
        recent2.action = #selector(handleRecentTwo)
        root.addSubview(recent2)
    }

    private func renderCardGrid(in root: NSView, rect: CGRect, palette: ThemePalette) {
        let columns = OverviewViewModel.columnCount(forPanelWidth: Double(rect.width))
        currentColumns = columns
        let items = viewModel.cardItems(columns: columns)
        let gap: CGFloat = CGFloat(PaneSetTokens.Spacing.space14)
        let cardW = (rect.width - gap * CGFloat(columns - 1)) / CGFloat(columns)
        let cardH: CGFloat = 176

        let scrollView = NSScrollView(frame: rect)
        scrollView.drawsBackground = false
        scrollView.hasVerticalScroller = true
        scrollView.autohidesScrollers = true

        let rows = max(1, (items.count + columns - 1) / columns)
        let minimized = viewModel.minimizedWindows
        let minSectionH: CGFloat = minimized.isEmpty ? 0 : (viewModel.isMinimizedExpanded ? CGFloat(36 + minimized.count * 26) : 34)
        let contentH = max(rect.height, CGFloat(rows) * (cardH + gap) + minSectionH + 12)
        let docView = FlippedView(frame: NSRect(x: 0, y: 0, width: rect.width, height: contentH))

        for (index, item) in items.enumerated() {
            let col = index % columns
            let row = index / columns
            let cardFrame = CGRect(
                x: CGFloat(col) * (cardW + gap),
                y: CGFloat(row) * (cardH + gap),
                width: cardW,
                height: cardH
            )
            let cardView = makeWindowCard(item: item, index: index, frame: cardFrame, palette: palette)
            docView.addSubview(cardView)
        }

        if !minimized.isEmpty {
            let minY = CGFloat(rows) * (cardH + gap) + 4
            let toggleTitle = "\(viewModel.isMinimizedExpanded ? "▾" : "▸") 最小化窗口（\(minimized.count)）— 最小化窗口不参与排布"
            let toggleBtn = makePlainButton(toggleTitle, color: NSColor(rgbaHex: palette.fgNote))
            toggleBtn.alignment = .left
            toggleBtn.frame = NSRect(x: 2, y: minY, width: rect.width - 4, height: 26)
            toggleBtn.target = self
            toggleBtn.action = #selector(handleToggleMinimized)
            docView.addSubview(toggleBtn)

            if viewModel.isMinimizedExpanded {
                var my = minY + 30
                for win in minimized {
                    let row = makeLabel("• \(win.appName) — \(win.title)", size: 12, weight: .regular, color: NSColor(rgbaHex: palette.fgInactive))
                    row.frame = NSRect(x: 16, y: my, width: rect.width - 32, height: 20)
                    docView.addSubview(row)
                    my += 24
                }
            }
        }

        scrollView.documentView = docView
        root.addSubview(scrollView)
    }

    private func makeWindowCard(item: OverviewCardItem, index: Int, frame: CGRect, palette: ThemePalette) -> NSView {
        let container = FlippedView(frame: frame)
        let previewH = frame.height - 28

        if item.isKeyboardFocused {
            let focusRing = NSView(frame: CGRect(x: -3, y: -3, width: frame.width + 6, height: previewH + 6))
            focusRing.wantsLayer = true
            focusRing.layer?.cornerRadius = CGFloat(PaneSetTokens.Radius.radiusTile) + 3
            focusRing.layer?.borderWidth = CGFloat(PaneSetTokens.Shape.focusWidth)
            focusRing.layer?.borderColor = NSColor(rgbaHex: palette.focus).cgColor
            container.addSubview(focusRing)
        }

        let previewBox = NSButton(frame: CGRect(x: 0, y: 0, width: frame.width, height: previewH))
        previewBox.isBordered = false
        previewBox.title = ""
        previewBox.wantsLayer = true
        previewBox.layer?.cornerRadius = CGFloat(PaneSetTokens.Radius.radiusTile)
        previewBox.layer?.backgroundColor = NSColor(rgbaHex: palette.surfaceSubtle).cgColor
        previewBox.layer?.borderWidth = item.selectionOrder != nil ? 1.5 : 1.0
        previewBox.layer?.borderColor = NSColor(rgbaHex: item.selectionOrder != nil ? palette.fg : palette.rule).cgColor
        previewBox.tag = index
        previewBox.target = self
        previewBox.action = #selector(handleCardClick(_:))
        let cardTitleText = item.window.title.isEmpty ? item.window.appName : item.window.title
        previewBox.setAccessibilityRole(.button)
        previewBox.setAccessibilityLabel("\(item.window.appName)，\(cardTitleText)，\(item.displayName)")
        previewBox.setAccessibilityValue(item.selectionOrder.map { "已选中第 \($0) 位" } ?? "未选中")
        if let hint = item.keyHint {
            previewBox.setAccessibilityHelp("按 \(hint) 键切换选中，按回车确认排布")
        }

        if !item.usesFallbackIconCard, let thumb = mediaCache.cachedThumbnail(for: item.window.id) {
            let imgView = NSImageView(frame: previewBox.bounds.insetBy(dx: 4, dy: 4))
            imgView.image = thumb
            imgView.imageScaling = .scaleProportionallyUpOrDown
            previewBox.addSubview(imgView)
        } else {
            let icon = mediaCache.icon(forPID: item.window.identity.pid)
            let iconSize: CGFloat = 44
            let iconView = NSImageView(frame: CGRect(
                x: (frame.width - iconSize) * 0.5,
                y: (previewH - iconSize) * 0.5,
                width: iconSize,
                height: iconSize
            ))
            iconView.image = icon
            iconView.imageScaling = .scaleProportionallyUpOrDown
            previewBox.addSubview(iconView)

            if !item.usesFallbackIconCard {
                mediaCache.loadThumbnailIfAuthorized(for: item.window.id) { [weak self] _ in
                    self?.render()
                }
            }
        }

        if let hint = item.keyHint {
            let keyCap = NSTextField(labelWithString: hint)
            keyCap.alignment = .center
            keyCap.font = NSFont.systemFont(ofSize: 11, weight: .semibold)
            keyCap.textColor = NSColor(rgbaHex: palette.hintFg)
            keyCap.wantsLayer = true
            keyCap.layer?.backgroundColor = NSColor(rgbaHex: palette.hintBg).cgColor
            keyCap.layer?.cornerRadius = CGFloat(PaneSetTokens.Radius.radiusKey)
            keyCap.layer?.borderWidth = 0.5
            keyCap.layer?.borderColor = NSColor(rgbaHex: palette.rule).cgColor
            keyCap.frame = NSRect(x: 8, y: 8, width: 22, height: 22)
            previewBox.addSubview(keyCap)
        }

        if let order = item.selectionOrder {
            let badge = NSTextField(labelWithString: "\(order)")
            badge.alignment = .center
            badge.font = NSFont.systemFont(ofSize: 11, weight: .bold)
            badge.textColor = NSColor(rgbaHex: palette.indexFg)
            badge.wantsLayer = true
            badge.layer?.backgroundColor = NSColor(rgbaHex: palette.indexBg).cgColor
            badge.layer?.cornerRadius = 11
            badge.frame = NSRect(x: frame.width - 30, y: 8, width: 22, height: 22)
            previewBox.addSubview(badge)
        }

        container.addSubview(previewBox)

        let smallIcon = NSImageView(frame: CGRect(x: 2, y: previewH + 6, width: 16, height: 16))
        smallIcon.image = mediaCache.icon(forPID: item.window.identity.pid)
        container.addSubview(smallIcon)

        let screenLabel = makeLabel(item.displayName, size: 11, weight: .regular, color: NSColor(rgbaHex: palette.fgNote))
        screenLabel.alignment = .right
        screenLabel.frame = CGRect(x: frame.width - 48, y: previewH + 6, width: 46, height: 16)
        container.addSubview(screenLabel)

        let titleText = item.window.title.isEmpty ? item.window.appName : item.window.title
        let titleLabel = makeLabel(titleText, size: 12, weight: .medium, color: NSColor(rgbaHex: palette.fg))
        titleLabel.lineBreakMode = .byTruncatingTail
        titleLabel.frame = CGRect(x: 22, y: previewH + 6, width: frame.width - 74, height: 18)
        container.addSubview(titleLabel)

        return container
    }

    private func renderCollapsedBottomBar(in root: NSView, rect: CGRect, palette: ThemePalette) {
        if viewModel.isReplacingLiveGroupSlot {
            let prompt = makeLabel("选择要替换的活组槽位（按 1–\(viewModel.replacementSlots.count) 或回车确认）：", size: 12, weight: .semibold, color: NSColor(rgbaHex: palette.fg))
            prompt.frame = NSRect(x: rect.minX + 16, y: rect.minY + 10, width: 320, height: 18)
            root.addSubview(prompt)

            var sx = rect.minX + 16
            let slotW: CGFloat = min(180, max(110, (rect.width - 230) / CGFloat(max(1, viewModel.replacementSlots.count))))
            for slot in viewModel.replacementSlots {
                let isSelected = slot.slotIndex == viewModel.selectedReplacementSlotIndex
                let title = slot.window.title.isEmpty ? slot.window.appName : slot.window.title
                let btn = makeChipButton("槽位 \(slot.slotIndex + 1) · \(title)", selected: isSelected, palette: palette)
                btn.frame = NSRect(x: sx, y: rect.minY + 32, width: slotW, height: 28)
                btn.tag = slot.slotIndex
                btn.target = self
                btn.action = #selector(handleReplaceSlotClick(_:))
                root.addSubview(btn)
                sx += slotW + 8
            }

            let confirmReplace = makePrimaryButton("替换槽位  Enter", enabled: true, palette: palette)
            confirmReplace.frame = CGRect(x: rect.maxX - 148, y: rect.minY + 14, width: 132, height: 40)
            confirmReplace.target = self
            confirmReplace.action = #selector(handleConfirmReplace)
            root.addSubview(confirmReplace)

            let cancelReplace = makePlainButton("取消", color: NSColor(rgbaHex: palette.fgSoft))
            cancelReplace.frame = NSRect(x: confirmReplace.frame.minX - 54, y: rect.minY + 20, width: 44, height: 28)
            cancelReplace.target = self
            cancelReplace.action = #selector(handleCancelReplace)
            root.addSubview(cancelReplace)
            return
        }

        let selected = viewModel.selectedWindows
        var x = rect.minX + 16
        for (idx, win) in selected.prefix(3).enumerated() {
            let chip = NSView(frame: CGRect(x: x, y: rect.minY + 12, width: 44, height: 44))
            chip.wantsLayer = true
            chip.layer?.cornerRadius = 8
            chip.layer?.backgroundColor = NSColor(rgbaHex: palette.surfaceSubtle).cgColor
            let icon = NSImageView(frame: CGRect(x: 12, y: 14, width: 20, height: 20))
            icon.image = mediaCache.icon(forPID: win.identity.pid)
            chip.addSubview(icon)
            let num = makeLabel("\(idx + 1)", size: 10, weight: .semibold, color: NSColor(rgbaHex: palette.fgSoft))
            num.frame = CGRect(x: 4, y: 2, width: 12, height: 12)
            chip.addSubview(num)
            root.addSubview(chip)
            x += 50
        }

        let summaryBtn = makePlainButton("已选 \(selected.count) 窗 ›", color: NSColor(rgbaHex: palette.fg))
        summaryBtn.font = NSFont.systemFont(ofSize: 13, weight: .semibold)
        summaryBtn.frame = NSRect(x: x + 4, y: rect.minY + 14, width: 86, height: 22)
        summaryBtn.target = self
        summaryBtn.action = #selector(handleToggleSortSidebar)
        root.addSubview(summaryBtn)

        let screenSub = makeLabel(viewModel.targetDisplay.map { viewModel.displayName(for: $0.id) } ?? "主屏", size: 11, weight: .regular, color: NSColor(rgbaHex: palette.fgNote))
        screenSub.frame = NSRect(x: x + 8, y: rect.minY + 38, width: 64, height: 16)
        root.addSubview(screenSub)

        let swapBtn = makePlainButton("⇄", color: NSColor(rgbaHex: palette.fgSoft))
        swapBtn.frame = NSRect(x: x + 94, y: rect.minY + 20, width: 28, height: 28)
        swapBtn.setAccessibilityLabel("轮换已选窗口顺序")
        swapBtn.target = self
        swapBtn.action = #selector(handleRotateOrder)
        root.addSubview(swapBtn)

        let confirmBtn = makePrimaryButton("确认排布  Enter", enabled: viewModel.canSubmit, palette: palette)
        confirmBtn.frame = CGRect(x: rect.maxX - 148, y: rect.minY + 14, width: 132, height: 40)
        confirmBtn.target = self
        confirmBtn.action = #selector(handleConfirm)
        root.addSubview(confirmBtn)

        var controlsRight = confirmBtn.frame.minX - 8
        if !viewModel.selectedIds.isEmpty {
            let isSingle = viewModel.selectedIds.count == 1
            let stageTitle = isSingle ? "单窗演示" : "演示 (\(viewModel.selectedIds.count))"
            let stageW: CGFloat = isSingle ? 72 : 76
            let stageBtn = makeChipButton(stageTitle, selected: false, palette: palette)
            stageBtn.frame = NSRect(x: controlsRight - stageW, y: rect.minY + 16, width: stageW, height: 36)
            stageBtn.target = self
            stageBtn.action = #selector(handleStartStage)
            stageBtn.setAccessibilityLabel(isSingle ? "启动单窗零泄密演示" : "启动多源零泄密演示")
            root.addSubview(stageBtn)
            controlsRight -= (stageW + 8)
        }
        if viewModel.canReplaceLiveGroupSlot {
            let replaceBtn = makeChipButton("替换槽位  ⌘R", selected: false, palette: palette)
            replaceBtn.frame = NSRect(x: controlsRight - 100, y: rect.minY + 16, width: 100, height: 36)
            replaceBtn.target = self
            replaceBtn.action = #selector(handleStartReplace)
            root.addSubview(replaceBtn)
            controlsRight -= 108
        }

        let linkSwitch = NSSwitch(frame: NSRect(x: controlsRight - 42, y: rect.minY + 22, width: 42, height: 24))
        linkSwitch.state = viewModel.liveGroupEnabled ? .on : .off
        linkSwitch.setAccessibilityLabel("排布后创建活组联动")
        linkSwitch.target = self
        linkSwitch.action = #selector(handleToggleLiveGroup(_:))
        root.addSubview(linkSwitch)

        let linkLabel = makeLabel("联动", size: 13, weight: .medium, color: NSColor(rgbaHex: palette.fg))
        linkLabel.frame = NSRect(x: linkSwitch.frame.minX - 34, y: rect.minY + 25, width: 30, height: 18)
        root.addSubview(linkLabel)

        let layouts = ArrangementKind.allCases
        let leftBound = swapBtn.frame.maxX + 10
        let rightBound = linkLabel.frame.minX - 10
        let availableLayoutW = max(120, rightBound - leftBound)
        let layoutGap: CGFloat = 6
        let layoutBtnW = min(56, max(36, floor((availableLayoutW - layoutGap * CGFloat(layouts.count - 1)) / CGFloat(layouts.count))))
        let totalLayoutW = CGFloat(layouts.count) * layoutBtnW + CGFloat(layouts.count - 1) * layoutGap
        let layoutStartX = leftBound + max(0, (availableLayoutW - totalLayoutW) * 0.5)
        for (idx, kind) in layouts.enumerated() {
            let btn = makeChipButton(kind.displayName, selected: viewModel.layout == kind, palette: palette)
            btn.frame = CGRect(x: layoutStartX + CGFloat(idx) * (layoutBtnW + layoutGap), y: rect.minY + 16, width: layoutBtnW, height: 36)
            btn.tag = idx
            btn.target = self
            btn.action = #selector(handleSelectLayout(_:))
            root.addSubview(btn)
        }
    }

    private func renderSortSidebar(in root: NSView, rect: CGRect, palette: ThemePalette) {
        let pad: CGFloat = 14
        let innerW = rect.width - pad * 2
        var y = rect.minY + 14

        let header = makeLabel("排布预览", size: 14, weight: .semibold, color: NSColor(rgbaHex: palette.fg))
        header.frame = NSRect(x: rect.minX + pad, y: y, width: 90, height: 20)
        root.addSubview(header)

        let meta = makeLabel(
            "\(viewModel.targetDisplay.map { viewModel.displayName(for: $0.id) } ?? "主屏") · 已选 \(viewModel.selectedIds.count) 窗",
            size: 12,
            weight: .regular,
            color: NSColor(rgbaHex: palette.fgNote)
        )
        meta.alignment = .right
        meta.frame = NSRect(x: rect.maxX - pad - 150, y: y + 1, width: 150, height: 18)
        root.addSubview(meta)
        y += 28

        let preview = LayoutPreviewCanvasView(frame: CGRect(x: rect.minX + pad, y: y, width: innerW, height: 132))
        preview.palette = palette
        preview.liveGroupEnabled = viewModel.liveGroupEnabled
        if let workArea = viewModel.targetDisplay?.workArea {
            preview.workArea = workArea
        }
        if case let .success(rects)? = viewModel.previewRects {
            preview.slotRects = rects
        } else {
            preview.slotRects = []
        }
        root.addSubview(preview)
        y += 140

        if viewModel.previewBelowMinSizeWarning {
            let warn = makeLabel("预警：部分槽位小于 240×160，建议减少窗口或改用网格", size: 11, weight: .medium, color: NSColor(rgbaHex: palette.warning))
            warn.frame = NSRect(x: rect.minX + pad, y: y, width: innerW, height: 16)
            root.addSubview(warn)
            y += 20
        }

        let layouts = ArrangementKind.allCases
        let btnW = (innerW - 18) / 4
        for (idx, kind) in layouts.enumerated() {
            let btn = makeChipButton(kind.displayName, selected: viewModel.layout == kind, palette: palette)
            btn.frame = CGRect(x: rect.minX + pad + CGFloat(idx) * (btnW + 6), y: y, width: btnW, height: 30)
            btn.tag = idx
            btn.target = self
            btn.action = #selector(handleSelectLayout(_:))
            root.addSubview(btn)
        }
        y += 42

        let backBtn = makePlainButton("‹ 已选 \(viewModel.selectedIds.count) 窗", color: NSColor(rgbaHex: palette.fg))
        backBtn.font = NSFont.systemFont(ofSize: 13, weight: .semibold)
        backBtn.frame = NSRect(x: rect.minX + pad, y: y, width: 92, height: 24)
        backBtn.target = self
        backBtn.action = #selector(handleToggleSortSidebar)
        root.addSubview(backBtn)

        let swapBtn = makePlainButton("⇄ 交换", color: NSColor(rgbaHex: palette.fgSoft))
        swapBtn.frame = NSRect(x: rect.minX + pad + 96, y: y, width: 58, height: 24)
        swapBtn.target = self
        swapBtn.action = #selector(handleRotateOrder)
        root.addSubview(swapBtn)

        if viewModel.canReplaceLiveGroupSlot {
            let replaceBtn = makePlainButton("替换槽位 ⌘R", color: NSColor(rgbaHex: palette.accent))
            replaceBtn.frame = NSRect(x: rect.minX + pad + 154, y: y, width: 82, height: 24)
            replaceBtn.target = self
            replaceBtn.action = #selector(handleStartReplace)
            root.addSubview(replaceBtn)
        }

        let linkSwitch = NSSwitch(frame: NSRect(x: rect.maxX - pad - 42, y: y, width: 42, height: 24))
        linkSwitch.state = viewModel.liveGroupEnabled ? .on : .off
        linkSwitch.setAccessibilityLabel("排布后创建活组联动")
        linkSwitch.target = self
        linkSwitch.action = #selector(handleToggleLiveGroup(_:))
        root.addSubview(linkSwitch)

        let linkLbl = makeLabel("联动", size: 12, weight: .medium, color: NSColor(rgbaHex: palette.fg))
        linkLbl.frame = NSRect(x: linkSwitch.frame.minX - 32, y: y + 3, width: 30, height: 18)
        root.addSubview(linkLbl)
        y += 34

        for (idx, win) in viewModel.selectedWindows.enumerated() {
            if y + 30 > rect.maxY - 12 { break }
            let badge = NSTextField(labelWithString: "\(idx + 1)")
            badge.alignment = .center
            badge.font = NSFont.systemFont(ofSize: 11, weight: .bold)
            badge.textColor = NSColor(rgbaHex: palette.indexFg)
            badge.wantsLayer = true
            badge.layer?.backgroundColor = NSColor(rgbaHex: palette.indexBg).cgColor
            badge.layer?.cornerRadius = 10
            badge.frame = NSRect(x: rect.minX + pad, y: y + 4, width: 20, height: 20)
            root.addSubview(badge)

            let title = makeLabel(win.title.isEmpty ? win.appName : win.title, size: 12, weight: .medium, color: NSColor(rgbaHex: palette.fg))
            title.lineBreakMode = .byTruncatingTail
            title.frame = NSRect(x: rect.minX + pad + 28, y: y + 5, width: innerW - 102, height: 18)
            root.addSubview(title)

            let upBtn = makePlainButton("↑", color: NSColor(rgbaHex: palette.fgSoft))
            upBtn.frame = NSRect(x: rect.maxX - pad - 68, y: y + 2, width: 20, height: 24)
            upBtn.setAccessibilityLabel("上移第 \(idx + 1) 位窗口")
            upBtn.tag = idx
            upBtn.target = self
            upBtn.action = #selector(handleMoveUp(_:))
            root.addSubview(upBtn)

            let downBtn = makePlainButton("↓", color: NSColor(rgbaHex: palette.fgSoft))
            downBtn.frame = NSRect(x: rect.maxX - pad - 46, y: y + 2, width: 20, height: 24)
            downBtn.setAccessibilityLabel("下移第 \(idx + 1) 位窗口")
            downBtn.tag = idx
            downBtn.target = self
            downBtn.action = #selector(handleMoveDown(_:))
            root.addSubview(downBtn)

            let removeBtn = makePlainButton("×", color: NSColor(rgbaHex: palette.fgSoft))
            removeBtn.frame = NSRect(x: rect.maxX - pad - 24, y: y + 2, width: 20, height: 24)
            removeBtn.setAccessibilityLabel("移除第 \(idx + 1) 位窗口")
            removeBtn.tag = idx
            removeBtn.target = self
            removeBtn.action = #selector(handleRemoveSelected(_:))
            root.addSubview(removeBtn)

            y += 32
        }
    }

    private func renderFooterHints(in root: NSView, rect: CGRect, palette: ThemePalette) {
        let hintText: String
        if let banner = viewModel.statusBanner {
            hintText = banner
        } else if viewModel.isReplacingLiveGroupSlot {
            hintText = "← → 或 1–\(viewModel.replacementSlots.count) 选择槽位  ·  Enter 确认替换  ·  Esc 返回选窗"
        } else if viewModel.isSortSidebarOpen {
            hintText = "⌘O 返回底栏  ·  ⌘↑↓ 排序  ·  ⌘Z 撤销选择  ·  ⌘, 设置  ·  Esc 收起"
        } else if viewModel.canReplaceLiveGroupSlot {
            hintText = "字母键选窗  ·  ⌘R 替换活组槽位  ·  ⌘O 展开排序  ·  ⌘0/1/2/3 布局  ·  ⌘, 设置"
        } else {
            hintText = "字母键选窗  ·  ⌘O 展开排序  ·  ⌘0/1/2/3 布局  ·  ⌘G 联动  ·  ⌘Z 撤销选择  ·  ⌘, 设置"
        }
        let hintLabel = makeLabel(
            hintText,
            size: 12,
            weight: .regular,
            color: NSColor(rgbaHex: viewModel.statusBanner != nil ? palette.warning : palette.fgNote)
        )
        hintLabel.frame = NSRect(x: rect.minX + 8, y: rect.minY + 10, width: rect.width - 260, height: 18)
        root.addSubview(hintLabel)

        var rightX = rect.maxX - 8
        if viewModel.isSortSidebarOpen {
            let confirmBtn = makePrimaryButton("确认排布  Enter", enabled: viewModel.canSubmit, palette: palette)
            confirmBtn.frame = NSRect(x: rightX - 132, y: rect.minY + 2, width: 132, height: 34)
            confirmBtn.target = self
            confirmBtn.action = #selector(handleConfirm)
            root.addSubview(confirmBtn)
            rightX -= 142
        }

        let closeBtn = makePlainButton("✕", color: NSColor(rgbaHex: palette.fgSoft))
        closeBtn.frame = NSRect(x: rightX - 28, y: rect.minY + 6, width: 26, height: 26)
        closeBtn.setAccessibilityLabel("关闭选窗总览")
        closeBtn.target = self
        closeBtn.action = #selector(handleCloseButton)
        root.addSubview(closeBtn)
        rightX -= 34

        let gearBtn = makePlainButton("⚙", color: NSColor(rgbaHex: palette.fgSoft))
        gearBtn.frame = NSRect(x: rightX - 28, y: rect.minY + 6, width: 26, height: 26)
        gearBtn.setAccessibilityLabel("打开设置")
        gearBtn.target = self
        gearBtn.action = #selector(handleSettingsButton)
        root.addSubview(gearBtn)
    }

    private func makeLabel(_ text: String, size: CGFloat, weight: NSFont.Weight, color: NSColor) -> NSTextField {
        let label = NSTextField(labelWithString: text)
        label.font = NSFont.systemFont(ofSize: size, weight: weight)
        label.textColor = color
        return label
    }

    private func makePlainButton(_ title: String, color: NSColor) -> NSButton {
        let btn = NSButton(title: title, target: nil, action: nil)
        btn.isBordered = false
        btn.font = NSFont.systemFont(ofSize: 12, weight: .medium)
        btn.contentTintColor = color
        return btn
    }

    private func makeChipButton(_ title: String, selected: Bool, palette: ThemePalette) -> NSButton {
        let btn = NSButton(title: title, target: nil, action: nil)
        btn.isBordered = false
        btn.wantsLayer = true
        btn.layer?.cornerRadius = CGFloat(PaneSetTokens.Radius.radiusControl)
        btn.layer?.backgroundColor = NSColor(rgbaHex: selected ? palette.selected : palette.surfaceSubtle).cgColor
        btn.contentTintColor = NSColor(rgbaHex: selected ? palette.selectedFg : palette.fg)
        btn.font = NSFont.systemFont(ofSize: 12, weight: selected ? .semibold : .regular)
        return btn
    }

    private func makePrimaryButton(_ title: String, enabled: Bool, palette: ThemePalette) -> NSButton {
        let btn = NSButton(title: title, target: nil, action: nil)
        btn.isBordered = false
        btn.isEnabled = enabled
        btn.wantsLayer = true
        btn.layer?.cornerRadius = CGFloat(PaneSetTokens.Radius.radiusTile)
        let bgHex = enabled ? palette.action : palette.surfaceSubtle
        let fgHex = enabled ? palette.onAction : palette.fgInactive
        btn.layer?.backgroundColor = NSColor(rgbaHex: bgHex).cgColor
        btn.contentTintColor = NSColor(rgbaHex: fgHex)
        btn.font = NSFont.systemFont(ofSize: 13, weight: .semibold)
        return btn
    }

    @objc private func handleScopeAll() { viewModel.setScope(.all); render() }
    @objc private func handleScopeCurrent() { viewModel.setScope(.currentDisplay); render() }
    @objc private func handleSelectDisplay(_ sender: NSButton) {
        guard sender.tag >= 0, sender.tag < viewModel.displays.count else { return }
        viewModel.setTargetDisplay(viewModel.displays[sender.tag].id)
        render()
    }
    @objc private func handleRecentTwo() { viewModel.selectRecent(count: 2); render() }
    @objc private func handleRecentThree() { viewModel.selectRecent(count: 3); render() }
    @objc private func handleToggleMinimized() { viewModel.toggleMinimizedDisclosure(); render() }
    @objc private func handleCardClick(_ sender: NSButton) {
        let windows = viewModel.filteredWindows
        guard sender.tag >= 0, sender.tag < windows.count else { return }
        viewModel.toggleWindowSelection(windows[sender.tag].id)
        render()
    }
    @objc private func handleToggleSortSidebar() { viewModel.toggleSortSidebar(); render() }
    @objc private func handleRotateOrder() { viewModel.rotateSelectionOrder(); render() }
    @objc private func handleSelectLayout(_ sender: NSButton) {
        let all = ArrangementKind.allCases
        guard sender.tag >= 0, sender.tag < all.count else { return }
        viewModel.setLayout(all[sender.tag])
        render()
    }
    @objc private func handleToggleLiveGroup(_ sender: NSSwitch) {
        viewModel.setLiveGroup(sender.state == .on)
        render()
    }
    @objc private func handleMoveUp(_ sender: NSButton) { viewModel.moveSelected(at: sender.tag, delta: -1); render() }
    @objc private func handleMoveDown(_ sender: NSButton) { viewModel.moveSelected(at: sender.tag, delta: 1); render() }
    @objc private func handleRemoveSelected(_ sender: NSButton) { viewModel.removeSelected(at: sender.tag); render() }
    @objc private func handleConfirm() {
        let outcome = viewModel.submit(using: rpcClient)
        if case let .submitted(report) = outcome {
            let display = viewModel.targetDisplay
            dismiss(restorePreviousFocus: false)
            onArrangementCommitted?(report, display)
        } else {
            render()
        }
    }
    @objc private func handleStartReplace() {
        _ = viewModel.beginOrCycleLiveGroupReplacement()
        render()
    }
    @objc private func handleReplaceSlotClick(_ sender: NSButton) {
        viewModel.selectReplacementSlot(sender.tag)
        handleConfirmReplace()
    }
    @objc private func handleConfirmReplace() {
        let outcome = viewModel.submitLiveGroupReplace(
            slotIndex: viewModel.selectedReplacementSlotIndex,
            using: rpcClient
        )
        if case let .replacedLiveGroup(updated) = outcome {
            let display = viewModel.targetDisplay
            dismiss(restorePreviousFocus: false)
            onLiveGroupReplaced?(updated, display)
        } else {
            render()
        }
    }
    @objc private func handleCancelReplace() {
        viewModel.cancelLiveGroupReplacement()
        render()
    }
    @objc private func handleStartStage() {
        let ids = viewModel.selectedIds
        guard !ids.isEmpty else { return }
        dismiss(restorePreviousFocus: false)
        onStageStartRequested?(ids)
    }
    @objc private func handleCloseButton() { dismiss(restorePreviousFocus: true) }
    @objc private func handleSettingsButton() { onOpenSettings?() }
}
