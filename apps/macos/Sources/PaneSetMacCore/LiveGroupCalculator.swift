import CoreGraphics
import Foundation

public struct LiveGroupSeamPreview: Equatable, Sendable {
    public let seamIndex: Int
    public let ratioBps: UInt16
    public let seamX: Int32
    public let leftWidth: Int32
    public let rightWidth: Int32
    public let detentLabel: String?
    public let readoutText: String
    public let compactRatioText: String

    public init(
        seamIndex: Int,
        ratioBps: UInt16,
        seamX: Int32,
        leftWidth: Int32,
        rightWidth: Int32,
        detentLabel: String?,
        readoutText: String,
        compactRatioText: String
    ) {
        self.seamIndex = seamIndex
        self.ratioBps = ratioBps
        self.seamX = seamX
        self.leftWidth = leftWidth
        self.rightWidth = rightWidth
        self.detentLabel = detentLabel
        self.readoutText = readoutText
        self.compactRatioText = compactRatioText
    }
}

public enum LiveGroupCalculator {
    public static let bpsScale: UInt32 = 10_000
    public static let detent50Bps: UInt16 = 5000
    public static let detent33Bps: UInt16 = 3333
    public static let detent67Bps: UInt16 = 6667
    public static let detent50ToleranceBps: UInt16 = 180
    public static let detentThirdToleranceBps: UInt16 = 160
    public static let minPaneWidth: Int32 = 240

    public static func minBps(forAvailableWidth availableWidth: Int32) -> UInt16 {
        guard availableWidth > 0 else { return detent50Bps }
        let numerator = UInt64(minPaneWidth) * UInt64(bpsScale)
        let denom = UInt64(availableWidth)
        let raw = (numerator + denom - 1) / denom
        return UInt16(min(4999, max(1, raw)))
    }

    public static func applyMagneticDetent(
        rawBps: UInt16,
        minBps: UInt16,
        maxBps: UInt16
    ) -> (UInt16, String?) {
        if minBps >= maxBps {
            return (minBps, nil)
        }
        let clamped = min(maxBps, max(minBps, rawBps))
        if detent50Bps >= minBps, detent50Bps <= maxBps,
           absDiff(clamped, detent50Bps) <= detent50ToleranceBps
        {
            return (detent50Bps, "50 : 50 居中")
        }
        if detent33Bps >= minBps, detent33Bps <= maxBps,
           absDiff(clamped, detent33Bps) <= detentThirdToleranceBps
        {
            return (detent33Bps, "1 : 2 辅主")
        }
        if detent67Bps >= minBps, detent67Bps <= maxBps,
           absDiff(clamped, detent67Bps) <= detentThirdToleranceBps
        {
            return (detent67Bps, "2 : 1 主辅")
        }
        return (clamped, nil)
    }

    public static func detentLabel(for bps: UInt16) -> String? {
        switch bps {
        case detent50Bps: return "50 : 50 居中"
        case detent33Bps: return "1 : 2 辅主"
        case detent67Bps: return "2 : 1 主辅"
        default: return nil
        }
    }

    public static func previewSeam(
        group: LiveGroupInfo,
        seamIndex: Int,
        pointerX: Int32
    ) -> LiveGroupSeamPreview? {
        guard seamIndex >= 0, seamIndex < group.seams.count else { return nil }
        let seamCount = group.seams.count
        let availWidth = group.workArea.width - group.gap * Int32(seamCount)
        guard availWidth >= minPaneWidth * Int32(seamCount + 1) else { return nil }

        let minColBps = minBps(forAvailableWidth: availWidth)
        let minBound: UInt16
        let maxBound: UInt16
        if seamCount == 1 {
            minBound = minColBps
            maxBound = UInt16(bpsScale) &- minColBps
        } else if seamIndex == 0 {
            let nextBps = group.seams[1].ratioBps
            minBound = minColBps
            maxBound = nextBps > minColBps ? nextBps - minColBps : minColBps
        } else {
            let prevBps = group.seams[seamIndex - 1].ratioBps
            minBound = min(UInt16(bpsScale), prevBps &+ minColBps)
            maxBound = UInt16(bpsScale) &- minColBps
        }

        let gapBefore = Int64(group.gap) * Int64(seamIndex) + Int64(group.gap) / 2
        let offsetPx = Int64(pointerX) - Int64(group.workArea.x) - gapBefore
        let rawRatio64 = (offsetPx * Int64(bpsScale) + Int64(availWidth) / 2) / Int64(availWidth)
        let clampedRaw = UInt16(min(Int64(bpsScale), max(0, rawRatio64)))

        let (snapped, detent) = applyMagneticDetent(
            rawBps: clampedRaw,
            minBps: minBound,
            maxBps: maxBound
        )

        if seamCount == 1 {
            let leftW64 = (Int64(availWidth) * Int64(snapped) + Int64(bpsScale) / 2) / Int64(bpsScale)
            let leftW = Int32(min(Int64(availWidth - minPaneWidth), max(Int64(minPaneWidth), leftW64)))
            let rightW = availWidth - leftW
            let seamX = group.workArea.x + leftW + group.gap / 2
            return LiveGroupSeamPreview(
                seamIndex: seamIndex,
                ratioBps: snapped,
                seamX: seamX,
                leftWidth: leftW,
                rightWidth: rightW,
                detentLabel: detent,
                readoutText: formatRatioReadout(ratioBps: snapped, leftWidth: leftW, rightWidth: rightW),
                compactRatioText: formatCompactRatio(ratioBps: snapped)
            )
        } else {
            let r1 = seamIndex == 0 ? snapped : group.seams[0].ratioBps
            let r2 = seamIndex == 1 ? snapped : group.seams[1].ratioBps
            let w0Raw = (Int64(availWidth) * Int64(r1) + Int64(bpsScale) / 2) / Int64(bpsScale)
            let w0 = Int32(min(Int64(availWidth - minPaneWidth * 2), max(Int64(minPaneWidth), w0Raw)))
            let col2EndRaw = (Int64(availWidth) * Int64(r2) + Int64(bpsScale) / 2) / Int64(bpsScale)
            let col2End = Int32(min(Int64(availWidth - minPaneWidth), max(Int64(w0 + minPaneWidth), col2EndRaw)))
            let w1 = col2End - w0
            let w2 = availWidth - col2End

            let leftW = seamIndex == 0 ? w0 : w1
            let rightW = seamIndex == 0 ? w1 : w2
            let seamX = seamIndex == 0
                ? group.workArea.x + w0 + group.gap / 2
                : group.workArea.x + w0 + group.gap + w1 + group.gap / 2
            let pairTotal = max(1, leftW + rightW)
            let pairBps = UInt16((Int64(leftW) * Int64(bpsScale) + Int64(pairTotal) / 2) / Int64(pairTotal))
            return LiveGroupSeamPreview(
                seamIndex: seamIndex,
                ratioBps: snapped,
                seamX: seamX,
                leftWidth: leftW,
                rightWidth: rightW,
                detentLabel: detent,
                readoutText: formatRatioReadout(ratioBps: pairBps, leftWidth: leftW, rightWidth: rightW),
                compactRatioText: formatCompactRatio(ratioBps: pairBps)
            )
        }
    }

    public static func formatCompactRatio(ratioBps: UInt16) -> String {
        let leftPct = Int((UInt32(ratioBps) + 50) / 100)
        let clampedLeft = min(99, max(1, leftPct))
        let rightPct = 100 - clampedLeft
        return "\(clampedLeft) : \(rightPct)"
    }

    public static func formatRatioReadout(
        ratioBps: UInt16,
        leftWidth: Int32,
        rightWidth: Int32
    ) -> String {
        "\(formatCompactRatio(ratioBps: ratioBps))    \(leftWidth) · \(rightWidth) px"
    }

    public static func clampToolbarOrigin(
        origin: CGPoint,
        toolbarSize: CGSize,
        workArea: Rect,
        seams: [LiveGroupSeam],
        inset: CGFloat = 12
    ) -> CGPoint {
        let minX = CGFloat(workArea.x) + inset
        let maxX = max(minX, CGFloat(workArea.right) - toolbarSize.width - inset)
        let minY = CGFloat(workArea.y) + inset
        let maxY = max(minY, CGFloat(workArea.bottom) - toolbarSize.height - inset)

        var x = min(maxX, max(minX, origin.x))
        var y = min(maxY, max(minY, origin.y))

        let toolbarRect = CGRect(x: x, y: y, width: toolbarSize.width, height: toolbarSize.height)
        for seam in seams {
            let midY = CGFloat(seam.y) + CGFloat(seam.height) * 0.5
            let avoidZone = CGRect(
                x: CGFloat(seam.x) - 18,
                y: midY - 72,
                width: 36,
                height: 144
            )
            if toolbarRect.intersects(avoidZone) {
                let topSafeY = avoidZone.minY - toolbarSize.height - 8
                let bottomSafeY = avoidZone.maxY + 8
                if topSafeY >= minY {
                    y = topSafeY
                } else if bottomSafeY <= maxY {
                    y = bottomSafeY
                } else {
                    let leftSafeX = avoidZone.minX - toolbarSize.width - 8
                    let rightSafeX = avoidZone.maxX + 8
                    if rightSafeX <= maxX {
                        x = rightSafeX
                    } else if leftSafeX >= minX {
                        x = leftSafeX
                    }
                }
            }
        }
        return CGPoint(x: min(maxX, max(minX, x)), y: min(maxY, max(minY, y)))
    }

    private static func absDiff(_ a: UInt16, _ b: UInt16) -> UInt16 {
        a >= b ? a - b : b - a
    }
}
