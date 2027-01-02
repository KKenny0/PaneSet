import Foundation

public enum LayoutCalculatorError: Error, Equatable, Sendable, LocalizedError {
    case invalidArea
    case coordinateOverflow
    case tooManyWindows
    case belowMinSize

    public var errorDescription: String? {
        switch self {
        case .invalidArea:
            return "工作区域无法容纳所选窗口。"
        case .coordinateOverflow:
            return "坐标计算溢出。"
        case .tooManyWindows:
            return "窗口太多，请减少选择或改用网格。"
        case .belowMinSize:
            return "预期窗口小于 \(LayoutCalculator.minPaneWidth) × \(LayoutCalculator.minPaneHeight)，请减少选择或改用网格。"
        }
    }
}

public enum LayoutCalculator {
    public static let defaultGap: Int32 = 12
    public static let minPaneWidth: Int32 = 240
    public static let minPaneHeight: Int32 = 160

    public static func arrange(
        area: Rect,
        count: Int,
        kind: ArrangementKind,
        gap: Int32 = defaultGap
    ) throws -> [Rect] {
        guard count >= 2,
              gap >= 0,
              area.width > 0,
              area.height > 0,
              area.right <= Int64(Int32.max),
              area.bottom <= Int64(Int32.max)
        else {
            throw LayoutCalculatorError.invalidArea
        }

        let resolved: ArrangementKind
        switch kind {
        case .automatic:
            resolved = count <= 3 ? .columns : .grid
        default:
            resolved = kind
        }

        let maxCells = UInt64(area.width) &* UInt64(area.height)
        if UInt64(count) > maxCells || count > 4096 {
            throw LayoutCalculatorError.tooManyWindows
        }

        var result: [Rect] = []
        result.reserveCapacity(count)

        switch resolved {
        case .mainAndOthers:
            let mainWidth64 = (Int64(area.width) - Int64(gap)) * 2 / 3
            guard let mainWidth = Int32(exactly: mainWidth64) else {
                throw LayoutCalculatorError.coordinateOverflow
            }
            let sideWidth64 = Int64(area.width) - Int64(gap) - Int64(mainWidth)
            guard let sideWidth = Int32(exactly: sideWidth64) else {
                throw LayoutCalculatorError.coordinateOverflow
            }
            guard mainWidth > 0, sideWidth > 0 else {
                throw LayoutCalculatorError.tooManyWindows
            }
            result.append(Rect(x: area.x, y: area.y, width: mainWidth, height: area.height))
            let sideX64 = Int64(area.x) + Int64(mainWidth) + Int64(gap)
            guard let sideX = Int32(exactly: sideX64) else {
                throw LayoutCalculatorError.coordinateOverflow
            }
            for i in 0..<(count - 1) {
                let (top, height) = try partition(extent: area.height, parts: count - 1, index: i, gap: gap)
                guard let y = Int32(exactly: Int64(area.y) + Int64(top)) else {
                    throw LayoutCalculatorError.coordinateOverflow
                }
                result.append(Rect(x: sideX, y: y, width: sideWidth, height: height))
            }
        case .columns, .grid, .automatic:
            let columns: Int = resolved == .grid ? Int(ceil(sqrt(Double(count)))) : count
            let rows = (count + columns - 1) / columns
            for i in 0..<count {
                let (left, width) = try partition(extent: area.width, parts: columns, index: i % columns, gap: gap)
                let (top, height) = try partition(extent: area.height, parts: rows, index: i / columns, gap: gap)
                guard let x = Int32(exactly: Int64(area.x) + Int64(left)),
                      let y = Int32(exactly: Int64(area.y) + Int64(top))
                else {
                    throw LayoutCalculatorError.coordinateOverflow
                }
                result.append(Rect(x: x, y: y, width: width, height: height))
            }
        }

        if result.contains(where: { $0.width <= 0 || $0.height <= 0 }) {
            throw LayoutCalculatorError.tooManyWindows
        }
        return result
    }

    public static func zones(
        area: Rect,
        template: ZoneTemplate,
        gap: Int32 = defaultGap
    ) throws -> [Rect] {
        switch template {
        case .twoColumns:
            return try arrange(area: area, count: 2, kind: .columns, gap: gap)
        case .threeColumns:
            return try arrange(area: area, count: 3, kind: .columns, gap: gap)
        case .mainAndSide:
            return try arrange(area: area, count: 2, kind: .mainAndOthers, gap: gap)
        case .sideAndMain:
            let base = try arrange(area: area, count: 2, kind: .mainAndOthers, gap: gap)
            return try mirror(zones: base, area: area)
        case .twoRows:
            return try rows(area: area, count: 2, gap: gap)
        case .grid:
            return try arrange(area: area, count: 4, kind: .grid, gap: gap)
        }
    }

    public static func zoneCaptions(for template: ZoneTemplate) -> [String] {
        switch template {
        case .twoColumns:
            return ["左栏 · 1/2", "右栏 · 1/2"]
        case .threeColumns:
            return ["左栏 · 1/3", "中栏 · 1/3", "右栏 · 1/3"]
        case .mainAndSide:
            return ["主工作区 · 2/3", "侧对照栏 · 1/3"]
        case .sideAndMain:
            return ["侧对照栏 · 1/3", "主工作区 · 2/3"]
        case .twoRows:
            return ["上栏 · 1/2", "下栏 · 1/2"]
        case .grid:
            return ["左上 · 1/4", "右上 · 1/4", "左下 · 1/4", "右下 · 1/4"]
        }
    }

    public static func validateMinSize(_ rects: [Rect]) -> Bool {
        rects.allSatisfy { $0.width >= minPaneWidth && $0.height >= minPaneHeight }
    }

    private static func mirror(zones: [Rect], area: Rect) throws -> [Rect] {
        var result: [Rect] = []
        result.reserveCapacity(zones.count)
        for zone in zones.reversed() {
            let offset = Int64(zone.x) - Int64(area.x)
            let mirroredX64 = Int64(area.x) + Int64(area.width) - offset - Int64(zone.width)
            guard let x = Int32(exactly: mirroredX64) else {
                throw LayoutCalculatorError.coordinateOverflow
            }
            result.append(Rect(x: x, y: zone.y, width: zone.width, height: zone.height))
        }
        return result
    }

    private static func rows(area: Rect, count: Int, gap: Int32) throws -> [Rect] {
        guard count > 0,
              gap >= 0,
              area.width > 0,
              area.height > 0,
              area.right <= Int64(Int32.max),
              area.bottom <= Int64(Int32.max)
        else {
            throw LayoutCalculatorError.invalidArea
        }
        guard count <= Int(area.height) else {
            throw LayoutCalculatorError.tooManyWindows
        }
        var result: [Rect] = []
        result.reserveCapacity(count)
        for i in 0..<count {
            let (top, height) = try partition(extent: area.height, parts: count, index: i, gap: gap)
            guard let y = Int32(exactly: Int64(area.y) + Int64(top)), height > 0 else {
                throw LayoutCalculatorError.coordinateOverflow
            }
            result.append(Rect(x: area.x, y: y, width: area.width, height: height))
        }
        return result
    }

    private static func partition(extent: Int32, parts: Int, index: Int, gap: Int32) throws -> (Int32, Int32) {
        let parts64 = Int64(parts)
        let index64 = Int64(index)
        let gap64 = Int64(gap)
        let available = Int64(extent) - gap64 * (parts64 - 1)
        guard available >= parts64 else {
            throw LayoutCalculatorError.tooManyWindows
        }
        let start64 = available * index64 / parts64 + gap64 * index64
        let end64 = available * (index64 + 1) / parts64 + gap64 * index64
        guard let start = Int32(exactly: start64),
              let size = Int32(exactly: end64 - start64)
        else {
            throw LayoutCalculatorError.coordinateOverflow
        }
        return (start, size)
    }
}
