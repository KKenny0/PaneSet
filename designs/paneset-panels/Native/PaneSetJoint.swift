import Foundation

public struct PaneSetJoint {
    public enum Axis { case horizontal, vertical }
    public enum Relation { case pair, child, tight }

    public struct Point {
        public let x: Double
        public let y: Double
    }

    public enum Command {
        case move(Point)
        case line(Point)
        case cubic(Point, Point, Point)
        case close
    }

    public let gap: Double
    public let restOffset: Double
    public let path: [Command]

    public init?(axis: Axis, relation: Relation, span: Double, corner: Double, progress: Double) {
        guard span.isFinite, span >= 2, corner.isFinite, corner >= 0, progress.isFinite else { return nil }
        typealias Shape = PaneSetTokens.Shape
        let p = max(0, min(1, progress))
        let base: Double
        switch relation {
        case .child: base = Shape.jointChild
        case .tight: base = Shape.jointTight
        case .pair where span < 65: base = Shape.jointTight
        case .pair where span < 240: base = Shape.jointNarrow
        case .pair: base = axis == .horizontal ? Shape.jointRow : Shape.jointPair
        }
        let travel = relation == .pair ? Shape.jointTravel : Shape.jointChild
        let height = base + (Shape.jointDetached - base) * p + sin(Double.pi * p) * travel * 0.48
        gap = height
        restOffset = base - height
        guard p < Shape.jointBreak, height >= 1 else { path = []; return }
        let edge = max(Shape.jointMin, min(span * Shape.jointRoot, Shape.jointMax))
        let left = max(1, min(max(edge, min(span * 0.25, corner)), span * 0.225))
        let right = span - left
        let half = height * 0.5
        let limit = span * 0.5 - left
        let depth = min(limit, half + max(0, limit - half) * pow(p / Shape.jointBreak, Shape.jointPower))
        let dx = depth * Shape.jointArc
        let dy = half * Shape.jointArc
        let overlap = Shape.jointOverlap
        func point(_ x: Double, _ y: Double) -> Point {
            axis == .horizontal ? Point(x: y, y: x) : Point(x: x, y: y)
        }
        path = [
            .move(point(left, -overlap)), .line(point(right, -overlap)), .line(point(right, 0)),
            .cubic(point(right - dx, 0), point(right - depth, half - dy), point(right - depth, half)),
            .cubic(point(right - depth, half + dy), point(right - dx, height), point(right, height)),
            .line(point(right, height + overlap)), .line(point(left, height + overlap)), .line(point(left, height)),
            .cubic(point(left + dx, height), point(left + depth, half + dy), point(left + depth, half)),
            .cubic(point(left + depth, half - dy), point(left + dx, 0), point(left, 0)), .close,
        ]
    }
}
