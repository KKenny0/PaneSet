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

    func testLoginItemToggleDefaultOffStatusReadoutFailureRollbackAndSectionReset() throws {
        let app = NSApplication.shared
        app.setActivationPolicy(.prohibited)

        final class InMemoryLoginItemManager: LoginItemManaging, @unchecked Sendable {
            private let lock = NSLock()
            var state: LoginItemRegistrationState = .notRegistered
            var nextRegisterResult: LoginItemRegistrationState = .enabled
            var nextUnregisterResult: LoginItemRegistrationState = .notRegistered
            var registerCallCount: Int = 0
            var unregisterCallCount: Int = 0
            var openSettingsCallCount: Int = 0

            func currentState() -> LoginItemRegistrationState {
                lock.lock()
                defer { lock.unlock() }
                return state
            }

            func setEnabled(_ enabled: Bool) -> LoginItemRegistrationState {
                lock.lock()
                defer { lock.unlock() }
                if enabled {
                    registerCallCount += 1
                    let result = nextRegisterResult
                    if case .error = result {
                        return result
                    }
                    state = result
                    return state
                } else {
                    unregisterCallCount += 1
                    let result = nextUnregisterResult
                    if case .error = result {
                        return result
                    }
                    state = result
                    return state
                }
            }

            func openSystemLoginItemsSettings() {
                lock.lock()
                defer { lock.unlock() }
                openSettingsCallCount += 1
            }
        }

        let (defaults, suite) = makeIsolatedDefaults()
        defer { defaults.removePersistentDomain(forName: suite) }

        let manager = InMemoryLoginItemManager()
        let store = HotkeySettingsStore(userDefaults: defaults)
        let controller = SettingsWindowController(
            settings: store,
            loginItemManager: manager,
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

        XCTAssertEqual(manager.registerCallCount, 0)
        XCTAssertEqual(manager.unregisterCallCount, 0)
        XCTAssertFalse(store.launchAtLogin)

        controller.selectSection(.general)
        let initialSwitch = try XCTUnwrap(controller.loginItemSwitch)
        let initialStatus = try XCTUnwrap(controller.loginItemStatusLabel)
        XCTAssertEqual(initialSwitch.state, .off)
        XCTAssertEqual(initialStatus.stringValue, LoginItemRegistrationState.notRegistered.statusDescription)
        XCTAssertNil(controller.loginItemSettingsButton)

        initialSwitch.state = .on
        XCTAssertTrue(initialSwitch.sendAction(initialSwitch.action, to: initialSwitch.target))
        XCTAssertEqual(manager.registerCallCount, 1)
        XCTAssertTrue(store.launchAtLogin)
        XCTAssertEqual(controller.loginItemSwitch?.state, .on)
        XCTAssertEqual(
            controller.loginItemStatusLabel?.stringValue,
            LoginItemRegistrationState.enabled.statusDescription
        )
        XCTAssertNil(controller.loginItemSettingsButton)

        manager.state = .notRegistered
        manager.nextRegisterResult = .requiresApproval
        controller.render()
        let approvalSwitch = try XCTUnwrap(controller.loginItemSwitch)
        approvalSwitch.state = .on
        XCTAssertTrue(approvalSwitch.sendAction(approvalSwitch.action, to: approvalSwitch.target))
        XCTAssertEqual(controller.loginItemSwitch?.state, .on)
        XCTAssertTrue(store.launchAtLogin)
        XCTAssertEqual(
            controller.loginItemStatusLabel?.stringValue,
            LoginItemRegistrationState.requiresApproval.statusDescription
        )
        let openSettingsBtn = try XCTUnwrap(controller.loginItemSettingsButton)
        XCTAssertEqual(openSettingsBtn.title, "打开登录项设置…")
        XCTAssertTrue(openSettingsBtn.sendAction(openSettingsBtn.action, to: openSettingsBtn.target))
        XCTAssertEqual(manager.openSettingsCallCount, 1)

        manager.state = .notRegistered
        manager.nextRegisterResult = .error("需要放入应用程序目录")
        controller.render()
        let failingSwitch = try XCTUnwrap(controller.loginItemSwitch)
        failingSwitch.state = .on
        XCTAssertTrue(failingSwitch.sendAction(failingSwitch.action, to: failingSwitch.target))
        XCTAssertEqual(controller.loginItemSwitch?.state, .off)
        XCTAssertFalse(store.launchAtLogin)
        XCTAssertEqual(
            controller.loginItemStatusLabel?.stringValue,
            LoginItemRegistrationState.error("需要放入应用程序目录").statusDescription
        )
        XCTAssertNil(controller.loginItemSettingsButton)

        manager.state = .enabled
        manager.nextUnregisterResult = .error("注销被系统拒绝")
        store.setLaunchAtLogin(true)
        controller.render()
        let failingOffSwitch = try XCTUnwrap(controller.loginItemSwitch)
        failingOffSwitch.state = .off
        XCTAssertTrue(failingOffSwitch.sendAction(failingOffSwitch.action, to: failingOffSwitch.target))
        XCTAssertEqual(controller.loginItemSwitch?.state, .on)
        XCTAssertTrue(store.launchAtLogin)
        XCTAssertEqual(
            controller.loginItemStatusLabel?.stringValue,
            LoginItemRegistrationState.error("注销被系统拒绝").statusDescription
        )

        manager.unregisterCallCount = 0
        manager.state = .enabled
        manager.nextUnregisterResult = .notRegistered
        store.setLaunchAtLogin(true)
        store.setShowMenuBarIcon(false)
        controller.render()
        let resetBtn = try XCTUnwrap(controller.resetSectionButton)
        XCTAssertEqual(manager.unregisterCallCount, 0)
        XCTAssertTrue(resetBtn.sendAction(resetBtn.action, to: resetBtn.target))
        XCTAssertEqual(manager.unregisterCallCount, 1)
        XCTAssertFalse(store.launchAtLogin)
        XCTAssertTrue(store.showMenuBarIcon)
        XCTAssertEqual(controller.loginItemSwitch?.state, .off)
        XCTAssertEqual(
            controller.loginItemStatusLabel?.stringValue,
            LoginItemRegistrationState.notRegistered.statusDescription
        )
    }

    func testSettingsControlsExposeVoiceOverAccessibilityMetadata() throws {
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

        XCTAssertEqual(controller.sidebarButtons.count, SettingsSection.allCases.count)
        for section in SettingsSection.allCases {
            let btn = try XCTUnwrap(controller.sidebarButtons[section])
            XCTAssertEqual(btn.accessibilityLabel(), section.title)
            XCTAssertEqual(btn.accessibilityRole(), .button)
            XCTAssertEqual(btn.accessibilityValue() as? String, section == .hotkeys ? "已选中" : "未选中")
        }

        let row = try XCTUnwrap(controller.shortcutRows[.openOverview])
        XCTAssertEqual(row.infoButton.accessibilityRole(), .button)
        XCTAssertEqual(row.infoButton.accessibilityLabel(), "查看「打开窗口总览」说明")
        XCTAssertEqual(row.infoButton.accessibilityValue() as? String, "已收起")
        XCTAssertEqual(row.enableSwitch.accessibilityLabel(), "启用「打开窗口总览」快捷键")

        XCTAssertEqual(row.recorderButton.accessibilityRole(), .button)
        XCTAssertEqual(row.recorderButton.accessibilityLabel(), "设置「打开窗口总览」快捷键")
        XCTAssertEqual(
            row.recorderButton.accessibilityValue() as? String,
            store.binding(for: .openOverview).combo.displayString
        )

        row.recorderButton.beginRecording()
        XCTAssertEqual(row.recorderButton.accessibilityValue() as? String, "正在录制快捷键")
        row.recorderButton.cancelRecording()

        store.setEnabled(false, for: .openOverview)
        controller.render()
        let disabledRow = try XCTUnwrap(controller.shortcutRows[.openOverview])
        XCTAssertEqual(disabledRow.recorderButton.accessibilityValue() as? String, "已禁用")

        controller.selectSection(.general)
        let loginSwitch = try XCTUnwrap(controller.loginItemSwitch)
        XCTAssertEqual(loginSwitch.accessibilityLabel(), "登录时自动启动")
        let resetBtn = try XCTUnwrap(controller.resetSectionButton)
        XCTAssertEqual(resetBtn.accessibilityLabel(), "恢复「常规」默认设置")
    }
}
