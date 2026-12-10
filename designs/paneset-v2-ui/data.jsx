const DISPLAYS = [
  {
    id: 1,
    nameMac: "Studio Display · 主屏",
    nameWin: "显示器 1 · 主屏",
    res: "2560 × 1440",
    scale: "2.0×",
    isPrimary: true,
  },
  {
    id: 2,
    nameMac: "Pro Display XDR · 副屏",
    nameWin: "显示器 2 · 副屏",
    res: "3840 × 2160",
    scale: "1.5×",
    isPrimary: false,
  },
];

const INITIAL_WINDOWS = [
  {
    id: "spa-v4",
    appName: "Word",
    monogram: "W",
    accentTone: "#4f86f7",
    title: "Series B SPA 修订稿 v4.docx",
    displayId: 1,
    kind: "legal-v4",
    frontmost: true,
    occluded: false,
    sensitive: false,
    elevated: false,
    mruRank: 1,
    // Relative desktop bounds (percent of desktop stage)
    bounds: { x: 4, y: 8, w: 50, h: 78 },
    zIndex: 26,
  },
  {
    id: "spa-v3",
    appName: "Word",
    monogram: "W",
    accentTone: "#4f86f7",
    title: "Series B SPA 初稿 v3.docx",
    displayId: 1,
    kind: "legal-v3",
    frontmost: false,
    occluded: true,
    sensitive: false,
    elevated: false,
    mruRank: 2,
    bounds: { x: 9, y: 12, w: 48, h: 75 },
    zIndex: 18,
  },
  {
    id: "valuation",
    appName: "Excel",
    monogram: "X",
    accentTone: "#2ea873",
    title: "Q4 估值测算与敏感性分析.xlsx",
    displayId: 1,
    kind: "sheet",
    frontmost: false,
    occluded: false,
    sensitive: false,
    elevated: false,
    mruRank: 3,
    bounds: { x: 45, y: 10, w: 49, h: 68 },
    zIndex: 22,
  },
  {
    id: "ic-deck",
    appName: "Keynote",
    appNameWin: "PowerPoint",
    monogram: "K",
    accentTone: "#d97736",
    title: "投委会立项汇报 (对外演示版).pptx",
    displayId: 1,
    kind: "slide",
    frontmost: false,
    occluded: true,
    sensitive: false,
    elevated: false,
    mruRank: 4,
    bounds: { x: 24, y: 18, w: 52, h: 66 },
    zIndex: 14,
  },
  {
    id: "wecom",
    appName: "企业微信",
    monogram: "微",
    accentTone: "#3b82f6",
    title: "并购项目内部讨论群 [内部底价]",
    displayId: 1,
    kind: "chat-wecom",
    frontmost: false,
    occluded: false,
    sensitive: true,
    elevated: false,
    mruRank: 5,
    bounds: { x: 58, y: 34, w: 37, h: 52 },
    zIndex: 24,
  },
  {
    id: "slack",
    appName: "Slack",
    monogram: "S",
    accentTone: "#9f63d6",
    title: "#deal-desk-confidential",
    displayId: 2,
    kind: "chat-slack",
    frontmost: false,
    occluded: false,
    sensitive: true,
    elevated: false,
    mruRank: 6,
    bounds: { x: 14, y: 26, w: 38, h: 54 },
    zIndex: 12,
  },
  {
    id: "taskmgr",
    appName: "Task Manager",
    appNameMac: "Activity Monitor",
    monogram: "TM",
    accentTone: "#d95b5b",
    title: "任务管理器 (管理员)",
    titleMac: "活动监视器 · 系统遥测",
    displayId: 1,
    kind: "uipi-sys",
    frontmost: false,
    occluded: false,
    sensitive: false,
    elevated: true, // Elevated UIPI on Windows!
    mruRank: 7,
    bounds: { x: 65, y: 12, w: 31, h: 42 },
    zIndex: 20,
  },
];

const MINIMIZED_WINDOWS = [
  { id: "min-1", appName: "Safari", title: "竞品尽调公开资料 · SEC Filings", displayId: 1 },
  { id: "min-2", appName: "Preview", title: "审计底稿扫描件_2026Q3.pdf", displayId: 2 },
];

const LEGAL_CLAUSES_V3 = [
  {
    num: "§ 4.1 估值调整机制 (Ratchet)",
    text: "若目标公司在交割后 18 个月内完成新一轮合格融资且每股价格低于本轮认购价，领投方有权要求按加权平均法调整转换价格，调整上限不超过原始发行价的 85%。",
    highlight: false,
  },
  {
    num: "§ 4.2 交割先决条件 (Closing Conditions)",
    text: "卖方应于交割日前 15 个工作日内交付经四大会计师事务所审阅的财务报表、核心知识产权无负担证明及全部关联交易清单。买方保留单方豁免任意单项条件的权利。",
    highlight: true,
  },
  {
    num: "§ 4.3 赔偿责任与免赔额 (Indemnification)",
    text: "创始团队就陈述与保证违约承担的累计赔偿上限为本次交易总对价的 30%，单笔索赔起赔门槛为人民币 50 万元，累计达 200 万元后自首元起赔。",
    highlight: false,
  },
  {
    num: "§ 4.4 竞业限制与核心留任",
    text: "关键技术与业务负责人自交割日起 36 个月内不得直接或间接从事与目标公司主营业务构成竞争的经营活动；股权归属期按 4 年等额分期解锁。",
    highlight: false,
  },
  {
    num: "§ 4.5 信息知情权与董事会观察员",
    text: "目标公司应于每季度结束后 30 日内提交未经审计财务报表及经营简报，并于每财年结束前 30 日提交下一年度预算方案供董事会审议批准。",
    highlight: false,
  },
];

const LEGAL_CLAUSES_V4 = [
  {
    num: "§ 4.1 估值调整机制 (Ratchet)",
    before: "若目标公司在交割后 ",
    del: "18 个月",
    ins: "24 个月",
    after: " 内完成新一轮合格融资且每股价格低于本轮认购价，领投方有权要求按宽基加权平均法调整转换价格，调整下限不低于原始发行价的 80%。",
    highlight: false,
  },
  {
    num: "§ 4.2 交割先决条件 (Closing Conditions)",
    before: "卖方应于交割日前 ",
    del: "15 个工作日",
    ins: "10 个工作日",
    after: " 内交付审计审阅财报、核心知识产权无负担证明及重大关联交易清单（单笔 ≥ 100 万元）。买方豁免重大条件须经投委会书面确认。",
    highlight: true,
  },
  {
    num: "§ 4.3 赔偿责任与免赔额 (Indemnification)",
    before: "创始团队就陈述与保证违约承担的累计赔偿上限调整为交易总对价的 ",
    del: "30%",
    ins: "20%（欺诈情形除外）",
    after: "，累计达人民币 250 万元后仅就超出部分起赔（Tipping → Deductible）。",
    highlight: false,
  },
  {
    num: "§ 4.4 竞业限制与核心留任",
    before: "关键技术与业务负责人自交割日起 ",
    del: "36 个月",
    ins: "24 个月",
    after: " 内不得从事同业竞争；如发生非因过错解聘，未归属股权自动加速解锁 50%。",
    highlight: false,
  },
  {
    num: "§ 4.5 信息知情权与董事会观察员",
    before: "目标公司应于每季度结束后 ",
    del: "30 日",
    ins: "20 个工作日",
    after: " 内提交管理层财报及 KPI 追踪表；领投方有权委派 1 名列席观察员并享有同等级别保密材料获取权。",
    highlight: false,
  },
];

const DRAG_TEMPLATES = [
  { id: "two-columns", label: "左右两栏" },
  { id: "three-columns", label: "三等分" },
  { id: "main-and-side", label: "主辅 2:1" },
  { id: "side-and-main", label: "辅主 1:2" },
  { id: "two-rows", label: "上下两栏" },
  { id: "grid", label: "2×2 网格" },
];

const INITIAL_SNAPSHOTS = [
  {
    id: 102,
    time: "14:18",
    label: "单窗投放 · 估值模型至右栏",
    kind: "single-drop",
    windowCount: 1,
    boundsMap: null, // synthetic history item
  },
  {
    id: 101,
    time: "13:52",
    label: "退出演示态 · 复原 6 扇会前窗口",
    kind: "stage",
    windowCount: 6,
    boundsMap: null,
  },
];

/**
 * Computes proportional arrangement rects in percentage (0..100) for simulated desktop
 * and blueprint previews, matching crates/paneset-core ArrangementKind rules.
 */
function computeArrangementRects(count, kind, gapPx = 12, splitRatio = 0.5, topReservePct = 2.6) {
  if (count <= 0) return [];
  const padX = 1.6;
  const padTop = topReservePct;
  const padBottom = 3.2;
  const gapPctX = Math.max(0.4, (gapPx / 1280) * 100);
  const gapPctY = Math.max(0.6, (gapPx / 760) * 100);
  const availW = 100 - padX * 2;
  const availH = 100 - padTop - padBottom;

  const effectiveKind =
    kind === "automatic" ? (count >= 4 ? "grid" : "columns") : kind;

  if (count === 1) {
    return [{ x: padX + 8, y: padTop + 1, w: availW - 16, h: availH - 2 }];
  }

  if (effectiveKind === "columns") {
    if (count === 2) {
      const w1 = (availW - gapPctX) * splitRatio;
      const w2 = availW - gapPctX - w1;
      return [
        { x: padX, y: padTop, w: w1, h: availH },
        { x: padX + w1 + gapPctX, y: padTop, w: w2, h: availH },
      ];
    }
    const w = (availW - gapPctX * (count - 1)) / count;
    return Array.from({ length: count }, (_, i) => ({
      x: padX + i * (w + gapPctX),
      y: padTop,
      w,
      h: availH,
    }));
  }

  if (effectiveKind === "main-and-others") {
    const mainRatio = Math.min(0.75, Math.max(0.35, splitRatio === 0.5 ? 0.58 : splitRatio));
    const mainW = (availW - gapPctX) * mainRatio;
    const sideW = availW - gapPctX - mainW;
    const sideCount = count - 1;
    const sideH = (availH - gapPctY * (sideCount - 1)) / sideCount;
    const out = [{ x: padX, y: padTop, w: mainW, h: availH }];
    for (let i = 0; i < sideCount; i++) {
      out.push({
        x: padX + mainW + gapPctX,
        y: padTop + i * (sideH + gapPctY),
        w: sideW,
        h: sideH,
      });
    }
    return out;
  }

  // Grid
  const cols = Math.ceil(Math.sqrt(count));
  const rows = Math.ceil(count / cols);
  const cellW = (availW - gapPctX * (cols - 1)) / cols;
  const cellH = (availH - gapPctY * (rows - 1)) / rows;
  return Array.from({ length: count }, (_, i) => {
    const r = Math.floor(i / cols);
    const c = i % cols;
    return {
      x: padX + c * (cellW + gapPctX),
      y: padTop + r * (cellH + gapPctY),
      w: cellW,
      h: cellH,
    };
  });
}

function computeDragZones(template, gapPx = 12) {
  const padX = 1.6;
  const padY = 2.6;
  const gx = Math.max(0.5, (gapPx / 1280) * 100);
  const gy = Math.max(0.8, (gapPx / 760) * 100);
  const W = 100 - padX * 2;
  const H = 100 - padY * 2;

  switch (template) {
    case "three-columns": {
      const w = (W - gx * 2) / 3;
      return [
        { x: padX, y: padY, w, h: H, name: "左栏 · 1/3", px: "840 × 1376" },
        { x: padX + w + gx, y: padY, w, h: H, name: "中栏 · 1/3", px: "840 × 1376" },
        { x: padX + (w + gx) * 2, y: padY, w, h: H, name: "右栏 · 1/3", px: "840 × 1376" },
      ];
    }
    case "main-and-side": {
      const w1 = (W - gx) * 0.66;
      const w2 = W - gx - w1;
      return [
        { x: padX, y: padY, w: w1, h: H, name: "主工作区 · 2/3", px: "1688 × 1376" },
        { x: padX + w1 + gx, y: padY, w: w2, h: H, name: "侧对照栏 · 1/3", px: "844 × 1376" },
      ];
    }
    case "side-and-main": {
      const w1 = (W - gx) * 0.34;
      const w2 = W - gx - w1;
      return [
        { x: padX, y: padY, w: w1, h: H, name: "侧参考栏 · 1/3", px: "844 × 1376" },
        { x: padX + w1 + gx, y: padY, w: w2, h: H, name: "主工作区 · 2/3", px: "1688 × 1376" },
      ];
    }
    case "two-rows": {
      const h = (H - gy) / 2;
      return [
        { x: padX, y: padY, w: W, h, name: "上半屏 · 50%", px: "2536 × 682" },
        { x: padX, y: padY + h + gy, w: W, h, name: "下半屏 · 50%", px: "2536 × 682" },
      ];
    }
    case "grid": {
      const w = (W - gx) / 2;
      const h = (H - gy) / 2;
      return [
        { x: padX, y: padY, w, h, name: "左上象限", px: "1264 × 682" },
        { x: padX + w + gx, y: padY, w, h, name: "右上象限", px: "1264 × 682" },
        { x: padX, y: padY + h + gy, w, h, name: "左下象限", px: "1264 × 682" },
        { x: padX + w + gx, y: padY + h + gy, w, h, name: "右下象限", px: "1264 × 682" },
      ];
    }
    case "two-columns":
    default: {
      const w = (W - gx) / 2;
      return [
        { x: padX, y: padY, w, h: H, name: "左半屏 · 50%", px: "1264 × 1376" },
        { x: padX + w + gx, y: padY, w, h: H, name: "右半屏 · 50%", px: "1264 × 1376" },
      ];
    }
  }
}

function getKeyLabels(os, overrides = {}) {
  const base =
    os === "windows"
      ? {
          summon: "Ctrl+Alt+Space",
          undo: "Ctrl+Alt+Z",
          mru: "Ctrl+Alt+2",
          screenAll: "Ctrl+Alt+1",
          stage: "Ctrl+Alt+P",
          settings: "Ctrl+,",
          cols: "Alt+1",
          main: "Alt+2",
          grid: "Alt+3",
          swap: "Alt+S",
          dragMod: "Shift",
        }
      : {
          summon: "⌘⌥Space",
          undo: "⌘⌥Z",
          mru: "⌘⌥2",
          screenAll: "⌘⌥1",
          stage: "⌘⇧P",
          settings: "⌘,",
          cols: "⌘1",
          main: "⌘2",
          grid: "⌘3",
          swap: "⌘S",
          dragMod: "Shift",
        };
  return { ...base, ...overrides };
}

function formatCapturedHotkey(e, os) {
  const mods = [];
  if (os === "macos") {
    if (e.ctrlKey) mods.push("⌃");
    if (e.altKey) mods.push("⌥");
    if (e.shiftKey) mods.push("⇧");
    if (e.metaKey) mods.push("⌘");
  } else {
    if (e.ctrlKey) mods.push("Ctrl");
    if (e.altKey) mods.push("Alt");
    if (e.shiftKey) mods.push("Shift");
    if (e.metaKey) mods.push("Win");
  }
  const ignoreOnly = ["Control", "Shift", "Alt", "Meta"];
  if (ignoreOnly.includes(e.key)) return null;
  if (mods.length === 0) return null;

  let mainKey = e.key;
  if (e.code === "Space") mainKey = "Space";
  else if (mainKey.length === 1) mainKey = mainKey.toUpperCase();
  return os === "macos" ? `${mods.join("")}${mainKey}` : `${mods.join("+")}+${mainKey}`;
}

function getWindowDisplayTitle(win, os) {
  if (os === "macos" && win.titleMac) return win.titleMac;
  return win.title;
}

function getWindowAppName(win, os) {
  if (os === "macos" && win.appNameMac) return win.appNameMac;
  if (os === "windows" && win.appNameWin) return win.appNameWin;
  return win.appName;
}

function getWindowShortTag(win, os) {
  switch (win.id) {
    case "spa-v4": return "Word · SPA 修订稿 v4";
    case "spa-v3": return "Word · SPA 初稿 v3";
    case "valuation": return "Excel · Q4 估值模型";
    case "ic-deck": return `${os === "windows" ? "PPT" : "Keynote"} · 投委会汇报`;
    case "wecom": return "企业微信 · 内部讨论群";
    case "slack": return "Slack · #deal-desk";
    case "taskmgr": return os === "windows" ? "任务管理器 (UIPI)" : "活动监视器";
    default: return getWindowDisplayTitle(win, os);
  }
}

Object.assign(window, {
  DISPLAYS,
  INITIAL_WINDOWS,
  MINIMIZED_WINDOWS,
  LEGAL_CLAUSES_V3,
  LEGAL_CLAUSES_V4,
  DRAG_TEMPLATES,
  INITIAL_SNAPSHOTS,
  computeArrangementRects,
  computeDragZones,
  getKeyLabels,
  formatCapturedHotkey,
  getWindowDisplayTitle,
  getWindowAppName,
  getWindowShortTag,
});
