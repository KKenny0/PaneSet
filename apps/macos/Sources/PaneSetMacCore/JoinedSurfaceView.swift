import AppKit
import CoreGraphics
import Foundation

public final class FlippedView: NSView {
    public override var isFlipped: Bool { true }
}

public final class PaneSetMarkView: NSView {
    public var tintColor: NSColor = NSColor(rgbaHex: PaneSetTokens.Light.brand) {
        didSet { needsDisplay = true }
    }

    public override var isFlipped: Bool { true }

    public override func draw(_ dirtyRect: NSRect) {
        guard let ctx = NSGraphicsContext.current?.cgContext else { return }
        let side = min(bounds.width, bounds.height)
        let rect = CGRect(
            x: (bounds.width - side) * 0.5,
            y: (bounds.height - side) * 0.5,
            width: side,
            height: side
        )
        ctx.addPath(PaneSetMarkGeometry.makeCGPath(in: rect, flipped: true))
        ctx.setFillColor(tintColor.cgColor)
        ctx.fillPath(using: .evenOdd)
    }
}

public struct JoinedPanelSpec: Equatable, Sendable {
    public let rect: CGRect
    public let cornerRadius: CGFloat

    public init(rect: CGRect, cornerRadius: CGFloat) {
        self.rect = rect
        self.cornerRadius = cornerRadius
    }
}

public struct JointConnectionSpec: Sendable {
    public let axis: PaneSetJoint.Axis
    public let relation: PaneSetJoint.Relation
    public let origin: CGPoint
    public let span: Double
    public let corner: Double
    public let progress: Double

    public init(
        axis: PaneSetJoint.Axis,
        relation: PaneSetJoint.Relation,
        origin: CGPoint,
        span: Double,
        corner: Double,
        progress: Double
    ) {
        self.axis = axis
        self.relation = relation
        self.origin = origin
        self.span = span
        self.corner = corner
        self.progress = progress
    }
}

public final class JoinedPanelsCanvasView: NSView {
    public var panels: [JoinedPanelSpec] = [] {
        didSet { needsDisplay = true }
    }
    public var joints: [JointConnectionSpec] = [] {
        didSet { needsDisplay = true }
    }
    public var panelFillColor: NSColor = NSColor(rgbaHex: PaneSetTokens.Light.panelFill) {
        didSet { needsDisplay = true }
    }
    public var borderColor: NSColor = NSColor(rgbaHex: PaneSetTokens.Light.rule) {
        didSet { needsDisplay = true }
    }
    public var strokeWidth: CGFloat = 1.0 {
        didSet { needsDisplay = true }
    }

    public override var isFlipped: Bool { true }

    public override func draw(_ dirtyRect: NSRect) {
        guard let ctx = NSGraphicsContext.current?.cgContext else { return }
        ctx.saveGState()

        let srgb = panelFillColor.usingColorSpace(.sRGB) ?? panelFillColor
        let layerAlpha = srgb.alphaComponent
        let solidFill = srgb.withAlphaComponent(1.0).cgColor

        // Why: composite panels and overlapping joints in a single transparency layer
        // so semi-transparent glass never double-blends across the 1.5pt overlap band.
        ctx.setAlpha(layerAlpha)
        ctx.beginTransparencyLayer(auxiliaryInfo: nil)

        let shapePath = CGMutablePath()
        for panel in panels {
            let r = min(panel.cornerRadius, min(panel.rect.width, panel.rect.height) * 0.5)
            shapePath.addRoundedRect(in: panel.rect, cornerWidth: r, cornerHeight: r)
        }
        ctx.addPath(shapePath)
        ctx.setFillColor(solidFill)
        ctx.fillPath()

        ctx.addPath(shapePath)
        ctx.setStrokeColor(borderColor.cgColor)
        ctx.setLineWidth(strokeWidth)
        ctx.strokePath()

        for spec in joints {
            guard let joint = PaneSetJoint(
                axis: spec.axis,
                relation: spec.relation,
                span: spec.span,
                corner: spec.corner,
                progress: spec.progress
            ), !joint.path.isEmpty else {
                continue
            }
            let cgPath = joint.toCGPath(origin: spec.origin)
            ctx.addPath(cgPath)
            ctx.setFillColor(solidFill)
            ctx.fillPath()

            let concaveSides = Self.concaveEdgePath(from: joint.path, origin: spec.origin)
            ctx.addPath(concaveSides)
            ctx.setStrokeColor(borderColor.cgColor)
            ctx.setLineWidth(strokeWidth)
            ctx.strokePath()
        }

        ctx.endTransparencyLayer()
        ctx.restoreGState()
    }

    private static func concaveEdgePath(from commands: [PaneSetJoint.Command], origin: CGPoint) -> CGPath {
        let edge = CGMutablePath()
        guard commands.count == 11 else { return edge }
        func pt(_ p: PaneSetJoint.Point) -> CGPoint {
            CGPoint(x: origin.x + p.x, y: origin.y + p.y)
        }
        if case let .line(startA) = commands[2],
           case let .cubic(c1, c2, midA) = commands[3],
           case let .cubic(c3, c4, endA) = commands[4]
        {
            edge.move(to: pt(startA))
            edge.addCurve(to: pt(midA), control1: pt(c1), control2: pt(c2))
            edge.addCurve(to: pt(endA), control1: pt(c3), control2: pt(c4))
        }
        if case let .line(startB) = commands[7],
           case let .cubic(c1, c2, midB) = commands[8],
           case let .cubic(c3, c4, endB) = commands[9]
        {
            edge.move(to: pt(startB))
            edge.addCurve(to: pt(midB), control1: pt(c1), control2: pt(c2))
            edge.addCurve(to: pt(endB), control1: pt(c3), control2: pt(c4))
        }
        return edge
    }
}

public final class LayoutPreviewCanvasView: NSView {
    public var workArea: Rect = Rect(x: 0, y: 0, width: 2560, height: 1440) {
        didSet { needsDisplay = true }
    }
    public var slotRects: [Rect] = [] {
        didSet { needsDisplay = true }
    }
    public var liveGroupEnabled: Bool = false {
        didSet { needsDisplay = true }
    }
    public var palette: ThemePalette = .palette(for: .light) {
        didSet { needsDisplay = true }
    }

    public override var isFlipped: Bool { true }

    public override func draw(_ dirtyRect: NSRect) {
        guard let ctx = NSGraphicsContext.current?.cgContext else { return }
        ctx.saveGState()

        let bgRect = bounds.insetBy(dx: 0.5, dy: 0.5)
        let bgPath = CGPath(roundedRect: bgRect, cornerWidth: 10, cornerHeight: 10, transform: nil)
        ctx.addPath(bgPath)
        ctx.setFillColor(NSColor(rgbaHex: palette.previewBlue).withAlphaComponent(0.85).cgColor)
        ctx.fillPath()

        guard !slotRects.isEmpty, workArea.width > 0, workArea.height > 0 else {
            let text = "选择至少 2 扇窗口" as NSString
            let attrs: [NSAttributedString.Key: Any] = [
                .font: NSFont.systemFont(ofSize: 12, weight: .medium),
                .foregroundColor: NSColor.white.withAlphaComponent(0.9),
            ]
            let size = text.size(withAttributes: attrs)
            text.draw(
                at: CGPoint(x: (bounds.width - size.width) * 0.5, y: (bounds.height - size.height) * 0.5),
                withAttributes: attrs
            )
            ctx.restoreGState()
            return
        }

        let inset: CGFloat = 10
        let drawArea = bounds.insetBy(dx: inset, dy: inset)
        let scaleX = drawArea.width / CGFloat(workArea.width)
        let scaleY = drawArea.height / CGFloat(workArea.height)
        let scale = min(scaleX, scaleY)
        let contentW = CGFloat(workArea.width) * scale
        let contentH = CGFloat(workArea.height) * scale
        let offsetX = drawArea.minX + (drawArea.width - contentW) * 0.5
        let offsetY = drawArea.minY + (drawArea.height - contentH) * 0.5

        let tileCorner: CGFloat = 7
        var scaledRects: [CGRect] = []
        let shrink: CGFloat = liveGroupEnabled ? 2.5 : 3.5

        for rect in slotRects {
            let rx = offsetX + CGFloat(rect.x - workArea.x) * scale
            let ry = offsetY + CGFloat(rect.y - workArea.y) * scale
            let rw = CGFloat(rect.width) * scale
            let rh = CGFloat(rect.height) * scale
            let tile = CGRect(x: rx, y: ry, width: rw, height: rh).insetBy(dx: shrink, dy: shrink)
            scaledRects.append(tile)
        }

        let tileFill = NSColor(rgbaHex: palette.surfaceRaised).cgColor
        for tile in scaledRects {
            let r = min(tileCorner, min(tile.width, tile.height) * 0.4)
            let tilePath = CGPath(roundedRect: tile, cornerWidth: r, cornerHeight: r, transform: nil)
            ctx.addPath(tilePath)
            ctx.setFillColor(tileFill)
            ctx.fillPath()
        }

        if liveGroupEnabled {
            let segments = PreviewJointLayout.adjacentJoints(
                for: scaledRects,
                corner: Double(tileCorner),
                tolerance: 14.0
            )
            for seg in segments {
                if let jointPath = seg.makeCGPath(progress: 0) {
                    ctx.addPath(jointPath)
                    ctx.setFillColor(tileFill)
                    ctx.fillPath()
                }
            }
        }

        for (index, tile) in scaledRects.enumerated() {
            let label = "\(index + 1)" as NSString
            let attrs: [NSAttributedString.Key: Any] = [
                .font: NSFont.systemFont(ofSize: 12, weight: .semibold),
                .foregroundColor: NSColor(rgbaHex: palette.fg),
            ]
            let size = label.size(withAttributes: attrs)
            label.draw(
                at: CGPoint(x: tile.midX - size.width * 0.5, y: tile.midY - size.height * 0.5),
                withAttributes: attrs
            )
        }

        ctx.restoreGState()
    }
}
