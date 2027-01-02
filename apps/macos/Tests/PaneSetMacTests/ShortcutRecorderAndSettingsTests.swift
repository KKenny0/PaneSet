import AppKit
import Carbon
import Foundation
import XCTest
@testable import PaneSetMacCore

@MainActor
final class ShortcutRecorderAndSettingsTests: XCTestCase {
    private func makeIsolatedDefaults() -> (UserDefaults, String) {
        let suite = "com.paneset.tests.\(UUID().uuidString)"
        let defaults = UserDefaults(suiteName: suite)!
        defaults.removePersistentDomain(forName: suite)
        return (defaults, suite)
    }

    private func makeKeyEvent(
        windowNumber: Int,
        keyCode: UInt16,
        characters: String,
        modifiers: NSEvent.ModifierFlags
    ) throws -> NSEvent {
        try XCTUnwrap(
            NSEvent.keyEvent(
                with: .keyDown,
                location: .zero,
                modifierFlags: modifiers,
                timestamp: ProcessInfo.processInfo.systemUptime,
                windowNumber: windowNumber,
                context: nil,
                characters: characters,
                charactersIgnoringModifiers: characters,
                isARepeat: false,
                keyCode: keyCode
            )
        )
    }

    func testShiftTabExitsRecordingAndFocusesSameRowInfoButton() throws {
        let app = NSApplication.shared
        app.setActivationPolicy(.prohibited)

        let (defaults, suite) = makeIsolatedDefaults()
        defer { defaults.removePersistentDomain(forName: suite) }

        let store = HotkeySettingsStore(userDefaults: defaults)
        let controller = SettingsWindowController(
            settings: store,
            paletteProvider: { .palette(for: .dark) },
            accessibilityProvider: { AccessibilityDisplaySettings() },
            screenCaptureAuthorizedProvider: { false },
            requestScreenCaptureHandler: {}
        )
        guard let window = controller.window else {
            return XCTFail("expected Settings NSWindow")
        }
        defer { window.close() }

        window.setFrameOrigin(NSPoint(x: -10_000, y: -10_000))
        controller.selectSection(.hotkeys)

        let action: GlobalHotkeyAction = .openOverview
        let originalCombo = store.binding(for: action).combo
        let row = try XCTUnwrap(controller.shortcutRows[action])

        row.recorderButton.performClick(nil)
        XCTAssertTrue(row.recorderButton.isRecording)
        XCTAssertTrue(window.firstResponder === row.recorderButton)

        let shiftTab = try makeKeyEvent(
            windowNumber: window.windowNumber,
            keyCode: UInt16(kVK_Tab),
            characters: "\u{19}",
            modifiers: .shift
        )
        row.recorderButton.keyDown(with: shiftTab)

        XCTAssertFalse(row.recorderButton.isRecording)
        XCTAssertEqual(store.binding(for: action).combo, originalCombo)
        XCTAssertTrue(
            window.firstResponder === row.infoButton,
            "Shift+Tab 退出录制后焦点必须落在同一行的说明按钮上"
        )
    }

    func testRecordNewComboDetectDuplicateDisableAndResetActiveSectionOnly() throws {
        let app = NSApplication.shared
        app.setActivationPolicy(.prohibited)

        let (defaults, suite) = makeIsolatedDefaults()
        defer { defaults.removePersistentDomain(forName: suite) }

        let store = HotkeySettingsStore(userDefaults: defaults)
        let controller = SettingsWindowController(
            settings: store,
            paletteProvider: { .palette(for: .light) },
            accessibilityProvider: { AccessibilityDisplaySettings() },
            screenCaptureAuthorizedProvider: { false },
            requestScreenCaptureHandler: {}
        )
        guard let window = controller.window else {
            return XCTFail("expected Settings NSWindow")
        }
        defer { window.close() }

        window.setFrameOrigin(NSPoint(x: -10_000, y: -10_000))
        controller.selectSection(.hotkeys)

        let overviewRow = try XCTUnwrap(controller.shortcutRows[.openOverview])
        overviewRow.recorderButton.beginRecording()
        XCTAssertTrue(overviewRow.recorderButton.isRecording)

        let ctrlOptK = try makeKeyEvent(
            windowNumber: window.windowNumber,
            keyCode: UInt16(kVK_ANSI_K),
            characters: "k",
            modifiers: [.control, .option]
        )
        overviewRow.recorderButton.keyDown(with: ctrlOptK)

        XCTAssertFalse(overviewRow.recorderButton.isRecording)
        let savedOverview = store.binding(for: .openOverview)
        XCTAssertEqual(savedOverview.combo.keyCode, UInt32(kVK_ANSI_K))
        XCTAssertEqual(savedOverview.combo.carbonModifiers, UInt32(controlKey | optionKey))
        XCTAssertTrue(savedOverview.enabled)

        let mruRow = try XCTUnwrap(controller.shortcutRows[.arrangeMruTwo])
        mruRow.recorderButton.beginRecording()
        mruRow.recorderButton.keyDown(with: ctrlOptK)

        XCTAssertEqual(
            store.duplicateConflict(for: .openOverview, combo: savedOverview.combo),
            .arrangeMruTwo
        )
        XCTAssertEqual(
            store.duplicateConflict(for: .arrangeMruTwo, combo: savedOverview.combo),
            .openOverview
        )
        XCTAssertNotNil(store.conflictHint(for: .arrangeMruTwo))

        let updatedMruRow = try XCTUnwrap(controller.shortcutRows[.arrangeMruTwo])
        updatedMruRow.recorderButton.beginRecording()
        let deleteKey = try makeKeyEvent(
            windowNumber: window.windowNumber,
            keyCode: UInt16(kVK_Delete),
            characters: "\u{7f}",
            modifiers: []
        )
        updatedMruRow.recorderButton.keyDown(with: deleteKey)
        XCTAssertFalse(store.binding(for: .arrangeMruTwo).enabled)

        store.setDefaultGap(24)
        store.setDefaultCreateLiveGroup(true)
        store.setThemeMode(.dark)

        store.resetSectionDefaults(.hotkeys)
        XCTAssertEqual(store.binding(for: .openOverview).combo, GlobalHotkeyAction.openOverview.defaultCombo)
        XCTAssertTrue(store.binding(for: .arrangeMruTwo).enabled)
        XCTAssertEqual(store.defaultGap, 24)
        XCTAssertTrue(store.defaultCreateLiveGroup)
        XCTAssertEqual(store.themeMode, .dark)

        store.resetSectionDefaults(.arrangement)
        XCTAssertEqual(store.defaultGap, LayoutCalculator.defaultGap)
        XCTAssertEqual(store.defaultArrangement, .automatic)
        XCTAssertTrue(store.defaultCreateLiveGroup)
        XCTAssertEqual(store.themeMode, .dark)
    }
}
