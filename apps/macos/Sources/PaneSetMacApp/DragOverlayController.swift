import AppKit
import CoreGraphics
import Foundation
import PaneSetMacCore

@MainActor
final class DragOverlayController {
    private let preferences: PreferencesStore
    private let panel: NSPanel
    private let contentView = DragOverlayCanvasView()

    init(preferences: PreferencesStore) {
        self.preferences = preferences
        self.panel = NSPanel(
            contentRect: NSRect(x: 0, y: 0, width: 1280, height: 800),
            styleMask: [.borderless, .nonactivatingPanel],
            backing: .buffered,
            defer: false
        )
        panel.isFloatingPanel = true
        panel.level = .statusBar
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .ignoresCycle]
        panel.backgroundColor = .clear
        panel.isOpaque = false
        panel.hasShadow = false
        panel.ignoresMouseEvents = true
        panel.contentView = contentView
    }

    var isVisible: Bool {
        panel.isVisible
    }

    func update(
        view: DragZoneView,
        display: DisplayArea,
        hitZoneIndex: Int?,
        replacementSlots: [DragReplacementSlot],
        hitReplacementSlotIndex: Int?,
        modifierLabel: String
    ) {
        let primaryHeight = NSScreen.screens.first?.frame.height ?? CGFloat(display.bounds.height)
        let appKitOriginY = primaryHeight - CGFloat(display.bounds.bottom)
        let screenFrame = NSRect(
            x: CGFloat(display.bounds.x),
            y: appKitOriginY,
            width: CGFloat(display.bounds.width),
            height: CGFloat(display.bounds.height)
        )
        if panel.frame != screenFrame {
            panel.setFrame(screenFrame, display: false)
        }

        contentView.frame = NSRect(origin: .zero, size: screenFrame.size)
        contentView.configure(
            zoneView: view,
            displayOrigin: Point(x: display.bounds.x, y: display.bounds.y),
            hitZoneIndex: hitZoneIndex,
            replacementSlots: replacementSlots.filter {
                $0.displayId == display.id && $0.workArea == display.workArea
            },
            hitReplacementSlotIndex: hitReplacementSlotIndex,
            modifierLabel: modifierLabel,
            palette: preferences.currentPalette,
            panelFillColor: preferences.effectivePanelFillColor(),
            accessibility: preferences.accessibility
        )
        if !panel.isVisible {
            panel.orderFrontRegardless()
        }
    }

    func hide() {
        if panel.isVisible {
            panel.orderOut(nil)
        }
    }
}

@MainActor
private final class DragOverlayCanvasView: NSView {
    private var zoneView: DragZoneView?
    private var displayOrigin: Point = Point(x: 0, y: 0)
    private var hitZoneIndex: Int?
    private var replacementSlots: [DragReplacementSlot] = []
    private var hitReplacementSlotIndex: Int?
    private var modifierLabel: String = "⌥ Option"
    private var palette: ThemePalette = .palette(for: .light)
    private var panelFillColor: NSColor = NSColor(rgbaHex: PaneSetTokens.Light.glass)
    private var accessibility: AccessibilityDisplaySettings = AccessibilityDisplaySettings()
    private let toolbarCanvas = JoinedPanelsCanvasView()

    override var isFlipped: Bool { true }

    override init(frame frameRect: NSRect) {
        super.init(frame: frameRect)
        wantsLayer = true
        addSubview(toolbarCanvas)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("init(coder:) has not been implemented")
    }

    func configure(
        zoneView: DragZoneView,
        displayOrigin: Point,
        hitZoneIndex: Int?,
        replacementSlots: [DragReplacementSlot],
        hitReplacementSlotIndex: Int?,
        modifierLabel: String,
        palette: ThemePalette,
        panelFillColor: NSColor,
        accessibility: AccessibilityDisplaySettings
    ) {
        self.zoneView = zoneView
        self.displayOrigin = displayOrigin
        self.hitZoneIndex = hitZoneIndex
        self.replacementSlots = replacementSlots
        self.hitReplacementSlotIndex = hitReplacementSlotIndex
        self.modifierLabel = modifierLabel
        self.palette = palette
        self.panelFillColor = panelFillColor
        self.accessibility = accessibility
        rebuildToolbar()
        needsDisplay = true
    }

    private func localRect(from cgRect: Rect) -> CGRect {
        CGRect(
            x: CGFloat(cgRect.x - displayOrigin.x),
            y: CGFloat(cgRect.y - displayOrigin.y),
            width: CGFloat(cgRect.width),
            height: CGFloat(cgRect.height)
        )
    }

    private func rebuildToolbar() {
        subviews.forEach { if $0 !== toolbarCanvas { $0.removeFromSuperview() } }
        guard let zoneView else { return }

        let upper = localRect(from: zoneView.toolbar.upperBarRect)
        let hint = localRect(from: zoneView.toolbar.hintBarRect)

        toolbarCanvas.frame = bounds
        toolbarCanvas.panelFillColor = panelFillColor
        toolbarCanvas.borderColor = NSColor(rgbaHex: palette.effectiveBorderColor(accessibility: accessibility))
        let panelRadius = CGFloat(PaneSetTokens.Radius.radiusPanel)
        let hintRadius = CGFloat(PaneSetTokens.Radius.radiusTray)
        toolbarCanvas.panels = [
            JoinedPanelSpec(rect: upper, cornerRadius: panelRadius),
            JoinedPanelSpec(rect: hint, cornerRadius: hintRadius),
        ]
        toolbarCanvas.joints = [
            JointConnectionSpec(
                axis: .vertical,
                relation: .tight,
                origin: CGPoint(x: hint.minX, y: upper.maxY),
                span: Double(hint.width),
                corner: Double(hintRadius),
                progress: 0
            ),
        ]

        for slot in zoneView.toolbar.slots {
            let slotFrame = localRect(from: slot.rect)
            let isSelected = slot.template == zoneView.template
            let thumb = TemplateThumbView(
                frame: slotFrame,
                template: slot.template,
                selected: isSelected,
                palette: palette
            )
            addSubview(thumb)
        }

        let actionWord = replacementSlots.isEmpty ? "松开鼠标排布" : "松开替换活组槽位"
        let hintText = "\(actionWord)  |  划过模板切换  |  先松 \(modifierLabel) 继续移动  |  Esc 取消"
        let hintLabel = NSTextField(labelWithString: hintText)
        hintLabel.alignment = .center
        hintLabel.font = NSFont.systemFont(ofSize: 12, weight: .medium)
        hintLabel.textColor = NSColor(rgbaHex: palette.fgSoft)
        hintLabel.frame = NSRect(x: hint.minX + 10, y: hint.minY + 8, width: hint.width - 20, height: 18)
        addSubview(hintLabel)
    }

    override func draw(_ dirtyRect: NSRect) {
        guard let ctx = NSGraphicsContext.current?.cgContext, let zoneView else { return }
        ctx.saveGState()

        let baseFill = NSColor(rgbaHex: palette.backdrop).withAlphaComponent(accessibility.reduceTransparency ? 0.38 : 0.24).cgColor
        let activeFill = NSColor(rgbaHex: palette.zoneWash).cgColor
        let activeBorder = NSColor(rgbaHex: palette.accent).cgColor
        let idleBorder = NSColor(rgbaHex: palette.rule).withAlphaComponent(0.9).cgColor

        if !replacementSlots.isEmpty {
            for slot in replacementSlots {
                let targetBounds = slot.guardValue.targetBounds
                let rect = localRect(from: targetBounds).insetBy(dx: 1, dy: 1)
                let isActive = hitReplacementSlotIndex == slot.slotIndex
                let radius = CGFloat(PaneSetTokens.Radius.radiusTile)
                let path = CGPath(roundedRect: rect, cornerWidth: radius, cornerHeight: radius, transform: nil)

                ctx.addPath(path)
                ctx.setFillColor(isActive ? activeFill : baseFill)
                ctx.fillPath()

                ctx.addPath(path)
                ctx.setStrokeColor(isActive ? activeBorder : idleBorder)
                ctx.setLineWidth(isActive ? 2.5 : 1.0)
                ctx.strokePath()

                drawZonePill(
                    in: ctx,
                    zoneRect: rect,
                    caption: "替换槽位 \(slot.slotIndex + 1) · \(slot.targetTitle)",
                    dimensions: isActive ? "\(targetBounds.width) × \(targetBounds.height) px" : nil,
                    isActive: isActive
                )
            }
            ctx.restoreGState()
            return
        }

        for (idx, zone) in zoneView.zones.enumerated() {
            let rect = localRect(from: zone).insetBy(dx: 1, dy: 1)
            let isActive = hitZoneIndex == idx
            let radius = CGFloat(PaneSetTokens.Radius.radiusTile)
            let path = CGPath(roundedRect: rect, cornerWidth: radius, cornerHeight: radius, transform: nil)

            ctx.addPath(path)
            ctx.setFillColor(isActive ? activeFill : baseFill)
            ctx.fillPath()

            ctx.addPath(path)
            ctx.setStrokeColor(isActive ? activeBorder : idleBorder)
            ctx.setLineWidth(isActive ? 2.5 : 1.0)
            ctx.strokePath()

            let caption = idx < zoneView.captions.count ? zoneView.captions[idx] : "分区 \(idx + 1)"
            drawZonePill(
                in: ctx,
                zoneRect: rect,
                caption: caption,
                dimensions: isActive ? "\(zone.width) × \(zone.height) px" : nil,
                isActive: isActive
            )
        }

        ctx.restoreGState()
    }

    private func drawZonePill(
        in ctx: CGContext,
        zoneRect: CGRect,
        caption: String,
        dimensions: String?,
        isActive: Bool
    ) {
        let titleAttrs: [NSAttributedString.Key: Any] = [
            .font: NSFont.systemFont(ofSize: 13, weight: .semibold),
            .foregroundColor: NSColor(rgbaHex: palette.fg),
        ]
        let dimAttrs: [NSAttributedString.Key: Any] = [
            .font: NSFont.monospacedDigitSystemFont(ofSize: 12, weight: .medium),
            .foregroundColor: NSColor(rgbaHex: palette.accent),
        ]

        let titleSize = (caption as NSString).size(withAttributes: titleAttrs)
        let dimSize = dimensions.map { ($0 as NSString).size(withAttributes: dimAttrs) } ?? .zero

        let pillW = max(titleSize.width, dimSize.width) + 28
        let pillH: CGFloat = dimensions != nil ? 48 : 30
        let pillRect = CGRect(
            x: zoneRect.midX - pillW * 0.5,
            y: zoneRect.midY - pillH * 0.5,
            width: pillW,
            height: pillH
        )
        let pillRadius: CGFloat = dimensions != nil ? 12 : 10
        let pillPath = CGPath(roundedRect: pillRect, cornerWidth: pillRadius, cornerHeight: pillRadius, transform: nil)
        ctx.addPath(pillPath)
        ctx.setFillColor(NSColor(rgbaHex: palette.surfaceRaised).cgColor)
        ctx.fillPath()
        ctx.addPath(pillPath)
        ctx.setStrokeColor(NSColor(rgbaHex: isActive ? palette.accent : palette.rule).cgColor)
        ctx.setLineWidth(isActive ? 1.5 : 1.0)
        ctx.strokePath()

        let titleY = dimensions != nil ? (pillRect.minY + 7) : (pillRect.midY - titleSize.height * 0.5)
        (caption as NSString).draw(
            at: CGPoint(x: pillRect.midX - titleSize.width * 0.5, y: titleY),
            withAttributes: titleAttrs
        )
        if let dimensions {
            (dimensions as NSString).draw(
                at: CGPoint(x: pillRect.midX - dimSize.width * 0.5, y: pillRect.minY + 26),
                withAttributes: dimAttrs
            )
        }
    }
}

private final class TemplateThumbView: NSView {
    private let template: ZoneTemplate
    private let selected: Bool
    private let palette: ThemePalette

    override var isFlipped: Bool { true }

    init(frame: NSRect, template: ZoneTemplate, selected: Bool, palette: ThemePalette) {
        self.template = template
        self.selected = selected
        self.palette = palette
        super.init(frame: frame)
        wantsLayer = true
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("init(coder:) has not been implemented")
    }

    override func draw(_ dirtyRect: NSRect) {
        guard let ctx = NSGraphicsContext.current?.cgContext else { return }
        ctx.saveGState()

        let bgPath = CGPath(roundedRect: bounds, cornerWidth: 10, cornerHeight: 10, transform: nil)
        if selected {
            ctx.addPath(bgPath)
            ctx.setFillColor(NSColor(rgbaHex: palette.action).cgColor)
            ctx.fillPath()
        }

        let iconRect = CGRect(x: (bounds.width - 34) * 0.5, y: 7, width: 34, height: 22)
        let dummyArea = Rect(x: 0, y: 0, width: 340, height: 220)
        let subZones = (try? LayoutCalculator.zones(area: dummyArea, template: template, gap: 24)) ?? []
        let cellFill = selected
            ? NSColor(rgbaHex: palette.onAction).withAlphaComponent(0.22).cgColor
            : NSColor(rgbaHex: palette.surfaceHover).cgColor
        let cellStroke = selected
            ? NSColor(rgbaHex: palette.onAction).cgColor
            : NSColor(rgbaHex: palette.edge).cgColor

        for z in subZones {
            let rx = iconRect.minX + CGFloat(z.x) / 340.0 * iconRect.width
            let ry = iconRect.minY + CGFloat(z.y) / 220.0 * iconRect.height
            let rw = CGFloat(z.width) / 340.0 * iconRect.width
            let rh = CGFloat(z.height) / 220.0 * iconRect.height
            let cellPath = CGPath(roundedRect: CGRect(x: rx, y: ry, width: rw, height: rh), cornerWidth: 2, cornerHeight: 2, transform: nil)
            ctx.addPath(cellPath)
            ctx.setFillColor(cellFill)
            ctx.fillPath()
            ctx.addPath(cellPath)
            ctx.setStrokeColor(cellStroke)
            ctx.setLineWidth(1.0)
            ctx.strokePath()
        }

        let labelAttrs: [NSAttributedString.Key: Any] = [
            .font: NSFont.systemFont(ofSize: 11, weight: selected ? .semibold : .medium),
            .foregroundColor: NSColor(rgbaHex: selected ? palette.onAction : palette.fgSoft),
        ]
        let text = template.label as NSString
        let size = text.size(withAttributes: labelAttrs)
        text.draw(
            at: CGPoint(x: (bounds.width - size.width) * 0.5, y: bounds.height - 18),
            withAttributes: labelAttrs
        )
        ctx.restoreGState()
    }
}
