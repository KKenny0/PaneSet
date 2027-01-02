import AppKit
import CoreGraphics
import XCTest
@testable import PaneSetMacCore

final class DesignSystemTests: XCTestCase {
    func testThemePalettesMatchPanelsTokens() {
        let light = ThemePalette.resolve(mode: .light, usePaperInLight: false, systemIsDark: true)
        XCTAssertEqual(light.resolved, .light)
        XCTAssertEqual(light.surface, 0xFEFEFEFF)
        XCTAssertEqual(light.fg, 0x15171CFF)
        XCTAssertEqual(light.accent, 0x245298FF)
        XCTAssertEqual(light.settingsCanvas, PaneSetTokens.Light.settingsCanvas)

        let paper = ThemePalette.resolve(mode: .light, usePaperInLight: true, systemIsDark: false)
        XCTAssertEqual(paper.resolved, .paper)
        XCTAssertEqual(paper.surface, 0xFAFBF8FF)
        XCTAssertEqual(paper.fg, 0x14191BFF)
        XCTAssertEqual(paper.accent, 0x204F82FF)

        let dark = ThemePalette.resolve(mode: .dark, usePaperInLight: true, systemIsDark: false)
        XCTAssertEqual(dark.resolved, .dark)
        XCTAssertEqual(dark.surface, 0x25272DFF)
        XCTAssertEqual(dark.fg, 0xF7F8FAFF)
        XCTAssertEqual(dark.accent, 0xA3BCFFFF)

        let color = NSColor(rgbaHex: light.accent)
        XCTAssertEqual(color.redComponent, CGFloat(0x24) / 255.0, accuracy: 0.001)
        XCTAssertEqual(color.greenComponent, CGFloat(0x52) / 255.0, accuracy: 0.001)
        XCTAssertEqual(color.blueComponent, CGFloat(0x98) / 255.0, accuracy: 0.001)
        XCTAssertEqual(color.alphaComponent, 1.0, accuracy: 0.001)
    }

    func testAccessibilityOverrides() {
        let light = ThemePalette.palette(for: .light)
        let normal = AccessibilityDisplaySettings(reduceTransparency: false, reduceMotion: false, increaseContrast: false)
        let reduced = AccessibilityDisplaySettings(reduceTransparency: true, reduceMotion: true, increaseContrast: true)

        XCTAssertEqual(light.effectivePanelFill(accessibility: normal), PaneSetTokens.Light.glass)
        let translucent = light.effectivePanelFill(accessibility: normal, transparencyPercent: 40)
        XCTAssertLessThan(translucent & 0xFF, PaneSetTokens.Light.glass & 0xFF)
        XCTAssertEqual(light.effectivePanelFill(accessibility: reduced, transparencyPercent: 40), PaneSetTokens.Light.panelFill)
        XCTAssertEqual(light.effectiveBorderColor(accessibility: normal), PaneSetTokens.Light.rule)
        XCTAssertEqual(light.effectiveBorderColor(accessibility: reduced), PaneSetTokens.Light.edge)
        XCTAssertGreaterThan(light.effectiveAnimationDuration(baseMs: 110, accessibility: normal), 0)
        XCTAssertEqual(light.effectiveAnimationDuration(baseMs: 110, accessibility: reduced), 0)
    }

    func testPaneSetJointLifecycleAndCGPath() {
        let connected = PaneSetJoint(axis: .vertical, relation: .pair, span: 280, corner: 16, progress: 0.0)
        XCTAssertNotNil(connected)
        XCTAssertFalse(connected!.path.isEmpty)
        let cgConnected = connected!.toCGPath(origin: CGPoint(x: 10, y: 20))
        XCTAssertFalse(cgConnected.isEmpty)

        let stretched = PaneSetJoint(axis: .horizontal, relation: .pair, span: 280, corner: 16, progress: 0.5)
        XCTAssertNotNil(stretched)
        XCTAssertFalse(stretched!.path.isEmpty)
        XCTAssertGreaterThan(stretched!.gap, connected!.gap)

        let detached = PaneSetJoint(axis: .vertical, relation: .pair, span: 280, corner: 16, progress: 0.9)
        XCTAssertNotNil(detached)
        XCTAssertTrue(detached!.path.isEmpty)
    }

    func testPreviewJointLayoutAndBrandMarkGeometry() {
        let rects = [
            CGRect(x: 10, y: 10, width: 140, height: 100),
            CGRect(x: 158, y: 10, width: 80, height: 100),
        ]
        let joints = PreviewJointLayout.adjacentJoints(for: rects, corner: 7)
        XCTAssertEqual(joints.count, 1)
        XCTAssertNotNil(joints[0].makeCGPath(progress: 0))

        let markPath = PaneSetMarkGeometry.makeCGPath(in: CGRect(x: 0, y: 0, width: 16, height: 16))
        XCTAssertFalse(markPath.isEmpty)
    }

    func testLayoutCalculatorMatchesMainAndOthersAndMinSize() throws {
        let area = Rect(x: 0, y: 40, width: 2560, height: 1400)
        let rects = try LayoutCalculator.arrange(area: area, count: 3, kind: .mainAndOthers, gap: 12)
        XCTAssertEqual(rects.count, 3)
        XCTAssertEqual(rects[0].x, 0)
        XCTAssertEqual(rects[0].height, 1400)
        XCTAssertEqual(rects[1].x, rects[0].width + 12)
        XCTAssertEqual(rects[1].width, rects[2].width)
        XCTAssertTrue(LayoutCalculator.validateMinSize(rects))

        let tinyArea = Rect(x: 0, y: 0, width: 400, height: 300)
        let tinyRects = try LayoutCalculator.arrange(area: tinyArea, count: 2, kind: .columns, gap: 12)
        XCTAssertFalse(LayoutCalculator.validateMinSize(tinyRects))
    }
}
