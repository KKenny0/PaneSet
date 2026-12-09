const { useState, useRef, useEffect } = React;

/* ==========================================================================
   SURFACE 1 — Ephemeral Command & Overview HUD
   ========================================================================== */

function CommandHud({
  os,
  keys,
  windows,
  selectedIds,
  targetDisplayId,
  layoutKind,
  createLiveGroup,
  liveThumbnails,
  snapshots,
  gapPx,
  onToggleSelect,
  onMoveOrder,
  onRotateOrder,
  onSetTargetDisplay,
  onSetLayoutKind,
  onToggleLiveGroup,
  onCommitArrange,
  onQuickMru,
  onUndoLatest,
  onOpenSettings,
  onClose,
  onToggleLiveThumbnails,
}) {
  const [query, setQuery] = useState("");
  const [scope, setScope] = useState("all"); // 'all' | 'current'
  const [showMinimized, setShowMinimized] = useState(false);
  const [uipiNotice, setUipiNotice] = useState(null);
  const [focusedIdx, setFocusedIdx] = useState(0);
  const searchRef = useRef(null);

  useEffect(() => {
    if (searchRef.current) searchRef.current.focus();
  }, []);

  const filtered = windows.filter((w) => {
    if (scope === "current" && w.displayId !== targetDisplayId) return false;
    if (!query.trim()) return true;
    const q = query.trim().toLowerCase();
    const title = getWindowDisplayTitle(w, os).toLowerCase();
    const app = getWindowAppName(w, os).toLowerCase();
    return title.includes(q) || app.includes(q);
  });

  useEffect(() => {
    setFocusedIdx((prev) => Math.min(prev, Math.max(0, filtered.length - 1)));
  }, [filtered.length]);

  const handleCardClick = (win) => {
    if (os === "windows" && win.elevated) {
      setUipiNotice(
        `「${getWindowDisplayTitle(win, os)}」以管理员权限运行（Windows UIPI 边界），普通权限下无法被排布或静默隐匿。`
      );
      return;
    }
    setUipiNotice(null);
    onToggleSelect(win.id);
  };

  const handleKeyDown = (e) => {
    // IME-safe Enter check (Modern Web Guidance: isComposing || keyCode === 229)
    if (e.key === "Enter") {
      if (e.isComposing || e.keyCode === 229) return;
      e.preventDefault();
      if (e.metaKey || e.ctrlKey) {
        onQuickMru(2);
      } else if (selectedIds.length >= 2) {
        onCommitArrange();
      }
      return;
    }
    if (e.key === "Escape") {
      e.preventDefault();
      onClose();
      return;
    }
    if ((e.altKey || e.metaKey) && e.key === "1") {
      e.preventDefault();
      onSetLayoutKind("columns");
      return;
    }
    if ((e.altKey || e.metaKey) && e.key === "2") {
      e.preventDefault();
      onSetLayoutKind("main-and-others");
      return;
    }
    if ((e.altKey || e.metaKey) && e.key === "3") {
      e.preventDefault();
      onSetLayoutKind("grid");
      return;
    }
    if ((e.altKey || e.metaKey) && e.key.toLowerCase() === "s") {
      e.preventDefault();
      onRotateOrder();
      return;
    }
    if (e.key === "ArrowRight") {
      e.preventDefault();
      setFocusedIdx((i) => Math.min(filtered.length - 1, i + 1));
    } else if (e.key === "ArrowLeft") {
      e.preventDefault();
      setFocusedIdx((i) => Math.max(0, i - 1));
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      setFocusedIdx((i) => Math.min(filtered.length - 1, i + 3));
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      setFocusedIdx((i) => Math.max(0, i - 3));
    } else if (e.key === " " && document.activeElement !== searchRef.current) {
      e.preventDefault();
      const target = filtered[focusedIdx];
      if (target) handleCardClick(target);
    }
  };

  const selectedWindows = selectedIds
    .map((id) => windows.find((w) => w.id === id))
    .filter(Boolean);

  const previewRects = computeArrangementRects(
    Math.max(selectedWindows.length, 0),
    layoutKind,
    gapPx,
    0.5
  );
  const latestSnap = snapshots[0] || null;

  return (
    <div
      className="hud-backdrop"
      data-screen-label="01-Command-Overview-HUD"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
      onKeyDown={handleKeyDown}
    >
      <div className="command-hud" role="dialog" aria-modal="true" aria-label="PaneSet 窗口总览与排布指令台">
        {/* Top Command Strip */}
        <div className="hud-topbar">
          <div className="hud-brand-mark">
            <PaneSetMark size={19} accent={true} />
            <span style={{ fontWeight: 600, fontSize: "13px", letterSpacing: "-0.015em" }}>PaneSet</span>
          </div>

          <div className="hud-search-wrap">
            <IconSearch size={15} />
            <label htmlFor="hud-search" className="visually-hidden">搜索窗口或应用</label>
            <input
              id="hud-search"
              ref={searchRef}
              className="hud-search-input"
              type="text"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="搜索应用或文档标题，选择 2 扇以上窗口即刻对照…"
              autoComplete="off"
            />
            {query && (
              <button type="button" className="order-act-btn" onClick={() => setQuery("")} aria-label="清除搜索">
                <IconX size={12} />
              </button>
            )}
          </div>

          <div className="hud-mru-strip">
            <button
              type="button"
              className="mru-chip"
              onClick={() => onQuickMru(2)}
              title="MRU 零选窗直达：立即将最近活跃的 2 扇窗口并排建立活组"
            >
              <IconZap size={12} />
              <span>最近 2 窗</span>
              <span className="kbd">{os === "macos" ? "⌘↵" : "Ctrl+↵"}</span>
            </button>
            <button
              type="button"
              className="mru-chip"
              onClick={() => onQuickMru(3)}
              title="立即将最近活跃的 3 扇窗口三栏排布"
            >
              <span>最近 3 窗</span>
            </button>
          </div>

          <div className="hud-seg-ctrl" role="tablist" aria-label="窗口来源范围">
            <button
              type="button"
              role="tab"
              aria-selected={scope === "all"}
              className={`hud-seg-btn${scope === "all" ? " active" : ""}`}
              onClick={() => setScope("all")}
            >
              全部屏幕
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={scope === "current"}
              className={`hud-seg-btn${scope === "current" ? " active" : ""}`}
              onClick={() => setScope("current")}
            >
              仅目标屏
            </button>
          </div>

          <button
            type="button"
            className="hud-icon-btn"
            onClick={onOpenSettings}
            title={`快捷键与偏好设置 (${keys.settings})`}
            aria-label="打开快捷键与偏好设置"
          >
            <IconSettings size={14} />
          </button>
        </div>

        {/* Main Split Body */}
        <div className="hud-body">
          {/* Left: Unified Overview Grid */}
          <div className="hud-grid-pane">
            <div className="hud-grid-meta">
              <span>
                候选窗口 <strong style={{ color: "var(--ink-primary)" }}>{filtered.length}</strong> 扇 · 按选择顺序编号
              </span>
              <button
                type="button"
                onClick={onToggleLiveThumbnails}
                style={{
                  display: "inline-flex",
                  alignItems: "center",
                  gap: "5px",
                  fontSize: "11px",
                  color: liveThumbnails ? "var(--ink-secondary)" : "var(--amber)",
                }}
                title="切换模拟：有/无屏幕录制权限时的预览卡片形态"
              >
                {liveThumbnails ? <IconEye size={12} /> : <IconEyeOff size={12} />}
                <span>
                  {liveThumbnails
                    ? os === "macos"
                      ? "实时缩略图 (ScreenCaptureKit)"
                      : "实时缩略图 (DWM)"
                    : "无录屏权限 · 降级元数据卡片"}
                </span>
              </button>
            </div>

            <div className="hud-cards-scroll scroller">
              {uipiNotice && (
                <div
                  style={{
                    marginBottom: "10px",
                    padding: "8px 11px",
                    borderRadius: "var(--radius-ctrl)",
                    background: "var(--amber-soft)",
                    border: "1px solid var(--amber-ring)",
                    fontSize: "11.5px",
                    color: "var(--amber)",
                    display: "flex",
                    alignItems: "center",
                    justifyContent: "space-between",
                    gap: "10px",
                  }}
                >
                  <span style={{ display: "inline-flex", alignItems: "center", gap: "7px" }}>
                    <IconAlert size={14} />
                    {uipiNotice}
                  </span>
                  <button type="button" onClick={() => setUipiNotice(null)} aria-label="关闭提示">
                    <IconX size={12} />
                  </button>
                </div>
              )}

              <div className="hud-card-grid">
                {filtered.map((win, idx) => {
                  const selIndex = selectedIds.indexOf(win.id);
                  const isSelected = selIndex !== -1;
                  const isUipi = os === "windows" && win.elevated;
                  const title = getWindowDisplayTitle(win, os);
                  const appName = getWindowAppName(win, os);
                  return (
                    <button
                      key={win.id}
                      type="button"
                      className={[
                        "win-card",
                        isSelected ? "selected" : "",
                        isUipi ? "uipi-blocked" : "",
                        idx === focusedIdx ? "focused-kbd" : "",
                      ].filter(Boolean).join(" ")}
                      onClick={() => handleCardClick(win)}
                      onMouseEnter={() => setFocusedIdx(idx)}
                    >
                      <div className="win-card-preview">
                        <div className="win-card-preview-bar">
                          <div style={{ display: "inline-flex", alignItems: "center", gap: "5px", minWidth: 0 }}>
                            {isUipi ? (
                              <span className="win-card-state-tag amber">
                                <IconLock size={9} /> UIPI 提权
                              </span>
                            ) : win.frontmost ? (
                              <span className="win-card-state-tag front">前台</span>
                            ) : win.displayId !== targetDisplayId ? (
                              <span className="win-card-state-tag">副屏 D{win.displayId}</span>
                            ) : win.occluded ? (
                              <span className="win-card-state-tag">被遮挡</span>
                            ) : (
                              <span style={{ fontSize: "9.5px", color: "var(--ink-tertiary)", fontWeight: 500 }}>{appName}</span>
                            )}
                          </div>
                          <span className="win-card-order">
                            {isSelected ? selIndex + 1 : isUipi ? "—" : "+"}
                          </span>
                        </div>
                        <WindowCardPreview win={win} os={os} liveThumbnails={liveThumbnails} />
                      </div>

                      <div className="win-card-footer">
                        <div className="win-card-title">{title}</div>
                        <div className="win-card-sub">
                          <span>{appName}</span>
                          <span>·</span>
                          <span>D{win.displayId}</span>
                          {win.sensitive && (
                            <span style={{ color: "var(--amber)", fontWeight: 500 }}>· 敏感</span>
                          )}
                        </div>
                      </div>
                    </button>
                  );
                })}
              </div>

              {/* Honest Minimized Windows Disclosure (Fixes v0.3 R6) */}
              <div className="minimized-disclosure">
                <button
                  type="button"
                  className="minimized-trigger"
                  onClick={() => setShowMinimized((v) => !v)}
                >
                  <span>另有 {MINIMIZED_WINDOWS.length} 扇最小化窗口未参与默认排布</span>
                  <IconChevron size={13} dir={showMinimized ? "up" : "down"} />
                </button>
                {showMinimized && (
                  <div className="minimized-list">
                    {MINIMIZED_WINDOWS.map((m) => (
                      <span key={m.id} className="minimized-pill">
                        <strong style={{ color: "var(--ink-primary)", fontWeight: 500 }}>{m.appName}</strong>
                        <span>{m.title}</span>
                        <span className="mono" style={{ opacity: 0.65 }}>D{m.displayId}</span>
                      </span>
                    ))}
                  </div>
                )}
              </div>
            </div>
          </div>

          {/* Right: Spatial Inspector & Pinned Commit Rail */}
          <div className="hud-inspector">
            <div className="hud-inspector-scroll scroller">
              {/* Spatial Display Mini-Map */}
              <div className="insp-section">
                <div className="insp-label">
                  <span>目标显示器</span>
                  <span className="mono" style={{ fontWeight: 400 }}>跨屏集中排布</span>
                </div>
                <div className="display-map">
                  {DISPLAYS.map((d) => {
                    const active = d.id === targetDisplayId;
                    return (
                      <button
                        key={d.id}
                        type="button"
                        className={`display-tile${active ? " active" : ""}`}
                        onClick={() => onSetTargetDisplay(d.id)}
                      >
                        <div className="display-tile-name">
                          <span>{d.isPrimary ? "主屏 D1" : "副屏 D2"}</span>
                          {active && <span className="lg-cap-dot"></span>}
                        </div>
                        <div className="display-tile-res">{d.res} · {d.scale}</div>
                      </button>
                    );
                  })}
                </div>
              </div>

              {/* Layout Geometry Picker */}
              <div className="insp-section">
                <div className="insp-label">
                  <span>排布几何</span>
                  <span className="mono" style={{ fontWeight: 400 }}>{keys.cols}–3</span>
                </div>
                <div className="layout-picker-grid">
                  {[
                    { id: "automatic", label: "自动" },
                    { id: "columns", label: "等宽" },
                    { id: "main-and-others", label: "主辅" },
                    { id: "grid", label: "网格" },
                  ].map((opt) => (
                    <button
                      key={opt.id}
                      type="button"
                      className={`layout-opt-btn${layoutKind === opt.id ? " active" : ""}`}
                      onClick={() => onSetLayoutKind(opt.id)}
                    >
                      <LayoutGlyph kind={opt.id} />
                      <span>{opt.label}</span>
                    </button>
                  ))}
                </div>
              </div>

              {/* Live Proportional Blueprint Preview */}
              <div className="insp-section">
                <div className="insp-label">
                  <span>实时排布预览</span>
                  <button
                    type="button"
                    onClick={onRotateOrder}
                    disabled={selectedWindows.length < 2}
                    style={{
                      display: "inline-flex",
                      alignItems: "center",
                      gap: "4px",
                      fontSize: "10.5px",
                      color: selectedWindows.length >= 2 ? "var(--jade)" : "var(--ink-tertiary)",
                    }}
                  >
                    <IconSwap size={11} />
                    <span>轮换 ({keys.swap})</span>
                  </button>
                </div>
                <div className="layout-preview-box">
                  {selectedWindows.length === 0 ? (
                    <div style={{ height: "100%", display: "flex", alignItems: "center", justifyContent: "center", fontSize: "11px", color: "var(--ink-tertiary)" }}>
                      在左侧勾选至少 2 扇窗口
                    </div>
                  ) : (
                    <div className="layout-preview-inner">
                      {previewRects.map((rect, idx) => {
                        const w = selectedWindows[idx];
                        return (
                          <div
                            key={w.id}
                            className="preview-slot"
                            style={{
                              left: `${rect.x}%`,
                              top: `${rect.y}%`,
                              width: `${rect.w}%`,
                              height: `${rect.h}%`,
                            }}
                          >
                            <span className="preview-slot-num">{idx + 1}</span>
                            <span className="preview-slot-name">{getWindowDisplayTitle(w, os)}</span>
                          </div>
                        );
                      })}
                    </div>
                  )}
                </div>
              </div>

              {/* Ordered Queue */}
              {selectedWindows.length > 0 && (
                <div className="insp-section">
                  <div className="insp-label">
                    <span>已选序列 ({selectedWindows.length})</span>
                    <span style={{ fontWeight: 400 }}>1 号为主位</span>
                  </div>
                  <div className="order-queue">
                    {selectedWindows.map((w, idx) => (
                      <div key={w.id} className="order-row">
                        <span className="order-num">{idx + 1}</span>
                        <span className="order-title">{getWindowDisplayTitle(w, os)}</span>
                        <button
                          type="button"
                          className="order-act-btn"
                          disabled={idx === 0}
                          onClick={() => onMoveOrder(idx, -1)}
                          aria-label="前移"
                        >
                          <IconChevron size={11} dir="up" />
                        </button>
                        <button
                          type="button"
                          className="order-act-btn"
                          disabled={idx === selectedWindows.length - 1}
                          onClick={() => onMoveOrder(idx, 1)}
                          aria-label="后移"
                        >
                          <IconChevron size={11} dir="down" />
                        </button>
                        <button
                          type="button"
                          className="order-act-btn"
                          onClick={() => onToggleSelect(w.id)}
                          aria-label="移出已选"
                        >
                          <IconX size={11} />
                        </button>
                      </div>
                    ))}
                  </div>
                </div>
              )}
            </div>

            {/* Always-Visible Pinned Bottom Commit Region */}
            <div className="hud-inspector-commit">
              <div className="lg-toggle-row">
                <div className="lg-toggle-copy">
                  <span className="lg-toggle-title">排布后建为活组 (LiveGroup)</span>
                  <span className="lg-toggle-desc">启用公共中缝联动缩放与同步滚动</span>
                </div>
                <button
                  type="button"
                  role="switch"
                  aria-checked={createLiveGroup}
                  className={`opt-switch${createLiveGroup ? " on" : ""}`}
                  onClick={onToggleLiveGroup}
                ></button>
              </div>

              <button
                type="button"
                className="btn-primary"
                disabled={selectedWindows.length < 2}
                onClick={onCommitArrange}
              >
                <span>
                  {selectedWindows.length >= 2
                    ? `排布 ${selectedWindows.length} 扇窗口${createLiveGroup ? " · 启用活组" : ""}`
                    : "请至少选择 2 扇窗口"}
                </span>
                <span className="kbd" style={{ background: "rgba(0,0,0,0.18)", color: "inherit", borderColor: "transparent" }}>↵</span>
              </button>
            </div>
          </div>
        </div>

        {/* Bottom Trust Chain Footer (SnapshotStack Always Visible) */}
        <div className="hud-footer">
          <button
            type="button"
            className="undo-trust-pill"
            disabled={!latestSnap}
            onClick={onUndoLatest}
            title="持久化快照栈：排布前自动存档，支持多步回退"
          >
            <IconUndo size={13} />
            <span>
              {latestSnap
                ? `快照栈 (${snapshots.length}) · 撤回「${latestSnap.label}」`
                : "快照栈为空 · 排布前自动记录退路"}
            </span>
            <span className="kbd">{keys.undo}</span>
          </button>

          <div className="hud-hints">
            <span className="hud-hint-item"><span className="kbd">↑↓←→</span> 移动</span>
            <span className="hud-hint-item"><span className="kbd">Space</span> 勾选</span>
            <span className="hud-hint-item"><span className="kbd">Esc</span> 收起</span>
          </div>
        </div>
      </div>
    </div>
  );
}

/* ==========================================================================
   SURFACE 2A — LiveGroup Optical Perimeter, Vernier Gutter & Control Capsule
   ========================================================================== */

function LiveGroupChrome({
  liveGroup,
  windows,
  stageRef,
  syncPulse,
  onResizeSplit,
  onToggleSyncScroll,
  onSwapMembers,
  onDissolve,
  onSetResizing,
}) {
  const [dragging, setDragging] = useState(false);
  const [detentLabel, setDetentLabel] = useState(null);

  if (!liveGroup || liveGroup.memberIds.length < 2) return null;

  const members = liveGroup.memberIds
    .map((id) => windows.find((w) => w.id === id))
    .filter(Boolean);
  if (members.length < 2) return null;

  const minX = Math.min(...members.map((m) => m.bounds.x));
  const minY = Math.min(...members.map((m) => m.bounds.y));
  const maxR = Math.max(...members.map((m) => m.bounds.x + m.bounds.w));
  const maxB = Math.max(...members.map((m) => m.bounds.y + m.bounds.h));

  // Shared gutter between pane 1 and pane 2 (works for 2-column or main-and-others)
  const w1 = members[0];
  const w2 = members[1];
  const hasVerticalGutter = Math.abs(w1.bounds.y - w2.bounds.y) < 3 && w2.bounds.x > w1.bounds.x;
  const gutterX = hasVerticalGutter ? (w1.bounds.x + w1.bounds.w + w2.bounds.x) / 2 : (minX + maxR) / 2;

  const handlePointerDown = (e) => {
    if (!hasVerticalGutter || !stageRef.current) return;
    e.preventDefault();
    e.currentTarget.setPointerCapture(e.pointerId);
    setDragging(true);
    onSetResizing(true);
  };

  const handlePointerMove = (e) => {
    if (!dragging || !stageRef.current) return;
    const rect = stageRef.current.getBoundingClientRect();
    const rawPct = ((e.clientX - rect.left) / rect.width) * 100;
    const relRatio = (rawPct - minX) / (maxR - minX);
    let clamped = Math.min(0.75, Math.max(0.25, relRatio));

    // Magnetic soft detents at 33%, 50%, 67%
    let snap = null;
    if (Math.abs(clamped - 0.5) < 0.018) {
      clamped = 0.5;
      snap = "50 : 50 居中";
    } else if (Math.abs(clamped - 0.333) < 0.016) {
      clamped = 0.333;
      snap = "1 : 2 辅主";
    } else if (Math.abs(clamped - 0.667) < 0.016) {
      clamped = 0.667;
      snap = "2 : 1 主辅";
    }
    setDetentLabel(snap);
    onResizeSplit(clamped);
  };

  const handlePointerUp = (e) => {
    if (!dragging) return;
    setDragging(false);
    setDetentLabel(null);
    onSetResizing(false);
    try {
      e.currentTarget.releasePointerCapture(e.pointerId);
    } catch (_) {}
  };

  const pctLeft = Math.round(liveGroup.splitRatio * 100);
  const pctRight = 100 - pctLeft;
  const pxLeft = Math.round(2536 * liveGroup.splitRatio);
  const pxRight = 2536 - pxLeft;

  return (
    <div data-screen-label="02-LiveGroup-Spatial-Chrome">
      {/* Subtle Optical Perimeter Frame */}
      <div
        className={`livegroup-frame${dragging ? " resizing" : ""}`}
        style={{
          left: `calc(${minX}% - 4px)`,
          top: `calc(${minY}% - 4px)`,
          width: `calc(${maxR - minX}% + 8px)`,
          height: `calc(${maxB - minY}% + 8px)`,
        }}
      >
        <span className="lg-tick tl"></span>
        <span className="lg-tick tr"></span>
        <span className="lg-tick bl"></span>
        <span className="lg-tick br"></span>
      </div>

      {/* Shared Draggable Vernier Gutter Spine */}
      {hasVerticalGutter && (
        <div
          className={`livegroup-gutter-hit${dragging ? " dragging" : ""}${syncPulse ? " sync-pulse" : ""}`}
          style={{
            left: `${gutterX}%`,
            top: `${minY}%`,
            height: `${maxB - minY}%`,
          }}
          onPointerDown={handlePointerDown}
          onPointerMove={handlePointerMove}
          onPointerUp={handlePointerUp}
          onPointerCancel={handlePointerUp}
          title="左右拖动公共中缝，双窗联动等比缩放（支持 33% / 50% / 67% 磁吸刻度）"
        >
          <div className="livegroup-gutter-spine"></div>
          {(dragging || syncPulse) && (
            <div className="gutter-ratio-badge">
              {dragging ? (
                <>
                  <span>{pctLeft} : {pctRight}</span>
                  <span style={{ opacity: 0.55 }}>{pxLeft} | {pxRight} px</span>
                  {detentLabel && <span className="gutter-detent-tag">{detentLabel}</span>}
                </>
              ) : (
                <>
                  <IconLink size={11} />
                  <span>同步滚动中</span>
                </>
              )}
            </div>
          )}
        </div>
      )}

      {/* Floating Compact LiveGroup Control Capsule — Cleanly above window titlebars */}
      <div
        className="livegroup-capsule"
        style={{
          left: `${gutterX}%`,
          top: `calc(${minY}% - 38px)`,
        }}
      >
        <div className="lg-cap-brand">
          <span className="lg-cap-dot"></span>
          <span>活组 · {members.length} 窗</span>
        </div>

        <button
          type="button"
          className={`lg-cap-btn${liveGroup.syncScroll ? " active" : ""}`}
          onClick={onToggleSyncScroll}
          title="锁定后滚动任一合同窗口，另一扇同步滚动对照"
        >
          <IconLink size={12} />
          <span>同步滚动{liveGroup.syncScroll ? " · 已锁" : ""}</span>
        </button>

        <button
          type="button"
          className="lg-cap-btn"
          onClick={onSwapMembers}
          title="互换活组成员位置"
        >
          <IconSwap size={12} />
          <span>互换</span>
        </button>

        <button
          type="button"
          className="lg-cap-btn danger"
          onClick={onDissolve}
          title="一键解散活组并恢复排布前窗口原位"
        >
          <IconX size={12} />
          <span>解散复原</span>
        </button>
      </div>
    </div>
  );
}

/* ==========================================================================
   SURFACE 2B — Drag-to-Zone Architectural Blueprint Overlay
   ========================================================================== */

function DragZoneOverlay({
  active,
  sourceWindow,
  os,
  template,
  gapPx,
  onChangeTemplate,
  onDropZone,
  onCancel,
}) {
  const [hoveredZone, setHoveredZone] = useState(0);
  if (!active || !sourceWindow) return null;

  const zones = computeDragZones(template, gapPx);

  return (
    <div
      className="drag-overlay interactive"
      data-screen-label="02B-Drag-To-Zone-Overlay"
      onMouseMove={(e) => {
        const rect = e.currentTarget.getBoundingClientRect();
        const px = ((e.clientX - rect.left) / rect.width) * 100;
        const py = ((e.clientY - rect.top) / rect.height) * 100;
        const hit = zones.findIndex(
          (z) => px >= z.x && px <= z.x + z.w && py >= z.y && py <= z.y + z.h
        );
        if (hit !== -1) setHoveredZone(hit);
      }}
      onClick={(e) => {
        if (e.target.closest(".drag-template-dock") || e.target.closest(".drag-hint-pill")) return;
        if (hoveredZone !== -1 && zones[hoveredZone]) {
          onDropZone(sourceWindow.id, zones[hoveredZone]);
        }
      }}
    >
      {/* Blueprint Drop Zones */}
      {zones.map((z, idx) => {
        const isHit = idx === hoveredZone;
        return (
          <div
            key={idx}
            className={`drag-zone-rect${isHit ? " hovered" : ""}`}
            style={{
              left: `${z.x}%`,
              top: `${z.y}%`,
              width: `${z.w}%`,
              height: `${z.h}%`,
            }}
          >
            {isHit && (
              <>
                <span className="lg-tick tl"></span>
                <span className="lg-tick tr"></span>
                <span className="lg-tick bl"></span>
                <span className="lg-tick br"></span>
                <span className="drag-zone-label">{z.name}</span>
                <span className="drag-zone-dims">{z.px}</span>
              </>
            )}
          </div>
        );
      })}

      {/* Top Template Switch Micro-Dock */}
      <div className="drag-template-dock" role="toolbar" aria-label="投放模板切换">
        {DRAG_TEMPLATES.map((tpl) => {
          const isCur = tpl.id === template;
          return (
            <button
              key={tpl.id}
              type="button"
              className={`drag-tpl-chip${isCur ? " active" : ""}`}
              onMouseEnter={() => onChangeTemplate(tpl.id)}
              onClick={() => onChangeTemplate(tpl.id)}
              title={tpl.label}
              style={{ color: isCur ? "var(--jade)" : "var(--ink-secondary)" }}
            >
              <DragTemplateMini template={tpl.id} />
            </button>
          );
        })}
      </div>

      {/* Bottom Calm Guidance Pill */}
      <div className="drag-hint-pill">
        <span>
          正在投放 <strong style={{ color: "var(--ink-primary)" }}>{getWindowDisplayTitle(sourceWindow, os)}</strong> · 点击高亮分区落位（划过顶部缩略图切换模板）
        </span>
        <button type="button" className="btn-ghost" style={{ height: "24px", fontSize: "11px" }} onClick={onCancel}>
          取消 · Esc
        </button>
      </div>
    </div>
  );
}

/* ==========================================================================
   SURFACE 3 — Stage Mode (演示态) Pre-Flight Airlock & Live Peripheral Guard
   ========================================================================== */

function StagePreflightModal({
  os,
  windows,
  whitelistIds,
  uipiHandled,
  excludeCapture,
  onToggleWhitelist,
  onMarkUipiHandled,
  onToggleExcludeCapture,
  onEnterStage,
  onClose,
}) {
  const onStageList = windows.filter((w) => whitelistIds.includes(w.id));
  const cloakList = windows.filter((w) => !whitelistIds.includes(w.id) && !(os === "windows" && w.elevated));
  const uipiWin = os === "windows" ? windows.find((w) => w.elevated) : null;

  return (
    <div
      className="hud-backdrop"
      data-screen-label="03-Stage-PreFlight-Airlock"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="stage-sheet" role="dialog" aria-modal="true" aria-label="演示态安全核验">
        <div className="stage-sheet-header">
          <div className="stage-title-group">
            <div className="stage-amber-badge">
              <IconShield size={18} />
            </div>
            <div>
              <div className="stage-heading">演示态 · 登台前安全核验 (Stage Check)</div>
              <div className="stage-subheading">
                仅放行白名单窗口排布上台，其余窗口瞬时隐匿并拦截新弹窗，退出时整组复原
              </div>
            </div>
          </div>

          <div className="watchdog-pill">
            <span className="lg-cap-dot"></span>
            <span>Watchdog Armed · 100ms 复原</span>
          </div>
        </div>

        <div className="stage-airlock-body scroller">
          {/* Honest OS Boundary Disclosure */}
          {uipiWin ? (
            <div className={`boundary-banner${uipiHandled ? " resolved" : ""}`}>
              <div style={{ display: "flex", alignItems: "flex-start", gap: "10px" }}>
                <div style={{ color: uipiHandled ? "var(--jade)" : "var(--crimson)", marginTop: "2px" }}>
                  {uipiHandled ? <IconCheck size={16} /> : <IconAlert size={16} />}
                </div>
                <div>
                  <div style={{ fontSize: "12px", fontWeight: 600, color: uipiHandled ? "var(--jade)" : "var(--crimson)" }}>
                    {uipiHandled
                      ? "已确认手动处理 Windows 提权窗口 (UIPI)"
                      : `检测到 1 扇 Windows 提权窗口：${uipiWin.title}`}
                  </div>
                  <div style={{ fontSize: "11px", color: "var(--ink-secondary)", marginTop: "2px" }}>
                    {uipiHandled
                      ? "演示屏已无未受管提权窗口，其余 5 扇普通窗口将通过 WCA_CLOAK 零重绘隐匿。"
                      : "受 Windows UIPI 隔离限制，普通权限守护进程无法静默隐匿管理员窗口。共享屏幕前请手动将其移至副屏或关闭。"}
                  </div>
                </div>
              </div>
              <button
                type="button"
                className="btn-ghost"
                onClick={onMarkUipiHandled}
                style={{ flexShrink: 0, borderColor: uipiHandled ? "var(--jade-ring)" : "var(--crimson-ring)" }}
              >
                {uipiHandled ? "撤销确认" : "模拟：已移出共享屏"}
              </button>
            </div>
          ) : (
            <div className="boundary-banner info">
              <div style={{ display: "flex", alignItems: "center", gap: "10px" }}>
                <IconShield size={15} />
                <div style={{ fontSize: "11.5px", color: "var(--ink-primary)" }}>
                  <strong>macOS 单 Space 零动画隔离就绪</strong> · 采用 App 隐藏 + 主屏底角 1px 停泊（免关闭 SIP，已记录精确复原坐标）
                </div>
              </div>
              <span className="mono" style={{ fontSize: "10.5px", color: "var(--amber)" }}>AX Trusted ✓</span>
            </div>
          )}

          {/* Two-Column Airlock Selector */}
          <div className="stage-columns">
            {/* Column 1: Whitelisted On Stage */}
            <div className="airlock-col">
              <div className="airlock-col-head">
                <span style={{ color: "var(--amber)" }}>放行上台 · 白名单 ({onStageList.length})</span>
                <span style={{ fontSize: "10.5px", color: "var(--ink-tertiary)", fontWeight: 400 }}>观众可见</span>
              </div>
              {onStageList.length === 0 ? (
                <div style={{ padding: "18px 8px", textAlign: "center", fontSize: "11.5px", color: "var(--ink-tertiary)" }}>
                  点击右侧窗口加入演示白名单
                </div>
              ) : (
                onStageList.map((w) => (
                  <button
                    key={w.id}
                    type="button"
                    className="airlock-win-row whitelisted"
                    onClick={() => onToggleWhitelist(w.id)}
                  >
                    <div style={{ minWidth: 0 }}>
                      <div style={{ fontSize: "12px", fontWeight: 600, color: "var(--ink-primary)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                        {getWindowDisplayTitle(w, os)}
                      </div>
                      <div style={{ fontSize: "10.5px", color: "var(--ink-secondary)" }}>
                        {getWindowAppName(w, os)} · 上台自动等宽排布
                      </div>
                    </div>
                    <span className="sim-win-badge stage-ok">上台 ✓</span>
                  </button>
                ))
              )}
            </div>

            {/* Column 2: Cloaked / Parked */}
            <div className="airlock-col">
              <div className="airlock-col-head">
                <span style={{ color: "var(--ink-secondary)" }}>
                  瞬时隐匿队列 ({cloakList.length})
                </span>
                <span className="mono" style={{ fontSize: "10px", color: "var(--ink-tertiary)", fontWeight: 400 }}>
                  {os === "windows" ? "WCA_CLOAK" : "Corner Park"}
                </span>
              </div>
              {cloakList.map((w) => (
                <button
                  key={w.id}
                  type="button"
                  className="airlock-win-row"
                  onClick={() => onToggleWhitelist(w.id)}
                >
                  <div style={{ minWidth: 0 }}>
                    <div style={{ fontSize: "12px", fontWeight: 500, color: "var(--ink-primary)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                      {getWindowDisplayTitle(w, os)}
                    </div>
                    <div style={{ fontSize: "10.5px", color: "var(--ink-tertiary)" }}>
                      {getWindowAppName(w, os)} · D{w.displayId}
                    </div>
                  </div>
                  <div style={{ display: "flex", alignItems: "center", gap: "5px", flexShrink: 0 }}>
                    {w.sensitive && <span className="sim-win-badge sensitive">敏感 · 建议隐匿</span>}
                    <span style={{ fontSize: "10.5px", color: "var(--ink-tertiary)" }}>将隐匿</span>
                  </div>
                </button>
              ))}
            </div>
          </div>
        </div>

        {/* Footer Commit */}
        <div className="stage-sheet-footer">
          <div style={{ display: "flex", alignItems: "center", gap: "10px" }}>
            <button
              type="button"
              role="switch"
              aria-checked={excludeCapture}
              className={`opt-switch amber${excludeCapture ? " on" : ""}`}
              onClick={onToggleExcludeCapture}
            ></button>
            <div>
              <div style={{ fontSize: "11.5px", fontWeight: 500 }}>演示状态条对共享画面不可见</div>
              <div className="mono" style={{ fontSize: "10px", color: "var(--ink-tertiary)" }}>
                {os === "macos" ? "NSWindow.sharingType = .none" : "SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)"}
              </div>
            </div>
          </div>

          <div style={{ display: "flex", alignItems: "center", gap: "8px" }}>
            <button type="button" className="btn-ghost" onClick={onClose}>取消</button>
            <button
              type="button"
              className="btn-primary amber"
              style={{ width: "auto", padding: "0 18px" }}
              disabled={onStageList.length === 0}
              onClick={onEnterStage}
            >
              <IconShield size={14} />
              <span>进入演示态 · 放行 {onStageList.length} 窗</span>
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}

function StageGuardPill({
  os,
  stageActive,
  onStageCount,
  cloakedWindows,
  excludeCapture,
  interceptedLogs,
  onSimulatePopup,
  onRevealOne,
  onExitStage,
}) {
  const [expanded, setExpanded] = useState(false);

  if (!stageActive) return null;

  return (
    <div className="stage-guard-wrap" data-screen-label="03B-Stage-Peripheral-Guard">
      <div className="stage-guard-pill">
        <span className="tally-dot"></span>
        <span style={{ fontWeight: 600 }}>演示态</span>
        <span style={{ opacity: 0.45 }}>|</span>
        <span className="mono" style={{ fontSize: "11px" }}>
          {onStageCount} 窗上台 · {cloakedWindows.length} 窗隐匿
        </span>
        {excludeCapture && (
          <span style={{ fontSize: "10px", color: "var(--amber)", background: "rgba(232,168,72,0.16)", padding: "1px 6px", borderRadius: "99px" }}>
            截屏不可见
          </span>
        )}
        {interceptedLogs.length > 0 && (
          <span style={{ fontSize: "10px", color: "var(--crimson)", background: "rgba(232,93,93,0.2)", padding: "1px 6px", borderRadius: "99px" }}>
            已拦截 {interceptedLogs.length}
          </span>
        )}
        <button
          type="button"
          onClick={() => setExpanded((v) => !v)}
          style={{
            height: "20px",
            padding: "0 7px",
            borderRadius: "99px",
            background: "rgba(255,255,255,0.09)",
            color: "#f3f4f6",
            fontSize: "10.5px",
          }}
        >
          {expanded ? "收起" : "控制"}
        </button>
        <button
          type="button"
          onClick={onExitStage}
          style={{
            height: "20px",
            padding: "0 8px",
            borderRadius: "99px",
            background: "var(--amber)",
            color: "var(--amber-ink)",
            fontSize: "10.5px",
            fontWeight: 600,
          }}
        >
          退出复原
        </button>
      </div>

      {expanded && (
        <div className="stage-guard-drawer">
          <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between" }}>
            <span style={{ fontSize: "11.5px", fontWeight: 600 }}>零泄密演示守卫</span>
            <button
              type="button"
              className="btn-ghost"
              style={{ height: "24px", fontSize: "11px" }}
              onClick={onSimulatePopup}
            >
              模拟：触发企业微信私聊弹窗
            </button>
          </div>

          {interceptedLogs.length > 0 && (
            <div style={{ display: "flex", flexDirection: "column", gap: "5px" }}>
              {interceptedLogs.slice(0, 2).map((log, i) => (
                <div key={i} className="intercept-chip">
                  <span>{log.msg}</span>
                  <span className="mono" style={{ opacity: 0.75 }}>{log.time}</span>
                </div>
              ))}
            </div>
          )}

          <div>
            <div style={{ fontSize: "10.5px", color: "var(--ink-tertiary)", marginBottom: "6px" }}>
              临时放行单扇窗口上台（不暴露其他隐匿窗口）
            </div>
            <div style={{ display: "flex", flexWrap: "wrap", gap: "6px" }}>
              {cloakedWindows.map((w) => (
                <button
                  key={w.id}
                  type="button"
                  className="btn-ghost"
                  style={{ height: "26px", fontSize: "11px", whiteSpace: "nowrap" }}
                  onClick={() => onRevealOne(w.id)}
                >
                  <span>+ {getWindowShortTag(w, os)}</span>
                </button>
              ))}
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

/* ==========================================================================
   SURFACE 4 — Menu Bar / Tray Popover & Restrained Settings Sheet
   ========================================================================== */

function TrayPopover({
  open,
  os,
  keys,
  snapshots,
  liveGroup,
  stageActive,
  liveThumbnails,
  onSummonHud,
  onQuickMru,
  onOpenStage,
  onStartDragDemo,
  onRestoreSnapshot,
  onToggleLiveThumbnails,
  onOpenSettings,
  onClose,
}) {
  if (!open) return null;

  return (
    <div
      className={`tray-popover ${os === "macos" ? "macos-pos" : "win-pos"}`}
      data-screen-label="04-Tray-MenuBar-Popover"
      role="dialog"
      aria-label="PaneSet 状态菜单"
    >
      {/* Engine Telemetry Header */}
      <div className="tray-sec">
        <div className="tray-telemetry">
          <div style={{ display: "flex", alignItems: "center", gap: "8px" }}>
            <PaneSetMark size={17} accent={true} />
            <div>
              <div style={{ fontSize: "12.5px", fontWeight: 600 }}>PaneSet</div>
              <div className="mono" style={{ fontSize: "10px", color: "var(--ink-tertiary)" }}>
                panesetd · 0.0 CSW/s · 1.7 MB
              </div>
            </div>
          </div>
          <span className="watchdog-pill" style={{ height: "20px", fontSize: "9.5px" }}>
            Watchdog ✓
          </span>
        </div>

        {(liveGroup || stageActive) && (
          <div
            style={{
              padding: "6px 9px",
              borderRadius: "7px",
              background: stageActive ? "var(--amber-soft)" : "var(--jade-softer)",
              border: `1px solid ${stageActive ? "var(--amber-ring)" : "var(--jade-ring)"}`,
              fontSize: "11px",
              color: stageActive ? "var(--amber)" : "var(--jade)",
              display: "flex",
              alignItems: "center",
              justifyContent: "space-between",
            }}
          >
            <span>
              {stageActive
                ? "演示态运行中 · 白名单隔离保护"
                : `活组运行中 · ${liveGroup.memberIds.length} 窗联动`}
            </span>
            <span className="mono">{stageActive ? "STAGE" : "LIVE"}</span>
          </div>
        )}
      </div>

      {/* Quick Actions */}
      <div className="tray-sec" style={{ gap: "2px" }}>
        <button type="button" className="tray-action-row" onClick={() => { onClose(); onSummonHud(); }}>
          <span>唤起窗口总览 HUD</span>
          <span className="kbd">{keys.summon}</span>
        </button>
        <button type="button" className="tray-action-row" onClick={() => { onClose(); onQuickMru(2); }}>
          <span>MRU 一键并排最近 2 窗</span>
          <span className="kbd">{keys.mru}</span>
        </button>
        <button type="button" className="tray-action-row" onClick={() => { onClose(); onStartDragDemo(); }}>
          <span>单窗拖动投放演示</span>
          <span className="kbd">{keys.dragMod}+Drag</span>
        </button>
        <button type="button" className="tray-action-row" onClick={() => { onClose(); onOpenStage(); }}>
          <span style={{ color: "var(--amber)", fontWeight: 500 }}>进入演示态核验 (Stage)</span>
          <span className="kbd">{keys.stage}</span>
        </button>
      </div>

      {/* Persistent SnapshotStack Timeline */}
      <div className="tray-sec">
        <div className="insp-label">
          <span>持久化快照栈 (SnapshotStack)</span>
          <span className="mono">{snapshots.length} 步</span>
        </div>
        <div style={{ display: "flex", flexDirection: "column", gap: "5px", maxHeight: "130px", overflowY: "auto" }} className="scroller">
          {snapshots.slice(0, 4).map((snap, i) => (
            <button
              key={snap.id}
              type="button"
              className="snapshot-item"
              onClick={() => { onRestoreSnapshot(snap.id); onClose(); }}
            >
              <div style={{ minWidth: 0 }}>
                <div style={{ fontSize: "11.5px", fontWeight: 500, color: "var(--ink-primary)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                  {snap.label}
                </div>
                <div className="mono" style={{ fontSize: "10px", color: "var(--ink-tertiary)" }}>
                  {snap.time} · {snap.windowCount} 窗{i === 0 ? " · 最近" : ""}
                </div>
              </div>
              <span style={{ fontSize: "10.5px", color: "var(--jade)", flexShrink: 0 }}>恢复</span>
            </button>
          ))}
        </div>
      </div>

      {/* Honest OS Capabilities & Permissions */}
      <div className="tray-sec">
        <div className="insp-label">
          <span>系统能力与权限状态</span>
          <span className="mono">{os === "macos" ? "macOS" : "Win11"}</span>
        </div>
        <div className="perm-grid">
          <div className="perm-chip ok">
            <span>{os === "macos" ? "辅助功能 AX" : "WinEventHook"}</span>
            <span style={{ color: "var(--jade)" }}>✓</span>
          </div>
          <button
            type="button"
            className={`perm-chip ${liveThumbnails ? "ok" : "warn"}`}
            onClick={onToggleLiveThumbnails}
            title="点击切换屏幕录制/缩略图权限状态"
          >
            <span>{os === "macos" ? "屏幕录制" : "DWM 缩略图"}</span>
            <span style={{ color: liveThumbnails ? "var(--jade)" : "var(--amber)" }}>
              {liveThumbnails ? "✓" : "未授权"}
            </span>
          </button>
          <div className="perm-chip ok">
            <span>{os === "macos" ? "底角停泊" : "WCA_CLOAK"}</span>
            <span style={{ color: "var(--jade)" }}>✓</span>
          </div>
          <div className={`perm-chip ${os === "windows" ? "warn" : "ok"}`}>
            <span>{os === "macos" ? "免关 SIP" : "UIPI 边界"}</span>
            <span style={{ color: os === "windows" ? "var(--amber)" : "var(--jade)" }}>
              {os === "windows" ? "asInvoker" : "✓"}
            </span>
          </div>
        </div>
      </div>

      {/* Footer */}
      <div className="tray-sec" style={{ flexDirection: "row", justifyContent: "space-between", alignItems: "center", padding: "8px 13px" }}>
        <button
          type="button"
          className="btn-ghost"
          style={{ height: "27px", fontSize: "11.5px" }}
          onClick={() => { onClose(); onOpenSettings(); }}
        >
          <IconSettings size={12} />
          <span>快捷键与偏好设置…</span>
          <span className="kbd" style={{ height: "16px", fontSize: "9.5px" }}>{keys.settings}</span>
        </button>
        <button
          type="button"
          style={{ fontSize: "11px", color: "var(--ink-tertiary)" }}
          onClick={onClose}
        >
          关闭
        </button>
      </div>
    </div>
  );
}

function SettingsSheet({
  open,
  os,
  theme,
  keys,
  keyOverrides,
  disabledKeys,
  gapPx,
  defaultLayout,
  autoLiveGroup,
  liveThumbnails,
  excludeCapture,
  onSetOs,
  onSetTheme,
  onUpdateHotkey,
  onToggleHotkeyEnabled,
  onResetAllHotkeys,
  onSetGapPx,
  onSetDefaultLayout,
  onToggleAutoLiveGroup,
  onToggleLiveThumbnails,
  onToggleExcludeCapture,
  onClose,
}) {
  const [tab, setTab] = useState("keys");
  const [recordingId, setRecordingId] = useState(null);

  useEffect(() => {
    if (!open || !recordingId) return;
    const onCapture = (e) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.key === "Escape") {
        setRecordingId(null);
        return;
      }
      const combo = formatCapturedHotkey(e, os);
      if (combo) {
        onUpdateHotkey(recordingId, combo);
        setRecordingId(null);
      }
    };
    window.addEventListener("keydown", onCapture, true);
    return () => window.removeEventListener("keydown", onCapture, true);
  }, [open, recordingId, os, onUpdateHotkey]);

  if (!open) return null;

  const hasUndoConflict =
    os === "windows" && !disabledKeys.undo && keys.undo === "Ctrl+Alt+Z";
  const hasFancyZonesHint = os === "windows" && keys.dragMod === "Shift";
  const hasCustomHotkeys =
    Object.keys(keyOverrides).length > 0 ||
    Object.values(disabledKeys).some(Boolean);

  const globalShortcutItems = [
    {
      id: "summon",
      title: "唤起 / 收起窗口总览 HUD",
      desc: "任意应用内全局触发，默认捕获当前前台窗口",
      value: keys.summon,
      conflict: null,
    },
    {
      id: "mru",
      title: "MRU 零选窗直达 · 最近 2 窗并排",
      desc: "跳过选窗面板，直接并排最近活跃的 2 扇窗口并建立活组",
      value: keys.mru,
      conflict: null,
    },
    {
      id: "screenAll",
      title: "本屏全部合格窗口一键排布",
      desc: "仅作用于触发时前台窗口所在显示器，不移动其他屏幕窗口",
      value: keys.screenAll,
      conflict: null,
    },
    {
      id: "undo",
      title: "撤回上一步排布 / 投放 (SnapshotStack)",
      desc: "多级持久化快照栈，进程重启后保留全部退路",
      value: keys.undo,
      conflict: hasUndoConflict
        ? {
            msg: "与 Adobe Photoshop 多步撤销默认键位冲突",
            fixLabel: "一键改为 Ctrl+Shift+Z",
            fixValue: "Ctrl+Shift+Z",
          }
        : null,
    },
    {
      id: "stage",
      title: "进入 / 退出演示态 (Stage Mode)",
      desc: "登台前打开白名单与 UIPI 核验；演示中按下立即复原会前桌面",
      value: keys.stage,
      conflict: null,
    },
  ];

  const navItems = [
    { id: "keys", label: "快捷键", icon: <IconKeyboard size={14} />, warn: hasUndoConflict },
    { id: "layout", label: "排布与活组", icon: <IconMoveZones size={14} />, warn: false },
    { id: "stage", label: "演示态与权限", icon: <IconShield size={14} />, warn: !liveThumbnails },
    { id: "appearance", label: "外观与双端", icon: <IconPalette size={14} />, warn: false },
  ];

  const tabTitles = {
    keys: "快捷键与冲突检测",
    layout: "排布几何与活组联控",
    stage: "演示态安全与系统权限",
    appearance: "光学主题与双平台材质",
  };

  return (
    <div
      className="hud-backdrop"
      data-screen-label="04B-Settings-Shortcuts"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) {
          setRecordingId(null);
          onClose();
        }
      }}
    >
      <div className="settings-sheet" role="dialog" aria-modal="true" aria-label="PaneSet 快捷键与偏好设置">
        {/* Left Navigation Sidebar */}
        <aside className="settings-sidebar">
          <div className="settings-brand">
            <PaneSetMark size={18} accent={true} />
            <div>
              <div style={{ fontWeight: 600, fontSize: "13px", lineHeight: 1.2 }}>PaneSet</div>
              <div className="mono" style={{ fontSize: "10px", color: "var(--ink-tertiary)" }}>偏好设置 · v2.0</div>
            </div>
          </div>

          <nav className="settings-nav" role="tablist" aria-orientation="vertical">
            {navItems.map((item) => (
              <button
                key={item.id}
                type="button"
                role="tab"
                aria-selected={tab === item.id}
                className={`settings-nav-btn${tab === item.id ? " active" : ""}`}
                onClick={() => {
                  setRecordingId(null);
                  setTab(item.id);
                }}
              >
                <span className="settings-nav-left">
                  {item.icon}
                  <span>{item.label}</span>
                </span>
                {item.warn && <span className="settings-nav-dot" title="存在待处理提示"></span>}
              </button>
            ))}
          </nav>

          <div style={{ padding: "8px 8px 0", borderTop: "1px solid var(--hud-divider)", fontSize: "10px", color: "var(--ink-tertiary)" }} className="mono">
            <div style={{ display: "flex", alignItems: "center", gap: "6px", color: "var(--ink-secondary)" }}>
              <span className="lg-cap-dot"></span>
              <span>panesetd 热生效</span>
            </div>
            <div style={{ marginTop: "2px" }}>0.0 CSW/s · 1.7 MB</div>
          </div>
        </aside>

        {/* Right Settings Content Pane */}
        <div className="settings-main">
          <div className="settings-main-head">
            <div>
              <div style={{ fontWeight: 600, fontSize: "13.5px", letterSpacing: "-0.01em" }}>
                {tabTitles[tab]}
              </div>
            </div>
            <button
              type="button"
              className="order-act-btn"
              onClick={() => {
                setRecordingId(null);
                onClose();
              }}
              aria-label="关闭设置"
            >
              <IconX size={14} />
            </button>
          </div>

          <div className="settings-body scroller">
            {tab === "keys" && (
              <>
                <div className="settings-group">
                  <div className="settings-group-title">
                    <span>全局快捷键（任意应用内生效）</span>
                    <span style={{ fontWeight: 400 }}>点击键位即可录制新组合，按 Esc 取消</span>
                  </div>

                  {globalShortcutItems.map((item) => {
                    const isRec = recordingId === item.id;
                    const isDisabled = Boolean(disabledKeys[item.id]);
                    return (
                      <div
                        key={item.id}
                        className={[
                          "setting-row",
                          isRec ? "recording" : "",
                          isDisabled ? "disabled" : "",
                        ].filter(Boolean).join(" ")}
                        style={{ alignItems: item.conflict ? "flex-start" : "center" }}
                      >
                        <div style={{ minWidth: 0 }}>
                          <div style={{ fontWeight: 600, fontSize: "12px", color: "var(--ink-primary)" }}>
                            {item.title}
                          </div>
                          <div style={{ fontSize: "11px", color: "var(--ink-tertiary)", marginTop: "1px" }}>
                            {item.desc}
                          </div>
                          {item.conflict && (
                            <div className="conflict-inline">
                              <IconAlert size={12} />
                              <span>{item.conflict.msg}</span>
                              <button
                                type="button"
                                onClick={() => onUpdateHotkey(item.id, item.conflict.fixValue)}
                                style={{ color: "var(--jade)", textDecoration: "underline", fontWeight: 600 }}
                              >
                                {item.conflict.fixLabel}
                              </button>
                            </div>
                          )}
                        </div>

                        <div className="hotkey-ctrl-pair">
                          <button
                            type="button"
                            className={[
                              "hotkey-recorder",
                              isRec ? "recording" : "",
                              item.conflict && !isRec ? "conflict" : "",
                            ].filter(Boolean).join(" ")}
                            disabled={isDisabled}
                            onClick={() => setRecordingId(isRec ? null : item.id)}
                            title={isRec ? "直接按下新的修饰键 + 按键组合" : "点击录制新快捷键"}
                          >
                            {isRec ? "按下新组合键…" : isDisabled ? "已禁用" : item.value}
                          </button>

                          <button
                            type="button"
                            role="switch"
                            aria-checked={!isDisabled}
                            aria-label={`${item.title} 启用开关`}
                            className={`opt-switch${!isDisabled ? " on" : ""}`}
                            onClick={() => {
                              if (isRec) setRecordingId(null);
                              onToggleHotkeyEnabled(item.id);
                            }}
                          ></button>
                        </div>
                      </div>
                    );
                  })}
                </div>

                {/* Drag Placement Modifier */}
                <div className="settings-group">
                  <div className="settings-group-title">
                    <span>单窗拖动投放（Shift+Drag）</span>
                    <span className="mono" style={{ fontWeight: 400 }}>标题栏拖动激活</span>
                  </div>
                  <div className="setting-row" style={{ alignItems: hasFancyZonesHint ? "flex-start" : "center" }}>
                    <div>
                      <div style={{ fontWeight: 600, fontSize: "12px" }}>拖动投放辅助修饰键</div>
                      <div style={{ fontSize: "11px", color: "var(--ink-tertiary)" }}>
                        按住该键拖动任意窗口标题栏即唤出 6 模板蓝图分区
                      </div>
                      {hasFancyZonesHint && (
                        <div className="conflict-inline">
                          <IconAlert size={12} />
                          <span>如同时安装 PowerToys FancyZones，建议改用 Alt 避免分区叠加</span>
                        </div>
                      )}
                    </div>
                    <div className="hud-seg-ctrl">
                      {["Shift", os === "macos" ? "Option" : "Alt", "Ctrl+Shift"].map((mod) => (
                        <button
                          key={mod}
                          type="button"
                          className={`hud-seg-btn mono${keys.dragMod === mod ? " active" : ""}`}
                          onClick={() => onUpdateHotkey("dragMod", mod)}
                        >
                          {mod}
                        </button>
                      ))}
                    </div>
                  </div>
                </div>

                {/* Local HUD Scope Reference */}
                <div className="settings-group">
                  <div className="settings-group-title">
                    <span>总览 HUD 面板内局部键位（不占用全局快捷键）</span>
                  </div>
                  <div className="local-keys-grid">
                    <div className="local-key-cell">
                      <span>等宽 / 主辅 / 网格布局</span>
                      <span className="kbd">{keys.cols}–3</span>
                    </div>
                    <div className="local-key-cell">
                      <span>轮换已选窗口顺序</span>
                      <span className="kbd">{keys.swap}</span>
                    </div>
                    <div className="local-key-cell">
                      <span>MRU 最近 2 窗直达</span>
                      <span className="kbd">{os === "macos" ? "⌘↵" : "Ctrl+↵"}</span>
                    </div>
                    <div className="local-key-cell">
                      <span>打开快捷键与偏好设置</span>
                      <span className="kbd">{keys.settings}</span>
                    </div>
                  </div>
                </div>
              </>
            )}

            {tab === "layout" && (
              <div className="settings-group">
                <div className="setting-row">
                  <div>
                    <div style={{ fontWeight: 600, fontSize: "12px" }}>窗口间距与活组中缝宽度</div>
                    <div style={{ fontSize: "11px", color: "var(--ink-tertiary)" }}>实时生效 · 决定两窗间距及中缝拖动游标宽度</div>
                  </div>
                  <div className="hud-seg-ctrl">
                    {[0, 6, 12, 16].map((g) => (
                      <button
                        key={g}
                        type="button"
                        className={`hud-seg-btn mono${gapPx === g ? " active" : ""}`}
                        onClick={() => onSetGapPx(g)}
                      >
                        {g}px
                      </button>
                    ))}
                  </div>
                </div>

                <div className="setting-row">
                  <div>
                    <div style={{ fontWeight: 600, fontSize: "12px" }}>默认整组排布策略</div>
                    <div style={{ fontSize: "11px", color: "var(--ink-tertiary)" }}>自动模式在 2–3 窗采用等宽并排，4 窗起自动切网格</div>
                  </div>
                  <div className="hud-seg-ctrl">
                    {[
                      { id: "automatic", label: "自动" },
                      { id: "columns", label: "等宽" },
                      { id: "main-and-others", label: "主辅" },
                      { id: "grid", label: "网格" },
                    ].map((opt) => (
                      <button
                        key={opt.id}
                        type="button"
                        className={`hud-seg-btn${defaultLayout === opt.id ? " active" : ""}`}
                        onClick={() => onSetDefaultLayout(opt.id)}
                      >
                        {opt.label}
                      </button>
                    ))}
                  </div>
                </div>

                <div className="setting-row">
                  <div>
                    <div style={{ fontWeight: 600, fontSize: "12px" }}>排布后默认建立活组 (LiveGroup)</div>
                    <div style={{ fontSize: "11px", color: "var(--ink-tertiary)" }}>自动附着公共中缝游标（支持 33% / 50% / 67% 磁吸刻度）与同步滚动开关</div>
                  </div>
                  <button
                    type="button"
                    role="switch"
                    aria-checked={autoLiveGroup}
                    className={`opt-switch${autoLiveGroup ? " on" : ""}`}
                    onClick={onToggleAutoLiveGroup}
                  ></button>
                </div>
              </div>
            )}

            {tab === "stage" && (
              <div className="settings-group">
                <div className="setting-row">
                  <div>
                    <div style={{ fontWeight: 600, fontSize: "12px" }}>演示态边缘指示条对共享画面隐身</div>
                    <div className="mono" style={{ fontSize: "10.5px", color: "var(--ink-tertiary)", marginTop: "2px" }}>
                      {os === "macos" ? "NSWindow.sharingType = .none" : "SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)"}
                    </div>
                  </div>
                  <button
                    type="button"
                    role="switch"
                    aria-checked={excludeCapture}
                    className={`opt-switch amber${excludeCapture ? " on" : ""}`}
                    onClick={onToggleExcludeCapture}
                  ></button>
                </div>

                <div className="setting-row">
                  <div>
                    <div style={{ fontWeight: 600, fontSize: "12px" }}>
                      {os === "macos" ? "屏幕录制权限（实时缩略图）" : "DWM 实时窗口缩略图"}
                    </div>
                    <div style={{ fontSize: "11px", color: "var(--ink-tertiary)" }}>
                      {liveThumbnails
                        ? "已开启实时内容预览；关闭后仍可使用高对比元数据卡片正常选窗"
                        : "当前为无权限降级模式：仅展示应用名、标题与显示器坐标"}
                    </div>
                  </div>
                  <button
                    type="button"
                    role="switch"
                    aria-checked={liveThumbnails}
                    className={`opt-switch${liveThumbnails ? " on" : ""}`}
                    onClick={onToggleLiveThumbnails}
                  ></button>
                </div>

                <div className="setting-row">
                  <div>
                    <div style={{ fontWeight: 600, fontSize: "12px" }}>独立看门狗进程 (paneset-watchdog)</div>
                    <div style={{ fontSize: "11px", color: "var(--ink-tertiary)" }}>
                      主进程异常退出时 100ms 内强制复原全部已隐匿 / 底角停泊窗口，杜绝窗口失踪
                    </div>
                  </div>
                  <span className="watchdog-pill" style={{ height: "22px" }}>Armed ✓</span>
                </div>
              </div>
            )}

            {tab === "appearance" && (
              <>
                <div className="settings-group">
                  <div className="settings-group-title">
                    <span>光学主题</span>
                  </div>
                  <div className="theme-preview-grid">
                    <button
                      type="button"
                      className={`theme-card${theme === "dark" ? " active" : ""}`}
                      onClick={() => onSetTheme("dark")}
                    >
                      <div className="theme-swatch" style={{ background: "linear-gradient(145deg, #10141a, #1b222c)" }}>
                        <span style={{ fontSize: "10px", color: "#9aa3ae" }} className="mono">OBSIDIAN</span>
                        <span style={{ width: "16px", height: "5px", borderRadius: "99px", background: "#38d39f" }}></span>
                      </div>
                      <div>
                        <div style={{ fontWeight: 600, fontSize: "12px" }}>Obsidian 光学暗色</div>
                        <div style={{ fontSize: "10.5px", color: "var(--ink-tertiary)" }}>熏黑板岩玻璃 · 高对比护眼</div>
                      </div>
                    </button>

                    <button
                      type="button"
                      className={`theme-card${theme === "light" ? " active" : ""}`}
                      onClick={() => onSetTheme("light")}
                    >
                      <div className="theme-swatch" style={{ background: "linear-gradient(145deg, #fafaf8, #e6e8e4)", borderColor: "rgba(15,23,30,0.12)" }}>
                        <span style={{ fontSize: "10px", color: "#525b66" }} className="mono">ALABASTER</span>
                        <span style={{ width: "16px", height: "5px", borderRadius: "99px", background: "#0d7a67" }}></span>
                      </div>
                      <div>
                        <div style={{ fontWeight: 600, fontSize: "12px" }}>Alabaster 温润亮色</div>
                        <div style={{ fontSize: "10.5px", color: "var(--ink-tertiary)" }}>霜白晶格纸感 · 日间明晰</div>
                      </div>
                    </button>
                  </div>
                </div>

                <div className="settings-group">
                  <div className="settings-group-title">
                    <span>原生系统壳与键位语义预览</span>
                  </div>
                  <div className="setting-row">
                    <div>
                      <div style={{ fontWeight: 600, fontSize: "12px" }}>目标平台材质适配</div>
                      <div style={{ fontSize: "11px", color: "var(--ink-tertiary)" }}>切换圆角、字体族、系统栏位置及平台权限语义</div>
                    </div>
                    <div className="hud-seg-ctrl">
                      <button type="button" className={`hud-seg-btn${os === "macos" ? " active" : ""}`} onClick={() => onSetOs("macos")}>macOS</button>
                      <button type="button" className={`hud-seg-btn${os === "windows" ? " active" : ""}`} onClick={() => onSetOs("windows")}>Windows 11</button>
                    </div>
                  </div>
                </div>
              </>
            )}
          </div>

          {/* Bottom Action Bar */}
          <div className="settings-footer">
            <span style={{ fontSize: "11px", color: "var(--ink-tertiary)" }}>
              {recordingId ? "正在等待键盘输入… 请同时按下修饰键与主键" : "配置修改立即生效，支持跨重启持久化"}
            </span>
            <div style={{ display: "flex", alignItems: "center", gap: "8px" }}>
              {tab === "keys" && (
                <button
                  type="button"
                  className="btn-ghost"
                  style={{ height: "28px", fontSize: "11.5px", opacity: hasCustomHotkeys ? 1 : 0.48 }}
                  disabled={!hasCustomHotkeys}
                  onClick={() => {
                    setRecordingId(null);
                    onResetAllHotkeys();
                  }}
                >
                  恢复全部默认
                </button>
              )}
              <button
                type="button"
                className="btn-primary"
                style={{ width: "auto", height: "28px", padding: "0 14px", fontSize: "11.5px" }}
                onClick={() => {
                  setRecordingId(null);
                  onClose();
                }}
              >
                完成
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}

Object.assign(window, {
  CommandHud,
  LiveGroupChrome,
  DragZoneOverlay,
  StagePreflightModal,
  StageGuardPill,
  TrayPopover,
  SettingsSheet,
});
