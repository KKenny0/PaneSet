import CoreGraphics
import Foundation

extension PaneSetJoint.Axis: @unchecked Sendable {}
extension PaneSetJoint.Relation: @unchecked Sendable {}

public extension PaneSetJoint {
    func toCGPath(origin: CGPoint = .zero) -> CGPath {
        let mutable = CGMutablePath()
        for cmd in path {
            switch cmd {
            case let .move(p):
                mutable.move(to: CGPoint(x: origin.x + p.x, y: origin.y + p.y))
            case let .line(p):
                mutable.addLine(to: CGPoint(x: origin.x + p.x, y: origin.y + p.y))
            case let .cubic(c1, c2, end):
                mutable.addCurve(
                    to: CGPoint(x: origin.x + end.x, y: origin.y + end.y),
                    control1: CGPoint(x: origin.x + c1.x, y: origin.y + c1.y),
                    control2: CGPoint(x: origin.x + c2.x, y: origin.y + c2.y)
                )
            case .close:
                mutable.closeSubpath()
            }
        }
        return mutable
    }
}

public struct PreviewJointSegment: Equatable, Sendable {
    public let axis: PaneSetJoint.Axis
    public let origin: CGPoint
    public let span: Double
    public let corner: Double

    public init(axis: PaneSetJoint.Axis, origin: CGPoint, span: Double, corner: Double) {
        self.axis = axis
        self.origin = origin
        self.span = span
        self.corner = corner
    }

    public func makeCGPath(progress: Double = 0) -> CGPath? {
        guard let joint = PaneSetJoint(
            axis: axis,
            relation: .tight,
            span: span,
            corner: corner,
            progress: progress
        ), !joint.path.isEmpty else {
            return nil
        }
        return joint.toCGPath(origin: origin)
    }
}

/// Computes `PaneSetJoint` neck segments between adjacent preview tiles when Live Group is enabled.
public enum PreviewJointLayout {
    public static func adjacentJoints(
        for rects: [CGRect],
        corner: Double,
        tolerance: CGFloat = 14.0
    ) -> [PreviewJointSegment] {
        var segments: [PreviewJointSegment] = []
        guard rects.count >= 2 else { return segments }

        for i in 0..<rects.count {
            for j in (i + 1)..<rects.count {
                let a = rects[i]
                let b = rects[j]

                let horizGapAB = b.minX - a.maxX
                let horizGapBA = a.minX - b.maxX
                let yOverlapMin = max(a.minY, b.minY)
                let yOverlapMax = min(a.maxY, b.maxY)
                let yOverlap = yOverlapMax - yOverlapMin
                if yOverlap >= 16 {
                    if horizGapAB > 0 && horizGapAB <= tolerance {
                        segments.append(PreviewJointSegment(
                            axis: .horizontal,
                            origin: CGPoint(x: a.maxX, y: yOverlapMin),
                            span: Double(yOverlap),
                            corner: corner
                        ))
                    } else if horizGapBA > 0 && horizGapBA <= tolerance {
                        segments.append(PreviewJointSegment(
                            axis: .horizontal,
                            origin: CGPoint(x: b.maxX, y: yOverlapMin),
                            span: Double(yOverlap),
                            corner: corner
                        ))
                    }
                }

                let vertGapAB = b.minY - a.maxY
                let vertGapBA = a.minY - b.maxY
                let xOverlapMin = max(a.minX, b.minX)
                let xOverlapMax = min(a.maxX, b.maxX)
                let xOverlap = xOverlapMax - xOverlapMin
                if xOverlap >= 16 {
                    if vertGapAB > 0 && vertGapAB <= tolerance {
                        segments.append(PreviewJointSegment(
                            axis: .vertical,
                            origin: CGPoint(x: xOverlapMin, y: a.maxY),
                            span: Double(xOverlap),
                            corner: corner
                        ))
                    } else if vertGapBA > 0 && vertGapBA <= tolerance {
                        segments.append(PreviewJointSegment(
                            axis: .vertical,
                            origin: CGPoint(x: xOverlapMin, y: b.maxY),
                            span: Double(xOverlap),
                            corner: corner
                        ))
                    }
                }
            }
        }
        return segments
    }
}
