const { useState, useRef, useEffect, useCallback } = React;

function App() {
  const [os, setOs] = useState("macos"); // 'macos' | 'windows'
  const [theme, setTheme] = useState("dark"); // 'dark' | 'light'
  const [liveThumbnails, setLiveThumbnails] = useState(true);
  const [gapPx, setGapPx] = useState(12);
  const [excludeCapture, setExcludeCapture] = useState(true);
  const [keyOverridesByOs, setKeyOverridesByOs] = useState({ macos: {}, windows: {} });
  const [disabledKeys, setDisabledKeys] = useState({});

  // Desktop Windows state
  const [windows, setWindows] = useState(() => INITIAL_WINDOWS.map((w) => ({ ...w, bounds: { ...w.bounds } })));
  const [focusedId, setFocusedId] = useState("spa-v4");

  // Active Surface / Mode state
  const [hudOpen, setHudOpen] = useState(true); // Start on Surface 1 so user immediately sees the flagship HUD over real windows!
  const [stagePreflightOpen, setStagePreflightOpen] = useState(false);
  const [stageActive, setStageActive] = useState(false);
  const [stageWhitelist, setStageWhitelist] = useState(["ic-deck", "valuation"]);
  const [uipiHandled, setUipiHandled] = useState(false);
  const [interceptedLogs, setInterceptedLogs] = useState([]);
  const [trayOpen, setTrayOpen] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [tweaksOpen, setTweaksOpen] = useState(false);

  // HUD Selection state
  const [selectedIds, setSelectedIds] = useState(["spa-v3", "spa-v4"]);
  const [targetDisplayId, setTargetDisplayId] = useState(1);
  const [layoutKind, setLayoutKind] = useState("automatic");
  const [createLiveGroup, setCreateLiveGroup] = useState(true);

  // Surface 2A — Active LiveGroup state
  const [liveGroup, setLiveGroup] = useState(null);
  const [isResizingGroup, setIsResizingGroup] = useState(false);
  const [syncPulse, setSyncPulse] = useState(false);

  // Surface 2B — Drag-to-Zone state
  const [dragWinId, setDragWinId] = useState(null);
  const [dragTemplate, setDragTemplate] = useState("two-columns");

  // Persistent SnapshotStack & Trust Toast
  const [snapshots, setSnapshots] = useState(INITIAL_SNAPSHOTS);
  const [toast, setToast] = useState(null);

  const stageRef = useRef(null);
  const scrollRefs = useRef({});
  const syncingRef = useRef(false);
  const toastTimerRef = useRef(null);
  const pulseTimerRef = useRef(null);

  // Sync root attributes for theme & OS native tokens
  useEffect(() => {
    document.documentElement.setAttribute("data-theme", theme);
    document.documentElement.setAttribute("data-os", os);
  }, [theme, os]);

  const showToast = useCallback((message, canUndo = true) => {
    setToast({ message, canUndo });
    if (toastTimerRef.current) clearTimeout(toastTimerRef.current);
    toastTimerRef.current = setTimeout(() => setToast(null), 5000);
  }, []);

  const captureBoundsMap = useCallback(
    (winList) => {
      const map = {};
      winList.forEach((w) => {
        map[w.id] = { bounds: { ...w.bounds }, zIndex: w.zIndex };
      });
      return map;
    },
    []
  );

  const pushSnapshot = useCallback((label, kind, windowCount, boundsMap) => {
    const now = new Date();
    const hh = String(now.getHours()).padStart(2, "0");
    const mm = String(now.getMinutes()).padStart(2, "0");
    const entry = {
      id: Date.now(),
      time: `${hh}:${mm}`,
      label,
      kind,
      windowCount,
      boundsMap,
    };
    setSnapshots((prev) => [entry, ...prev].slice(0, 12));
    return entry.id;
  }, []);

  const restoreSnapshot = useCallback(
    (snapId) => {
      const target = snapId
        ? snapshots.find((s) => s.id === snapId)
        : snapshots[0];
      if (!target) return;

      setLiveGroup(null);
      setStageActive(false);

      if (target.boundsMap) {
        setWindows((prev) =>
          prev.map((w) =>
            target.boundsMap[w.id]
              ? { ...w, bounds: { ...target.boundsMap[w.id].bounds }, zIndex: target.boundsMap[w.id].zIndex }
              : w
          )
        );
      } else {
        setWindows(INITIAL_WINDOWS.map((w) => ({ ...w, bounds: { ...w.bounds } })));
      }
      setSnapshots((prev) => prev.filter((s) => s.id !== target.id));
      showToast(`已从快照栈恢复：${target.label}`, false);
    },
    [snapshots, showToast]
  );

  // Arrange selected windows & optionally create a LiveGroup
  const applyArrangement = useCallback(
    (idsToArrange, kindToUse, asLiveGroup, labelOverride) => {
      if (idsToArrange.length < 2) return;
      const beforeMap = captureBoundsMap(windows);
      const splitRatio = kindToUse === "main-and-others" ? 0.58 : 0.5;
      const topReserve = asLiveGroup ? 5.6 : 2.6;
      const rects = computeArrangementRects(idsToArrange.length, kindToUse, gapPx, splitRatio, topReserve);

      setWindows((prev) =>
        prev.map((w) => {
          const idx = idsToArrange.indexOf(w.id);
          if (idx === -1) return { ...w, zIndex: Math.min(w.zIndex, 16) };
          return {
            ...w,
            bounds: rects[idx],
            zIndex: 35 + (idsToArrange.length - idx),
          };
        })
      );

      const label =
        labelOverride ||
        `排布 ${idsToArrange.length} 扇窗口${asLiveGroup ? " · 活组" : ""}`;
      pushSnapshot(label, "arrange", idsToArrange.length, beforeMap);

      if (asLiveGroup) {
        setLiveGroup({
          memberIds: [...idsToArrange],
          kind: kindToUse,
          splitRatio,
          syncScroll: idsToArrange.includes("spa-v3") && idsToArrange.includes("spa-v4"),
        });
      } else {
        setLiveGroup(null);
      }

      setStageActive(false);
      setHudOpen(false);
      setFocusedId(idsToArrange[0]);
      const keysNow = getKeyLabels(os, keyOverridesByOs[os]);
      showToast(`已${label} · 按 ${keysNow.undo} 可随时复原`, true);
    },
    [windows, gapPx, os, keyOverridesByOs, captureBoundsMap, pushSnapshot, showToast]
  );

  const handleQuickMru = useCallback(
    (count) => {
      const eligible = windows
        .filter((w) => !(os === "windows" && w.elevated))
        .sort((a, b) => a.mruRank - b.mruRank)
        .slice(0, count)
        .map((w) => w.id);
      setSelectedIds(eligible);
      applyArrangement(eligible, count === 3 ? "main-and-others" : "columns", true, `MRU 直达 ${eligible.length} 窗活组`);
    },
    [windows, os, applyArrangement]
  );

  // LiveGroup real-time vernier gutter resize
  const handleResizeSplit = useCallback(
    (newRatio) => {
      if (!liveGroup) return;
      const rects = computeArrangementRects(liveGroup.memberIds.length, liveGroup.kind, gapPx, newRatio, 5.6);
      setLiveGroup((prev) => (prev ? { ...prev, splitRatio: newRatio } : null));
      setWindows((prev) =>
        prev.map((w) => {
          const idx = liveGroup.memberIds.indexOf(w.id);
          if (idx === -1) return w;
          return { ...w, bounds: rects[idx] };
        })
      );
    },
    [liveGroup, gapPx]
  );

  // Re-apply spacing live when gapPx changes in Settings while LiveGroup is active
  useEffect(() => {
    if (!liveGroup) return;
    const rects = computeArrangementRects(liveGroup.memberIds.length, liveGroup.kind, gapPx, liveGroup.splitRatio, 5.6);
    setWindows((prev) =>
      prev.map((w) => {
        const idx = liveGroup.memberIds.indexOf(w.id);
        if (idx === -1) return w;
        return { ...w, bounds: rects[idx] };
      })
    );
  }, [gapPx]);

  // LiveGroup synchronized scroll handler (real scrollTop mirroring!)
  const handleSyncScroll = useCallback(
    (sourceId, scrollTop) => {
      if (!liveGroup || !liveGroup.syncScroll || syncingRef.current) return;
      if (!liveGroup.memberIds.includes(sourceId)) return;

      syncingRef.current = true;
      liveGroup.memberIds.forEach((id) => {
        if (id !== sourceId && scrollRefs.current[id]) {
          scrollRefs.current[id].scrollTop = scrollTop;
        }
      });

      setSyncPulse(true);
      if (pulseTimerRef.current) clearTimeout(pulseTimerRef.current);
      pulseTimerRef.current = setTimeout(() => setSyncPulse(false), 650);

      requestAnimationFrame(() => {
        syncingRef.current = false;
      });
    },
    [liveGroup]
  );

  const handleSwapLiveGroup = useCallback(() => {
    if (!liveGroup || liveGroup.memberIds.length < 2) return;
    const rotated = [...liveGroup.memberIds.slice(1), liveGroup.memberIds[0]];
    const rects = computeArrangementRects(rotated.length, liveGroup.kind, gapPx, liveGroup.splitRatio, 5.6);
    setLiveGroup((prev) => (prev ? { ...prev, memberIds: rotated } : null));
    setWindows((prev) =>
      prev.map((w) => {
        const idx = rotated.indexOf(w.id);
        if (idx === -1) return w;
        return { ...w, bounds: rects[idx] };
      })
    );
  }, [liveGroup, gapPx]);

  const handleDissolveLiveGroup = useCallback(() => {
    if (!liveGroup) return;
    const arrangeSnap = snapshots.find((s) => s.kind === "arrange" && s.boundsMap);
    if (arrangeSnap) {
      restoreSnapshot(arrangeSnap.id);
    } else {
      setLiveGroup(null);
      showToast("已解散活组", false);
    }
  }, [liveGroup, snapshots, restoreSnapshot, showToast]);

  // Drag-to-Zone Drop Commit
  const handleDropZone = useCallback(
    (winId, zone) => {
      const beforeMap = captureBoundsMap(windows);
      const targetWin = windows.find((w) => w.id === winId);
      setWindows((prev) =>
        prev.map((w) =>
          w.id === winId
            ? { ...w, bounds: { x: zone.x, y: zone.y, w: zone.w, h: zone.h }, zIndex: 42 }
            : w
        )
      );
      setDragWinId(null);
      setLiveGroup(null);
      const label = `单窗投放 · ${targetWin ? targetWin.appName : ""} 至 ${zone.name}`;
      pushSnapshot(label, "single-drop", 1, beforeMap);
      showToast(`已投放至 ${zone.name} · 快照栈已独立存档`, true);
    },
    [windows, captureBoundsMap, pushSnapshot, showToast]
  );

  // Stage Mode Enter & Exit (reserve 5.8% top headroom for Stage Guard Pill)
  const handleEnterStage = useCallback(() => {
    if (stageWhitelist.length === 0) return;
    const beforeMap = captureBoundsMap(windows);
    const rects = computeArrangementRects(stageWhitelist.length, "columns", gapPx, 0.5, 5.8);
    setWindows((prev) =>
      prev.map((w) => {
        const idx = stageWhitelist.indexOf(w.id);
        if (idx === -1) return w;
        return { ...w, bounds: rects[idx], zIndex: 40 + (stageWhitelist.length - idx) };
      })
    );
    pushSnapshot(`进入演示态 · 放行 ${stageWhitelist.length} 窗`, "stage", windows.length, beforeMap);
    setLiveGroup(null);
    setHudOpen(false);
    setStagePreflightOpen(false);
    setInterceptedLogs([]);
    setStageActive(true);
    showToast(`已进入演示态 · ${windows.length - stageWhitelist.length} 扇非白名单窗口已静默隐匿`, false);
  }, [stageWhitelist, windows, gapPx, captureBoundsMap, pushSnapshot, showToast]);

  const handleExitStage = useCallback(() => {
    const stageSnap = snapshots.find((s) => s.kind === "stage" && s.boundsMap);
    setStageActive(false);
    setInterceptedLogs([]);
    if (stageSnap) {
      restoreSnapshot(stageSnap.id);
    } else {
      showToast("已退出演示态并复原会前桌面", false);
    }
  }, [snapshots, restoreSnapshot, showToast]);

  const handleRevealOneInStage = useCallback(
    (winId) => {
      if (stageWhitelist.includes(winId)) return;
      const next = [...stageWhitelist, winId];
      setStageWhitelist(next);
      const rects = computeArrangementRects(next.length, "columns", gapPx, 0.5, 5.8);
      setWindows((prev) =>
        prev.map((w) => {
          const idx = next.indexOf(w.id);
          if (idx === -1) return w;
          return { ...w, bounds: rects[idx], zIndex: 42 };
        })
      );
      const w = windows.find((x) => x.id === winId);
      showToast(`已临时放行「${w ? getWindowDisplayTitle(w, os) : ""}」上台`, false);
    },
    [stageWhitelist, gapPx, windows, os, showToast]
  );

  // Global keyboard shortcuts (authentic desktop feel!)
  useEffect(() => {
    const onGlobalKey = (e) => {
      if ((e.metaKey || e.ctrlKey) && e.altKey && e.code === "Space") {
        e.preventDefault();
        setStagePreflightOpen(false);
        setSettingsOpen(false);
        setTrayOpen(false);
        setHudOpen((v) => !v);
      } else if ((e.metaKey || e.ctrlKey) && e.altKey && e.key.toLowerCase() === "z") {
        e.preventDefault();
        restoreSnapshot();
      } else if ((e.metaKey || e.ctrlKey) && (e.shiftKey || e.altKey) && e.key.toLowerCase() === "p") {
        e.preventDefault();
        if (stageActive) {
          handleExitStage();
        } else {
          setHudOpen(false);
          setStagePreflightOpen((v) => !v);
        }
      } else if ((e.metaKey || e.ctrlKey) && e.key === ",") {
        e.preventDefault();
        setHudOpen(false);
        setStagePreflightOpen(false);
        setTrayOpen(false);
        setSettingsOpen((v) => !v);
      } else if (e.key === "Escape") {
        if (dragWinId) setDragWinId(null);
        else if (settingsOpen) setSettingsOpen(false);
        else if (stagePreflightOpen) setStagePreflightOpen(false);
        else if (trayOpen) setTrayOpen(false);
      }
    };
    window.addEventListener("keydown", onGlobalKey);
    return () => window.removeEventListener("keydown", onGlobalKey);
  }, [restoreSnapshot, stageActive, handleExitStage, dragWinId, settingsOpen, stagePreflightOpen, trayOpen]);

  // Helper to jump cleanly between all 4 Surfaces from the Prototype Control Dock
  const switchSurface = (surface) => {
    setHudOpen(false);
    setStagePreflightOpen(false);
    setDragWinId(null);
    setTrayOpen(false);
    setSettingsOpen(false);

    if (surface === "hud") {
      setStageActive(false);
      setHudOpen(true);
    } else if (surface === "livegroup") {
      setStageActive(false);
      applyArrangement(["spa-v3", "spa-v4"], "columns", true, "双合同红线对照 · 活组");
    } else if (surface === "drag") {
      setStageActive(false);
      setLiveGroup(null);
      setDragWinId("valuation");
    } else if (surface === "stage") {
      setStagePreflightOpen(true);
    } else if (surface === "tray") {
      setStageActive(false);
      setTrayOpen(true);
    } else if (surface === "settings") {
      setStageActive(false);
      setSettingsOpen(true);
    }
  };

  const cloakedWindows = stageActive
    ? windows.filter((w) => !stageWhitelist.includes(w.id) && !(os === "windows" && w.elevated && !uipiHandled))
    : [];

  const currentOverrides = keyOverridesByOs[os] || {};
  const keys = getKeyLabels(os, currentOverrides);

  const handleUpdateHotkey = useCallback(
    (id, newCombo) => {
      setKeyOverridesByOs((prev) => ({
        ...prev,
        [os]: { ...(prev[os] || {}), [id]: newCombo },
      }));
      showToast(`已更新快捷键绑定：${newCombo}`, false);
    },
    [os, showToast]
  );

  const handleToggleHotkeyEnabled = useCallback((id) => {
    setDisabledKeys((prev) => ({ ...prev, [id]: !prev[id] }));
  }, []);

  const handleResetAllHotkeys = useCallback(() => {
    setKeyOverridesByOs((prev) => ({ ...prev, [os]: {} }));
    setDisabledKeys({});
    showToast("已恢复全部默认快捷键", false);
  }, [os, showToast]);

  return (
    <div className={`workbench-shell${stageActive ? " stage-live" : ""}`}>
      <div className="desktop-grid-texture" aria-hidden="true"></div>

      {/* macOS Top Menu Bar */}
      {os === "macos" && (
        <header className="macos-menubar">
          <div className="menubar-left">
            <span className="menubar-app">Word</span>
            <span className="menubar-item">文件</span>
            <span className="menubar-item">编辑</span>
            <span className="menubar-item">审阅</span>
            <span className="menubar-item">窗口</span>
          </div>
          <div className="menubar-right">
            <button
              type="button"
              className={`menubar-tray-btn${trayOpen ? " active" : ""}`}
              onClick={() => setTrayOpen((v) => !v)}
              aria-label="打开 PaneSet 菜单栏状态面板"
            >
              <PaneSetMark size={14} accent={Boolean(liveGroup || stageActive)} />
              {(liveGroup || stageActive) && (
                <span className={`tray-status-dot${stageActive ? " stage" : ""}`}></span>
              )}
              <span className="mono" style={{ fontSize: "11px" }}>
                {stageActive ? "演示态" : liveGroup ? `活组·${liveGroup.memberIds.length}` : "PaneSet"}
              </span>
            </button>
            <span className="menubar-clock mono">周二 14:32</span>
          </div>
        </header>
      )}

      {/* Main Desktop Stage */}
      <main className="desktop-stage" ref={stageRef}>
        {/* Simulated Real B2B Application Windows */}
        {windows.map((win) => {
          const isCloaked =
            stageActive &&
            !stageWhitelist.includes(win.id) &&
            !(os === "windows" && win.elevated && !uipiHandled);
          const isUipiExposed = stageActive && os === "windows" && win.elevated && !uipiHandled;
          const isGrouped = Boolean(liveGroup && liveGroup.memberIds.includes(win.id));

          return (
            <DesktopWindow
              key={win.id}
              win={win}
              os={os}
              focused={focusedId === win.id}
              isGrouped={isGrouped}
              isCloaked={isCloaked}
              isDraggingSource={dragWinId === win.id}
              isUipiExposed={isUipiExposed}
              noAnim={isResizingGroup && isGrouped}
              onFocus={(id) => {
                setFocusedId(id);
                setWindows((prev) => {
                  const topZ = Math.max(...prev.map((x) => x.zIndex)) + 1;
                  return prev.map((x) => (x.id === id ? { ...x, zIndex: topZ } : x));
                });
              }}
              onStartDragZone={(id) => {
                setLiveGroup(null);
                setDragWinId(id);
              }}
              scrollRef={(el) => {
                if (el) scrollRefs.current[win.id] = el;
              }}
              onSyncScroll={handleSyncScroll}
            />
          );
        })}

        {/* Surface 2A: LiveGroup Optical Perimeter, Vernier Gutter & Control Capsule */}
        <LiveGroupChrome
          liveGroup={liveGroup}
          windows={windows}
          stageRef={stageRef}
          syncPulse={syncPulse}
          onResizeSplit={handleResizeSplit}
          onToggleSyncScroll={() =>
            setLiveGroup((prev) => (prev ? { ...prev, syncScroll: !prev.syncScroll } : null))
          }
          onSwapMembers={handleSwapLiveGroup}
          onDissolve={handleDissolveLiveGroup}
          onSetResizing={setIsResizingGroup}
        />

        {/* Surface 2B: Drag-to-Zone Architectural Blueprint Overlay */}
        <DragZoneOverlay
          active={Boolean(dragWinId)}
          sourceWindow={windows.find((w) => w.id === dragWinId)}
          os={os}
          template={dragTemplate}
          gapPx={gapPx}
          onChangeTemplate={setDragTemplate}
          onDropZone={handleDropZone}
          onCancel={() => setDragWinId(null)}
        />

        {/* Surface 3B: Live In-Stage Peripheral Guard Pill */}
        <StageGuardPill
          os={os}
          stageActive={stageActive}
          onStageCount={stageWhitelist.length}
          cloakedWindows={cloakedWindows}
          excludeCapture={excludeCapture}
          interceptedLogs={interceptedLogs}
          onSimulatePopup={() => {
            const now = new Date();
            const ts = `${String(now.getHours()).padStart(2, "0")}:${String(now.getMinutes()).padStart(2, "0")}:${String(now.getSeconds()).padStart(2, "0")}`;
            setInterceptedLogs((prev) => [
              { time: ts, msg: "已静默拦截：企业微信「林总监发来内部底价消息」" },
              ...prev,
            ]);
          }}
          onRevealOne={handleRevealOneInStage}
          onExitStage={handleExitStage}
        />

        {/* Surface 1: Ephemeral Command & Overview HUD */}
        {hudOpen && (
          <CommandHud
            os={os}
            keys={keys}
            windows={windows}
            selectedIds={selectedIds}
            targetDisplayId={targetDisplayId}
            layoutKind={layoutKind}
            createLiveGroup={createLiveGroup}
            liveThumbnails={liveThumbnails}
            snapshots={snapshots}
            gapPx={gapPx}
            onToggleSelect={(id) =>
              setSelectedIds((prev) =>
                prev.includes(id) ? prev.filter((x) => x !== id) : [...prev, id]
              )
            }
            onMoveOrder={(idx, delta) => {
              setSelectedIds((prev) => {
                const next = [...prev];
                const swapIdx = idx + delta;
                if (swapIdx < 0 || swapIdx >= next.length) return prev;
                [next[idx], next[swapIdx]] = [next[swapIdx], next[idx]];
                return next;
              });
            }}
            onRotateOrder={() => {
              setSelectedIds((prev) => (prev.length >= 2 ? [...prev.slice(1), prev[0]] : prev));
            }}
            onSetTargetDisplay={setTargetDisplayId}
            onSetLayoutKind={setLayoutKind}
            onToggleLiveGroup={() => setCreateLiveGroup((v) => !v)}
            onCommitArrange={() => applyArrangement(selectedIds, layoutKind, createLiveGroup)}
            onQuickMru={handleQuickMru}
            onUndoLatest={() => {
              restoreSnapshot();
              setHudOpen(false);
            }}
            onOpenSettings={() => {
              setHudOpen(false);
              setSettingsOpen(true);
            }}
            onClose={() => setHudOpen(false)}
            onToggleLiveThumbnails={() => setLiveThumbnails((v) => !v)}
          />
        )}

        {/* Surface 3A: Stage Mode Pre-Flight Airlock */}
        {stagePreflightOpen && (
          <StagePreflightModal
            os={os}
            windows={windows}
            whitelistIds={stageWhitelist}
            uipiHandled={uipiHandled}
            excludeCapture={excludeCapture}
            onToggleWhitelist={(id) =>
              setStageWhitelist((prev) =>
                prev.includes(id) ? prev.filter((x) => x !== id) : [...prev, id]
              )
            }
            onMarkUipiHandled={() => setUipiHandled((v) => !v)}
            onToggleExcludeCapture={() => setExcludeCapture((v) => !v)}
            onEnterStage={handleEnterStage}
            onClose={() => setStagePreflightOpen(false)}
          />
        )}

        {/* Surface 4B: Flagship Two-Column Settings & Shortcuts Sheet */}
        <SettingsSheet
          open={settingsOpen}
          os={os}
          theme={theme}
          keys={keys}
          keyOverrides={currentOverrides}
          disabledKeys={disabledKeys}
          gapPx={gapPx}
          defaultLayout={layoutKind}
          autoLiveGroup={createLiveGroup}
          liveThumbnails={liveThumbnails}
          excludeCapture={excludeCapture}
          onSetOs={setOs}
          onSetTheme={setTheme}
          onUpdateHotkey={handleUpdateHotkey}
          onToggleHotkeyEnabled={handleToggleHotkeyEnabled}
          onResetAllHotkeys={handleResetAllHotkeys}
          onSetGapPx={setGapPx}
          onSetDefaultLayout={setLayoutKind}
          onToggleAutoLiveGroup={() => setCreateLiveGroup((v) => !v)}
          onToggleLiveThumbnails={() => setLiveThumbnails((v) => !v)}
          onToggleExcludeCapture={() => setExcludeCapture((v) => !v)}
          onClose={() => setSettingsOpen(false)}
        />

        {/* Trust Toast Feedback (Bottom-center, Non-blocking) */}
        {toast && (
          <div className="trust-toast" role="status" aria-live="polite">
            <span className="lg-cap-dot"></span>
            <span>{toast.message}</span>
            {toast.canUndo && snapshots.length > 0 && (
              <button type="button" className="toast-undo-btn" onClick={() => restoreSnapshot()}>
                撤回 ({keys.undo})
              </button>
            )}
          </div>
        )}
      </main>

      {/* Surface 4A: Menu Bar / System Tray Popover */}
      <TrayPopover
        open={trayOpen}
        os={os}
        keys={keys}
        snapshots={snapshots}
        liveGroup={liveGroup}
        stageActive={stageActive}
        liveThumbnails={liveThumbnails}
        onSummonHud={() => setHudOpen(true)}
        onQuickMru={handleQuickMru}
        onOpenStage={() => setStagePreflightOpen(true)}
        onStartDragDemo={() => switchSurface("drag")}
        onRestoreSnapshot={restoreSnapshot}
        onToggleLiveThumbnails={() => setLiveThumbnails((v) => !v)}
        onOpenSettings={() => setSettingsOpen(true)}
        onClose={() => setTrayOpen(false)}
      />

      {/* Windows 11 Bottom Taskbar */}
      {os === "windows" && (
        <footer className="win-taskbar">
          <div style={{ fontSize: "11px", color: "var(--ink-tertiary)" }} className="mono">
            2560×1440 · 150% DPI
          </div>
          <div className="win-taskbar-center">
            <span className="win-tb-icon active" title="Word">W</span>
            <span className="win-tb-icon" title="Excel">X</span>
            <span className="win-tb-icon" title="PowerPoint">P</span>
            <span className="win-tb-icon" title="企业微信">微</span>
          </div>
          <div className="win-tray-cluster">
            <button
              type="button"
              className={`win-tray-btn${trayOpen ? " active" : ""}`}
              onClick={() => setTrayOpen((v) => !v)}
              aria-label="打开 PaneSet 系统托盘面板"
            >
              <PaneSetMark size={14} accent={Boolean(liveGroup || stageActive)} />
              {(liveGroup || stageActive) && (
                <span className={`tray-status-dot${stageActive ? " stage" : ""}`}></span>
              )}
              <span>{stageActive ? "演示态" : liveGroup ? `活组·${liveGroup.memberIds.length}` : "PaneSet"}</span>
            </button>
            <div style={{ textAlign: "right", lineHeight: 1.2 }} className="mono">
              <div style={{ fontSize: "11px" }}>14:32</div>
              <div style={{ fontSize: "9.5px", color: "var(--ink-tertiary)" }}>2026/12/08</div>
            </div>
          </div>
        </footer>
      )}

      {/* Discreet Design Prototype Surface Switcher & Collapsible Tweaks */}
      <nav className="proto-dock" aria-label="设计原型界面切换器">
        <button
          type="button"
          className={`proto-dock-btn${hudOpen ? " active" : ""}`}
          onClick={() => switchSurface("hud")}
        >
          1 · 总览 HUD
        </button>
        <button
          type="button"
          className={`proto-dock-btn${Boolean(liveGroup) && !hudOpen && !stagePreflightOpen ? " active" : ""}`}
          onClick={() => switchSurface("livegroup")}
        >
          2 · 活组联控
        </button>
        <button
          type="button"
          className={`proto-dock-btn${Boolean(dragWinId) ? " active" : ""}`}
          onClick={() => switchSurface("drag")}
        >
          <IconMoveZones size={12} />
          <span>拖动投放</span>
        </button>
        <button
          type="button"
          className={`proto-dock-btn amber${stagePreflightOpen || stageActive ? " active" : ""}`}
          onClick={() => switchSurface("stage")}
        >
          <IconShield size={12} />
          <span>3 · 演示态</span>
        </button>
        <button
          type="button"
          className={`proto-dock-btn${trayOpen ? " active" : ""}`}
          onClick={() => switchSurface("tray")}
        >
          4 · 托盘
        </button>
        <button
          type="button"
          className={`proto-dock-btn${settingsOpen ? " active" : ""}`}
          onClick={() => switchSurface("settings")}
        >
          <IconSettings size={12} />
          <span>5 · 快捷键/设置</span>
        </button>

        <span className="proto-divider"></span>

        <button
          type="button"
          className={`proto-dock-btn${tweaksOpen ? " active" : ""}`}
          onClick={() => setTweaksOpen((v) => !v)}
        >
          <IconSliders size={12} />
          <span>Tweaks</span>
        </button>

        {tweaksOpen && (
          <div className="tweaks-flyout">
            <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
              <strong style={{ fontSize: "12px" }}>双端与主题实时切换</strong>
              <button type="button" className="order-act-btn" onClick={() => setTweaksOpen(false)}>
                <IconX size={12} />
              </button>
            </div>
            <div className="tweaks-row">
              <span>原生系统壳</span>
              <div className="hud-seg-ctrl">
                <button type="button" className={`hud-seg-btn${os === "macos" ? " active" : ""}`} onClick={() => setOs("macos")}>macOS</button>
                <button type="button" className={`hud-seg-btn${os === "windows" ? " active" : ""}`} onClick={() => setOs("windows")}>Win11</button>
              </div>
            </div>
            <div className="tweaks-row">
              <span>光学主题</span>
              <div className="hud-seg-ctrl">
                <button type="button" className={`hud-seg-btn${theme === "dark" ? " active" : ""}`} onClick={() => setTheme("dark")}>Obsidian</button>
                <button type="button" className={`hud-seg-btn${theme === "light" ? " active" : ""}`} onClick={() => setTheme("light")}>Alabaster</button>
              </div>
            </div>
            <div className="tweaks-row">
              <span>缩略图权限</span>
              <button
                type="button"
                role="switch"
                aria-checked={liveThumbnails}
                className={`opt-switch${liveThumbnails ? " on" : ""}`}
                onClick={() => setLiveThumbnails((v) => !v)}
              ></button>
            </div>
            <div className="tweaks-row">
              <span>排布间距</span>
              <div className="hud-seg-ctrl">
                {[0, 6, 12, 16].map((g) => (
                  <button key={g} type="button" className={`hud-seg-btn mono${gapPx === g ? " active" : ""}`} onClick={() => setGapPx(g)}>{g}</button>
                ))}
              </div>
            </div>
          </div>
        )}
      </nav>
    </div>
  );
}

const root = ReactDOM.createRoot(document.getElementById("root"));
root.render(<App />);
