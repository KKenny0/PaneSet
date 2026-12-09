const { useRef, useEffect } = React;

function WindowInterior({ win, os, scrollRef, onSyncScroll }) {
  const handleScroll = (e) => {
    if (onSyncScroll) {
      onSyncScroll(win.id, e.currentTarget.scrollTop);
    }
  };

  if (win.kind === "legal-v3") {
    return (
      <div ref={scrollRef} onScroll={handleScroll} className="sim-win-body scroller">
        <div className="doc-legal">
          <div className="doc-legal-head">
            <span className="doc-legal-title">Series B 股权购买协议 (SPA) · 初稿</span>
            <span className="doc-legal-ver">v3.0 · BASELINE</span>
          </div>
          {LEGAL_CLAUSES_V3.map((c, idx) => (
            <div key={idx} className={`doc-clause${c.highlight ? " highlighted" : ""}`}>
              <div className="doc-clause-num">{c.num}</div>
              <div>{c.text}</div>
            </div>
          ))}
        </div>
      </div>
    );
  }

  if (win.kind === "legal-v4") {
    return (
      <div ref={scrollRef} onScroll={handleScroll} className="sim-win-body scroller">
        <div className="doc-legal">
          <div className="doc-legal-head">
            <span className="doc-legal-title">Series B 股权购买协议 (SPA) · 修订红线</span>
            <span className="doc-legal-ver">v4.2 · REDLINE</span>
          </div>
          {LEGAL_CLAUSES_V4.map((c, idx) => (
            <div key={idx} className={`doc-clause${c.highlight ? " highlighted" : ""}`}>
              <div className="doc-clause-num">{c.num}</div>
              <div>
                {c.before}
                <span className="redline-del">{c.del}</span>{" "}
                <span className="redline-ins">{c.ins}</span>
                {c.after}
              </div>
            </div>
          ))}
        </div>
      </div>
    );
  }

  if (win.kind === "sheet") {
    return (
      <div className="sim-win-body scroller">
        <div className="doc-sheet">
          <div className="sheet-formula-bar">
            <span style={{ color: "var(--jade)", fontWeight: 700 }}>fx</span>
            <span>=NPV(B4, C9:G9) * (1 - $D$2)</span>
          </div>
          <table className="sheet-table">
            <thead>
              <tr>
                <th>测算情景 (RMB M)</th>
                <th>FY25A</th>
                <th>FY26E</th>
                <th>FY27E</th>
                <th>EV/EBITDA</th>
              </tr>
            </thead>
            <tbody>
              <tr>
                <td>营业收入 (Revenue)</td>
                <td>412.6</td>
                <td>568.4</td>
                <td>792.0</td>
                <td>—</td>
              </tr>
              <tr>
                <td>经调整 EBITDA</td>
                <td>84.2</td>
                <td>129.5</td>
                <td>194.8</td>
                <td>16.4×</td>
              </tr>
              <tr>
                <td>保守估值 (15.0×)</td>
                <td>1,263</td>
                <td>1,943</td>
                <td>2,922</td>
                <td>15.0×</td>
              </tr>
              <tr className="total">
                <td>基准报价 (18.0×)</td>
                <td>1,516</td>
                <td>2,331</td>
                <td>3,506</td>
                <td>18.0×</td>
              </tr>
              <tr>
                <td>投后持股比例 (领投)</td>
                <td>—</td>
                <td>14.8%</td>
                <td>13.9%</td>
                <td>IRR 28.4%</td>
              </tr>
            </tbody>
          </table>
        </div>
      </div>
    );
  }

  if (win.kind === "slide") {
    return (
      <div className="sim-win-body">
        <div className="doc-slide">
          <div>
            <div className="slide-eyebrow">INVESTMENT COMMITTEE · Q4 2026</div>
            <div className="slide-headline">Project Meridian 估值结构与核心交割条款摘要</div>
            <div style={{ fontSize: "12px", color: "var(--ink-secondary)", lineHeight: 1.65 }}>
              已对齐律师修订红线（v4.2）与财务敏感性模型，重点聚焦交割先决条件缩短至 10 个工作日及 20% 赔偿责任上限。
            </div>
          </div>
          <div className="slide-kpi-row">
            <div className="slide-kpi">
              <div className="slide-kpi-val">¥ 2.33B</div>
              <div className="slide-kpi-lbl">基准投前估值</div>
            </div>
            <div className="slide-kpi">
              <div className="slide-kpi-val" style={{ color: "var(--jade)" }}>28.4%</div>
              <div className="slide-kpi-lbl">预期 3Y IRR</div>
            </div>
            <div className="slide-kpi">
              <div className="slide-kpi-val">10 Days</div>
              <div className="slide-kpi-lbl">交割前置窗口</div>
            </div>
          </div>
        </div>
      </div>
    );
  }

  if (win.kind === "chat-wecom" || win.kind === "chat-slack") {
    const isWecom = win.kind === "chat-wecom";
    return (
      <div className="sim-win-body scroller">
        <div className="doc-chat">
          <div className="chat-msg">
            <div className="chat-sender">
              <span>{isWecom ? "林总监 · 投研组" : "alex.chen · Deal Desk"}</span>
              <span className="mono" style={{ opacity: 0.6 }}>14:24</span>
            </div>
            <div>{isWecom ? "下午三点和对方创始人过 SPA 红线，先别把内部测算底价切出来。" : "Confirmed: floor multiple is 16.5x, walk-away at 19.2x. Keep private during LP call."}</div>
          </div>
          <div className="chat-msg alert">
            <div className="chat-sender">
              <span style={{ color: "var(--amber)" }}>{isWecom ? "内部保密提示 · 演示前应隐匿" : "CONFIDENTIAL · INTERNAL THREAD"}</span>
              <span className="mono" style={{ opacity: 0.6 }}>14:29</span>
            </div>
            <div>{isWecom ? "卖方律师刚发来让步空间：20% 赔付上限可以接受，底线估值还能压 8%。" : "Legal flagged two side-letter concessions — do not screen-share this channel."}</div>
          </div>
        </div>
      </div>
    );
  }

  return (
    <div className="sim-win-body scroller">
      <div className="doc-uipi">
        <div style={{ display: "flex", justifyContent: "space-between", color: "var(--ink-tertiary)", fontSize: "10.5px" }}>
          <span>{os === "windows" ? "已以管理员身份运行 (UIPI Elevated)" : "系统进程监视器"}</span>
          <span className="mono">CPU 4.2%</span>
        </div>
        <div className="uipi-proc-row">
          <span style={{ color: "var(--jade)" }}>panesetd</span>
          <span>0.0%</span>
          <span>1.7 MB</span>
        </div>
        <div className="uipi-proc-row">
          <span>paneset-watchdog</span>
          <span>0.0%</span>
          <span>0.9 MB</span>
        </div>
        <div className="uipi-proc-row">
          <span>WINWORD.EXE (×2)</span>
          <span>1.8%</span>
          <span>186 MB</span>
        </div>
        <div className="uipi-proc-row">
          <span>EXCEL.EXE</span>
          <span>1.1%</span>
          <span>142 MB</span>
        </div>
      </div>
    </div>
  );
}

function DesktopWindow({
  win,
  os,
  focused,
  isGrouped,
  isCloaked,
  isDraggingSource,
  isUipiExposed,
  noAnim,
  onFocus,
  onStartDragZone,
  scrollRef,
  onSyncScroll,
}) {
  const title = getWindowDisplayTitle(win, os);
  const appName = getWindowAppName(win, os);
  const showUipi = os === "windows" && win.elevated;

  return (
    <div
      className={[
        "sim-window",
        focused ? "focused" : "",
        isGrouped ? "live-grouped" : "",
        isCloaked ? "cloaked" : "",
        isDraggingSource ? "dragging-source" : "",
        isUipiExposed ? "uipi-exposed" : "",
        noAnim ? "no-anim" : "",
      ].filter(Boolean).join(" ")}
      style={{
        left: `${win.bounds.x}%`,
        top: `${win.bounds.y}%`,
        width: `${win.bounds.w}%`,
        height: `${win.bounds.h}%`,
        zIndex: win.zIndex,
      }}
      onMouseDown={() => onFocus(win.id)}
    >
      <div
        className="sim-win-titlebar"
        onMouseDown={(e) => {
          if (e.shiftKey) {
            e.preventDefault();
            onStartDragZone(win.id);
          }
        }}
        title="按住 Shift 拖动标题栏可进入投放分区模式"
      >
        <div className="sim-win-title-left">
          {os === "macos" && (
            <div className="traffic-lights" aria-hidden="true">
              <span className="traffic-dot close"></span>
              <span className="traffic-dot min"></span>
              <span className="traffic-dot max"></span>
            </div>
          )}
          <span className="sim-win-app-tag">{appName}</span>
          <span className="sim-win-title-text">{title}</span>
        </div>
        <div style={{ display: "flex", alignItems: "center", gap: "8px", flexShrink: 0 }}>
          {win.sensitive && <span className="sim-win-badge sensitive">敏感</span>}
          {showUipi && (
            <span className="sim-win-badge uipi">
              <IconLock size={10} /> UIPI
            </span>
          )}
          {os === "windows" && (
            <div className="win-caption-btns" aria-hidden="true">
              <span>─</span>
              <span>□</span>
              <span>×</span>
            </div>
          )}
        </div>
      </div>
      <WindowInterior win={win} os={os} scrollRef={scrollRef} onSyncScroll={onSyncScroll} />
    </div>
  );
}

/**
 * Renders either a rich live miniature preview (DWM / ScreenCaptureKit)
 * OR a dignified structured metadata card when Screen Recording permission is OFF.
 */
function WindowCardPreview({ win, os, liveThumbnails }) {
  const appName = getWindowAppName(win, os);
  if (!liveThumbnails) {
    return (
      <div className="fallback-thumb">
        <div className="fallback-thumb-top">
          <div className="app-monogram" style={{ color: win.accentTone }}>
            {win.monogram}
          </div>
          <div className="fallback-thumb-lines" style={{ flex: 1 }}>
            <div className="fallback-wire-line" style={{ width: "76%" }}></div>
            <div className="fallback-wire-line" style={{ width: "48%", opacity: 0.55 }}></div>
          </div>
        </div>
        <div className="fallback-thumb-foot">
          <span>{os === "macos" ? "无屏幕录制权限 · 元数据卡片" : "标题模式"}</span>
          <span>D{win.displayId}</span>
        </div>
      </div>
    );
  }

  return (
    <div className="live-thumb-canvas">
      {win.kind === "legal-v4" && (
        <div style={{ display: "flex", flexDirection: "column", gap: "4px", fontSize: "8.5px", lineHeight: 1.35, color: "var(--ink-secondary)" }}>
          <div style={{ fontWeight: 600, color: "var(--ink-primary)" }}>§ 4.2 交割先决条件 (v4)</div>
          <div>
            卖方于 <span className="redline-del">15日</span> <span className="redline-ins">10日</span> 内交付审计财报及知识产权证明…
          </div>
          <div style={{ opacity: 0.7 }}>§ 4.3 赔偿上限 <span className="redline-ins">20%</span></div>
        </div>
      )}
      {win.kind === "legal-v3" && (
        <div style={{ display: "flex", flexDirection: "column", gap: "4px", fontSize: "8.5px", lineHeight: 1.35, color: "var(--ink-secondary)" }}>
          <div style={{ fontWeight: 600, color: "var(--ink-primary)" }}>§ 4.2 交割先决条件 (v3 初稿)</div>
          <div>卖方应于交割日前 15 个工作日内交付审阅财报及全部关联交易清单…</div>
          <div style={{ opacity: 0.65 }}>§ 4.3 赔偿责任上限 30%</div>
        </div>
      )}
      {win.kind === "sheet" && (
        <div style={{ display: "grid", gridTemplateColumns: "1.4fr 1fr 1fr", gap: "3px", fontSize: "8px", fontFamily: "var(--font-mono)" }}>
          <span style={{ color: "var(--ink-tertiary)" }}>EBITDA</span>
          <span style={{ textAlign: "right" }}>129.5</span>
          <span style={{ textAlign: "right" }}>194.8</span>
          <span style={{ color: "var(--jade)", fontWeight: 600 }}>18.0×</span>
          <span style={{ textAlign: "right", color: "var(--jade)" }}>2,331</span>
          <span style={{ textAlign: "right", color: "var(--jade)" }}>3,506</span>
          <span style={{ color: "var(--ink-tertiary)" }}>IRR</span>
          <span style={{ textAlign: "right" }}>28.4%</span>
          <span style={{ textAlign: "right" }}>14.8%</span>
        </div>
      )}
      {win.kind === "slide" && (
        <div style={{ display: "flex", flexDirection: "column", justifyContent: "space-between", flex: 1, padding: "2px 0" }}>
          <div style={{ fontSize: "7.5px", color: "var(--jade)", fontFamily: "var(--font-mono)" }}>IC PRESENTATION</div>
          <div style={{ fontSize: "10px", fontWeight: 600, color: "var(--ink-primary)", lineHeight: 1.25 }}>Project Meridian 估值结构摘要</div>
          <div style={{ display: "flex", gap: "5px", fontFamily: "var(--font-mono)", fontSize: "8.5px" }}>
            <span style={{ padding: "2px 4px", background: "var(--hud-elevated)", borderRadius: "3px" }}>¥2.33B</span>
            <span style={{ padding: "2px 4px", background: "var(--jade-soft)", color: "var(--jade)", borderRadius: "3px" }}>28.4% IRR</span>
          </div>
        </div>
      )}
      {(win.kind === "chat-wecom" || win.kind === "chat-slack") && (
        <div style={{ display: "flex", flexDirection: "column", gap: "4px", fontSize: "8px" }}>
          <div style={{ padding: "3px 5px", borderRadius: "4px", background: "var(--hud-elevated)", color: "var(--ink-secondary)" }}>
            {win.kind === "chat-wecom" ? "林总监：先别把内部测算底价切出来" : "alex: floor multiple 16.5x"}
          </div>
          <div style={{ padding: "3px 5px", borderRadius: "4px", background: "var(--amber-soft)", color: "var(--amber)" }}>
            {win.kind === "chat-wecom" ? "敏感讨论 · 建议演示态隐匿" : "CONFIDENTIAL · Do not share"}
          </div>
        </div>
      )}
      {win.kind === "uipi-sys" && (
        <div style={{ display: "flex", flexDirection: "column", gap: "3px", fontFamily: "var(--font-mono)", fontSize: "8px", color: "var(--ink-secondary)" }}>
          <div style={{ display: "flex", justifyContent: "space-between", color: "var(--jade)" }}>
            <span>panesetd</span><span>0.0% · 1.7MB</span>
          </div>
          <div style={{ display: "flex", justifyContent: "space-between" }}>
            <span>WINWORD</span><span>1.8% · 186MB</span>
          </div>
          <div style={{ display: "flex", justifyContent: "space-between", color: os === "windows" ? "var(--crimson)" : "var(--ink-tertiary)" }}>
            <span>{os === "windows" ? "UIPI Elevated" : "System"}</span><span>PID 4820</span>
          </div>
        </div>
      )}
    </div>
  );
}

Object.assign(window, {
  DesktopWindow,
  WindowCardPreview,
});
