/* @ds-bundle: {"format":4,"namespace":"PaneSet","components":[{"name":"Icon"},{"name":"Button"},{"name":"Sequence"},{"name":"Shortcut"},{"name":"Segmented"},{"name":"Switch"},{"name":"Slider"},{"name":"SearchBox"},{"name":"Message"},{"name":"SettingRow"},{"name":"KeyEditor"},{"name":"SideNavigation"},{"name":"WindowTile"},{"name":"DisplayPicker"},{"name":"LayoutPreview"},{"name":"OrderList"},{"name":"ThemePicker"},{"name":"EmptyState"},{"name":"GroupToolbar"},{"name":"Divider"},{"name":"DropOverlay"},{"name":"StageBar"},{"name":"UndoToast"},{"name":"TrayMenu"},{"name":"Overview"},{"name":"Settings"}]} */
(() => {
  "use strict";
  const paths = {
    search: '<path d="m21 21-4.34-4.34"/><circle cx="11" cy="11" r="8"/>',
    settings:
      '<path d="M9.671 4.136a2.34 2.34 0 0 1 4.659 0 2.34 2.34 0 0 0 3.319 1.915 2.34 2.34 0 0 1 2.33 4.033 2.34 2.34 0 0 0 0 3.831 2.34 2.34 0 0 1-2.33 4.033 2.34 2.34 0 0 0-3.319 1.915 2.34 2.34 0 0 1-4.659 0 2.34 2.34 0 0 0-3.32-1.915 2.34 2.34 0 0 1-2.33-4.033 2.34 2.34 0 0 0 0-3.831A2.34 2.34 0 0 1 6.35 6.051a2.34 2.34 0 0 0 3.319-1.915"/><circle cx="12" cy="12" r="3"/>',
    x: '<path d="M18 6 6 18"/><path d="m6 6 12 12"/>',
    monitor:
      '<rect width="20" height="14" x="2" y="3" rx="2"/><line x1="8" x2="16" y1="21" y2="21"/><line x1="12" x2="12" y1="17" y2="21"/>',
    "wand-sparkles":
      '<path d="m21.64 3.64-1.28-1.28a1.21 1.21 0 0 0-1.72 0L2.36 18.64a1.21 1.21 0 0 0 0 1.72l1.28 1.28a1.2 1.2 0 0 0 1.72 0L21.64 5.36a1.2 1.2 0 0 0 0-1.72"/><path d="m14 7 3 3"/><path d="M5 6v4"/><path d="M19 14v4"/><path d="M10 2v2"/><path d="M7 8H3"/><path d="M21 16h-4"/><path d="M11 3H9"/>',
    "columns-2": '<rect width="18" height="18" x="3" y="3" rx="2"/><path d="M12 3v18"/>',
    "columns-3":
      '<rect width="18" height="18" x="3" y="3" rx="2"/><path d="M9 3v18"/><path d="M15 3v18"/>',
    "panels-top-left":
      '<rect width="18" height="18" x="3" y="3" rx="2"/><path d="M3 9h18"/><path d="M9 21V9"/>',
    "layout-grid":
      '<rect width="7" height="7" x="3" y="3" rx="1"/><rect width="7" height="7" x="14" y="3" rx="1"/><rect width="7" height="7" x="14" y="14" rx="1"/><rect width="7" height="7" x="3" y="14" rx="1"/>',
    "panels-left-bottom":
      '<rect width="18" height="18" x="3" y="3" rx="2"/><path d="M9 3v18"/><path d="M9 15h12"/>',
    "panel-left": '<rect width="18" height="18" x="3" y="3" rx="2"/><path d="M9 3v18"/>',
    "rows-2": '<rect width="18" height="18" x="3" y="3" rx="2"/><path d="M3 12h18"/>',
    "arrow-right-left":
      '<path d="m16 3 4 4-4 4"/><path d="M20 7H4"/><path d="m8 21-4-4 4-4"/><path d="M4 17h16"/>',
    "arrow-down-up":
      '<path d="m3 16 4 4 4-4"/><path d="M7 20V4"/><path d="m21 8-4-4-4 4"/><path d="M17 4v16"/>',
    "chevron-down": '<path d="m6 9 6 6 6-6"/>',
    "chevron-up": '<path d="m18 15-6-6-6 6"/>',
    "chevron-right": '<path d="m9 18 6-6-6-6"/>',
    "grip-vertical":
      '<circle cx="9" cy="12" r="1"/><circle cx="9" cy="5" r="1"/><circle cx="9" cy="19" r="1"/><circle cx="15" cy="12" r="1"/><circle cx="15" cy="5" r="1"/><circle cx="15" cy="19" r="1"/>',
    "undo-2":
      '<path d="M9 14 4 9l5-5"/><path d="M4 9h10.5a5.5 5.5 0 0 1 5.5 5.5 5.5 5.5 0 0 1-5.5 5.5H11"/>',
    "corner-down-left": '<path d="M20 4v7a4 4 0 0 1-4 4H4"/><path d="m9 10-5 5 5 5"/>',
    keyboard:
      '<path d="M10 8h.01"/><path d="M12 12h.01"/><path d="M14 8h.01"/><path d="M16 12h.01"/><path d="M18 8h.01"/><path d="M6 8h.01"/><path d="M7 16h10"/><path d="M8 12h.01"/><rect width="20" height="16" x="2" y="4" rx="2"/>',
    layers:
      '<path d="M12.83 2.18a2 2 0 0 0-1.66 0L2.6 6.08a1 1 0 0 0 0 1.83l8.58 3.91a2 2 0 0 0 1.66 0l8.58-3.9a1 1 0 0 0 0-1.83z"/><path d="M2 12a1 1 0 0 0 .58.91l8.6 3.91a2 2 0 0 0 1.65 0l8.58-3.9A1 1 0 0 0 22 12"/><path d="M2 17a1 1 0 0 0 .58.91l8.6 3.91a2 2 0 0 0 1.65 0l8.58-3.9A1 1 0 0 0 22 17"/>',
    palette:
      '<path d="M12 22a1 1 0 0 1 0-20 10 9 0 0 1 10 9 5 5 0 0 1-5 5h-2.25a1.75 1.75 0 0 0-1.4 2.8l.3.4a1.75 1.75 0 0 1-1.4 2.8z"/><circle cx="13.5" cy="6.5" r=".5" fill="currentColor"/><circle cx="17.5" cy="10.5" r=".5" fill="currentColor"/><circle cx="6.5" cy="12.5" r=".5" fill="currentColor"/><circle cx="8.5" cy="7.5" r=".5" fill="currentColor"/>',
    info: '<circle cx="12" cy="12" r="10"/><path d="M12 16v-4"/><path d="M12 8h.01"/>',
    power: '<path d="M12 2v10"/><path d="M18.4 6.6a9 9 0 1 1-12.77.04"/>',
    check: '<path d="M20 6 9 17l-5-5"/>',
    sun: '<circle cx="12" cy="12" r="4"/><path d="M12 2v2"/><path d="M12 20v2"/><path d="m4.93 4.93 1.41 1.41"/><path d="m17.66 17.66 1.41 1.41"/><path d="M2 12h2"/><path d="M20 12h2"/><path d="m6.34 17.66-1.41 1.41"/><path d="m19.07 4.93-1.41 1.41"/>',
    moon: '<path d="M20.985 12.486a9 9 0 1 1-9.473-9.472c.405-.022.617.46.402.803a6 6 0 0 0 8.268 8.268c.344-.215.825-.004.803.401"/>',
    "app-window":
      '<rect x="2" y="4" width="20" height="16" rx="2"/><path d="M14 4v4"/><path d="M18 4v4"/><path d="M2 8h20"/>',
    "minimize-2":
      '<path d="m14 10 7-7"/><path d="M20 10h-6V4"/><path d="m3 21 7-7"/><path d="M4 14h6v6"/>',
    minus: '<path d="M5 12h14"/>',
    "refresh-cw":
      '<path d="M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/><path d="M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16"/><path d="M8 16H3v5"/>',
    "circle-check": '<circle cx="12" cy="12" r="10"/><path d="m16 9-5.5 5.5L8 12"/>',
    "image-off":
      '<line x1="2" x2="22" y1="2" y2="22"/><path d="M10.41 10.41a2 2 0 1 1-2.83-2.83"/><line x1="13.5" x2="6" y1="13.5" y2="21"/><line x1="18" x2="21" y1="12" y2="15"/><path d="M3.59 3.59A2 2 0 0 0 3 5v14a2 2 0 0 0 2 2h14c.55 0 1.052-.22 1.41-.59"/><path d="M21 15V5a2 2 0 0 0-2-2H9"/>',
    "mouse-pointer-2":
      '<path d="M13.97 15.76a3 3 0 0 1 1.8-1.8l5.71-2.08a1 1 0 0 0-.1-1.8l-17-7a1 1 0 0 0-1.3 1.3l7 17a1 1 0 0 0 1.86-.04z"/>',
    "rotate-ccw":
      '<path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/>',
    "list-restart":
      '<path d="M21 5H3"/><path d="M7 12H3"/><path d="M7 19H3"/><path d="M12 18a5 5 0 0 0 9-3 4.5 4.5 0 0 0-4.5-4.5c-1.33 0-2.54.54-3.41 1.41L11 14"/><path d="M11 10v4h4"/>',
    "move-horizontal": '<path d="m18 8 4 4-4 4"/><path d="M2 12h20"/><path d="m6 8-4 4 4 4"/>',
    copy: '<rect width="14" height="14" x="8" y="8" rx="2" ry="2"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/>',
    "folder-open":
      '<path d="m6 14 1.5-2.9A2 2 0 0 1 9.24 10H20a2 2 0 0 1 1.94 2.5l-1.54 6a2 2 0 0 1-1.95 1.5H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h3.9a2 2 0 0 1 1.69.9l.81 1.2a2 2 0 0 0 1.67.9H18a2 2 0 0 1 2 2v2"/>',
  };
  const names = [
    "Google Chrome",
    "Microsoft Excel",
    "Visual Studio Code",
    "Figma",
    "Microsoft Word",
    "文件资源管理器",
  ];
  const titles = [
    "The Alpine Journal",
    "季度财务分析.xlsx",
    "posts.ts — alpine",
    "Forma · 海报设计",
    "The Alpine Report.docx",
    "风景摄影",
  ];
  const displayNames = ["主屏幕", "副屏幕"];
  const layouts = ["自动", "等宽", "主辅", "网格"];
  const layoutIcons = ["wand-sparkles", "columns-2", "panel-left", "layout-grid"];
  const navigation = ["常规", "快捷键", "窗口排布", "活组", "外观", "关于与诊断"];
  const actions = [
    { slot: 0, label: "打开窗口总览", icon: "app-window", id: "open" },
    { slot: 4, label: "本屏选窗", icon: "monitor", id: "selectScreen" },
    { slot: 1, label: "最近两窗并排", icon: "columns-2", id: "mru" },
    { slot: 2, label: "排布当前屏幕", icon: "layout-grid", id: "screen" },
    { slot: 3, label: "撤销上次排布", icon: "undo-2", id: "undo" },
  ];
  const hotkeys = ["Ctrl+Alt+Space", "Ctrl+Alt+2", "Ctrl+Alt+1", "Ctrl+Alt+Z", ""];
  const themes = ["跟随系统", "浅色", "深色"];
  const mods = ["Ctrl", "Alt", "Shift", "Win"];
  const base = () => ({
    theme: 0,
    live: false,
    gap: 12,
    drag: true,
    modifiers: ["Shift"],
    layout: 0,
    transparency: 0,
    keys: [...hotkeys],
    enabled: hotkeys.map(Boolean),
    startup: false,
  });
  const sampleItems = () =>
    titles.map((title, id) => ({
      id,
      title,
      app: names[id],
      thumbnail: id,
      display: [2, 3, 5].includes(id) ? 1 : 0,
    }));
  const baseAssets = document.currentScript?.src
    ? new URL("../assets/", document.currentScript.src).href
    : "../../assets/";
  const resource = (path) => window.PaneSetAssets?.[path] || baseAssets + path;
  const escID = (s) => encodeURIComponent(String(s)).replaceAll("'", "%27");
  const pad = (n) => String(n).padStart(2, "0");
  const noop = () => {};
  const composing = (e) => e.isComposing || e.keyCode === 229 || e.getModifierState("AltGraph");
  const modifiers = (e) => mods.filter((_, i) => [e.ctrlKey, e.altKey, e.shiftKey, e.metaKey][i]);
  const plain = (e) => !composing(e) && !modifiers(e).length;
  function el(tag, cls = "", attrs = {}, ...children) {
    const x = document.createElement(tag);
    if (cls) x.className = cls;
    for (const [k, v] of Object.entries(attrs)) {
      if (v == null || v === false) continue;
      if (k.startsWith("on") && typeof v === "function") x.addEventListener(k.slice(2), v);
      else if (k === "disabled" || k === "hidden" || k === "checked") x[k] = v;
      else x.setAttribute(k, String(v));
    }
    x.append(...children.flat(5).filter((c) => c != null && c !== false));
    return x;
  }
  const row = (cls, ...a) => el("div", "ps-row " + cls, {}, ...a);
  const col = (cls, ...a) => el("div", "ps-col " + cls, {}, ...a);
  const txt = (s, c = "") => el("span", c, {}, s);
  const titleLine = (s, end) => row("ps-between ps-section", el("h3", "", {}, s), end);
  const surface = (c, ...a) => el("div", "ps " + c, {}, ...a);
  const titleOf = (i) => i.label || i.title;
  const svgURL = "http://www.w3.org/2000/svg";
  function svgEl(tag, attrs) {
    const x = document.createElementNS(svgURL, tag);
    for (const [k, v] of Object.entries(attrs)) x.setAttribute(k, v);
    return x;
  }
  function Icon({ name = "app-window", size = 16 } = {}) {
    const n = svgEl("svg", {
      viewBox: "0 0 24 24",
      class: "ps-icon ps-i" + size,
      focusable: "false",
      "aria-hidden": "true",
    });
    n.innerHTML = Object.hasOwn(paths, name) ? paths[name] : paths["app-window"];
    return n;
  }
  const ic = (name, size = 16) => Icon({ name, size });
  function Button({
    label = "",
    icon,
    kind = "soft",
    compact = false,
    iconOnly = false,
    disabled = false,
    pressed,
    tip,
    onClick = noop,
    id,
  } = {}) {
    const x = el(
      "button",
      "ps-btn ps-" + kind + (compact ? " ps-compact" : "") + (iconOnly ? " ps-square" : ""),
      {
        type: "button",
        "data-key": id,
        "aria-label": label,
        title: tip || (iconOnly ? label : null),
        "aria-pressed": pressed == null ? null : String(pressed),
        disabled,
        onclick: onClick,
      },
      icon ? ic(icon, iconOnly ? 18 : 16) : null,
      !iconOnly ? txt(label) : null,
    );
    return x;
  }
  const iconBtn = (icon, label, onClick, id, disabled = false) =>
    Button({ label, icon, kind: "quiet", iconOnly: true, onClick, id, disabled });
  function appIcon(item) {
    if (item.icon) return el("img", "ps-appicon", { alt: "", src: item.icon, draggable: "false" });
    if (item.thumbnail == null) return ic("app-window", 20);
    return el("img", "ps-appicon", {
      alt: "",
      src: resource("Samples/" + item.thumbnail + ".svg"),
      draggable: "false",
    });
  }
  function brand() {
    return row(
      "ps-brand",
      el("img", "ps-logo", { src: resource("Brand/PaneSet.png"), alt: "", draggable: "false" }),
      txt("PaneSet"),
    );
  }
  function Sequence({ value = 1 } = {}) {
    return el(
      "span",
      "ps-ordinal " + (value % 2 ? "ps-odd" : "ps-even") + (value >= 100 ? " ps-wide" : ""),
      { "aria-label": "顺序 " + value },
      String(value),
    );
  }
  function Shortcut({ keys = "Ctrl+Alt+Z", grouped = false } = {}) {
    const parts = keys.split("+");
    if (grouped && parts.length === 2 && parts.every(Boolean))
      return el("kbd", "ps-key ps-chord", { "aria-label": keys }, txt(parts[0]), "+", txt(parts[1]));
    return el("kbd", "ps-key", { "aria-label": keys }, keys);
  }
  function Segmented({
    label = "布局",
    options = layouts,
    icons = [],
    value = 0,
    onChange = noop,
    stack = false,
    id = "options",
  } = {}) {
    const box = el("div", "ps-segment" + (stack ? " ps-stacked" : ""), {
      role: "radiogroup",
      "aria-label": label,
    });
    function choose(i, focus) {
      value = i;
      box.querySelectorAll("button").forEach((b, j) => {
        b.setAttribute("aria-checked", String(j === i));
        b.tabIndex = j === i ? 0 : -1;
      });
      if (focus) box.children[i].focus();
      onChange(i);
    }
    options.forEach((s, i) => {
      const btn = el(
        "button",
        "ps-choice",
        {
          type: "button",
          role: "radio",
          "data-key": id + i,
          "aria-checked": String(i === value),
          tabindex: value === i ? 0 : -1,
          onclick: () => choose(i, false),
          onkeydown: (e) => {
            if (!plain(e)) return;
            const n = options.length,
              j = {
                ArrowRight: (i + 1) % n,
                ArrowDown: (i + 1) % n,
                ArrowLeft: (i + n - 1) % n,
                ArrowUp: (i + n - 1) % n,
                Home: 0,
                End: n - 1,
              }[e.key];
            if (j != null) {
              e.preventDefault();
              e.stopPropagation();
              choose(j, true);
            }
          },
        },
        icons[i] ? ic(icons[i], stack ? 20 : 16) : null,
        txt(s),
      );
      box.append(btn);
    });
    return box;
  }
  function Switch({
    label = "创建活组",
    value = true,
    onChange = noop,
    id = "linked",
    disabled = false,
  } = {}) {
    const b = el(
      "button",
      "ps-switch",
      {
        type: "button",
        role: "switch",
        "aria-label": label,
        "aria-checked": String(value),
        "data-key": id,
        disabled,
        onclick: () => {
          value = !value;
          b.setAttribute("aria-checked", String(value));
          onChange(value);
        },
      },
      txt("", "ps-knob"),
    );
    return b;
  }
  function Slider({ value = 0, onPreview = noop, onChange = noop, label = "背景透明度" } = {}) {
    let last = value,
      held = false,
      cancel = false;
    const meter = el("output", "ps-num", { "aria-live": "polite" }, value + "%");
    const slider = el("input", "ps-range", {
      type: "range",
      min: "0",
      max: "40",
      step: "1",
      value,
      "aria-label": label,
      "data-key": "alpha",
    });
    const b = iconBtn("minus", "降低透明度", () => save(last - 1), "lighter"),
      a = iconBtn("x", "提高透明度", () => save(last + 1), "darker");
    a.classList.add("ps-plus");
    function set(v) {
      v = Math.max(0, Math.min(40, v));
      slider.value = v;
      meter.textContent = v + "%";
      slider.setAttribute("aria-valuetext", v + "%");
      b.disabled = v === 0;
      a.disabled = v === 40;
      onPreview(v);
    }
    function save(v) {
      set(v);
      last = Number(slider.value);
      onChange(last);
    }
    const restore = () => {
      cancel = true;
      set(last);
    };
    slider.onpointerdown = () => {
      held = true;
      cancel = false;
    };
    slider.onpointerup = () => {
      held = false;
      if (cancel) set(last);
    };
    slider.onpointercancel = () => {
      held = false;
      restore();
    };
    slider.oninput = () => set(cancel && held ? last : Number(slider.value));
    slider.onchange = () => {
      if (cancel) {
        set(last);
        cancel = false;
      } else save(Number(slider.value));
    };
    slider.onkeydown = (e) => {
      if (e.key === "Escape" && held) {
        e.stopPropagation();
        e.preventDefault();
        restore();
      } else cancel = false;
    };
    set(value);
    return row("ps-slider", b, slider, a, meter);
  }
  function SearchBox({
    value = "",
    onChange = noop,
    onKey = noop,
    placeholder = "搜索窗口或应用",
  } = {}) {
    const f = el("input", "ps-query", {
      value,
      "aria-label": placeholder,
      placeholder,
      "data-key": "find",
      type: "text",
      spellcheck: "false",
      autocomplete: "off",
    });
    const clear = iconBtn(
      "x",
      "清空搜索",
      () => {
        f.value = "";
        change();
        f.focus();
      },
      "clear",
    );
    clear.hidden = !value;
    let editing = false;
    const change = () => {
      clear.hidden = !f.value;
      if (!editing) onChange(f.value);
    };
    f.oninput = change;
    f.addEventListener("compositionstart", () => {
      editing = true;
    });
    f.addEventListener("compositionend", () => {
      editing = false;
      change();
    });
    f.onkeydown = (e) => {
      if (editing || composing(e)) {
        e.stopPropagation();
        return;
      }
      if (plain(e) && !e.repeat && e.key === "Escape" && f.value) {
        f.value = "";
        change();
        e.stopPropagation();
        e.preventDefault();
        onKey(e);
      } else onKey(e);
    };
    const hint = Shortcut({ keys: "Ctrl+F", grouped: true });
    return row("ps-field", ic("search", 18), f, hint, clear);
  }
  function Message({
    tone = "warn",
    text = "请先打开输出，勿共享原桌面",
    action,
    onClick = noop,
  } = {}) {
    const icon = { error: "image-off", ok: "circle-check", warn: "info" }[tone] || "info";
    return el(
      "div",
      "ps-message ps-msg-" + tone,
      { role: tone === "error" ? "alert" : "status" },
      ic(icon, 18),
      txt(text),
      action ? Button({ label: action, compact: true, kind: "quiet", onClick }) : null,
    );
  }
  function SettingRow({
    label = "默认创建活组",
    description = "同组窗口一起置前，拖动中缝可联动调整大小。",
    control = Switch(),
    error = false,
  } = {}) {
    return row(
      "ps-setting-row" + (error ? " ps-error" : ""),
      col(
        "ps-setting-copy",
        txt(label, "ps-label"),
        description ? txt(description, "ps-caption") : null,
      ),
      control,
    );
  }
  function KeyEditor({
    label = "撤销上次排布",
    value = "Ctrl+Alt+Z",
    id = "undo",
    enabled = true,
    validate = () => "",
    onChange = noop,
  } = {}) {
    let capturing = false;
    const key = Button({
      label: value,
      id,
      disabled: !enabled,
      onClick: () => {
        if (capturing) finish(value);
        else {
          capturing = true;
          setKey("按下组合键…");
          msg.hidden = true;
          key.classList.add("ps-recording");
        }
      },
    });
    key.classList.add("ps-keybind");
    const msg = el("span", "ps-reason", { role: "alert", hidden: true });
    function setKey(v) {
      key.replaceChildren(Shortcut({ keys: v }));
      key.setAttribute("aria-label", label + " " + v);
    }
    function finish(v) {
      capturing = false;
      key.classList.remove("ps-recording");
      setKey(v);
    }
    key.onblur = () => finish(value);
    key.onkeydown = (e) => {
      if (!capturing) return;
      if (composing(e) || e.repeat) {
        e.preventDefault();
        e.stopPropagation();
        return;
      }
      if (e.key === "Tab" && !e.ctrlKey && !e.altKey && !e.metaKey) {
        finish(value);
        return;
      }
      e.stopPropagation();
      e.preventDefault();
      if (e.key === "Escape") {
        finish(value);
        msg.hidden = true;
        return;
      }
      if (["Control", "Alt", "Shift", "Meta"].includes(e.key)) return;
      const held = modifiers(e);
      const code = e.key === " " ? "Space" : e.key.length === 1 ? e.key.toUpperCase() : e.key;
      const next = [...held, code].join("+");
      const error = held.length ? validate(next) : "至少选择一个修饰键";
      if (error) {
        msg.hidden = false;
        msg.textContent = error;
        return;
      }
      value = next;
      msg.hidden = true;
      finish(value);
      onChange(value);
    };
    setKey(enabled ? value : "已禁用");
    return col("ps-keyeditor", key, msg);
  }
  function SideNavigation({ value = 0, onChange = noop } = {}) {
    const menu = el("nav", "ps-navigation", { "aria-label": "设置页面" });
    navigation.forEach((s, i) => {
      const b = Button({
        label: s,
        kind: "quiet",
        icon: ["settings", "keyboard", "panels-top-left", "layers", "palette", "info"][i],
        id: "nav" + i,
        onClick: () => {
          Array.from(menu.children).forEach((c, j) =>
            c.setAttribute("aria-current", i === j ? "page" : "false"),
          );
          onChange(i);
        },
      });
      if (i === value) b.setAttribute("aria-current", "page");
      menu.append(b);
    });
    return menu;
  }

  function ThemePicker({ value = 0, onChange = noop } = {}) {
    const box = Segmented({ label: "主题", id: "theme", options: themes, value, onChange });
    box.classList.add("ps-theme-picker");
    const sample = (mode) => el("span", "ps-sample", { "data-theme": mode },
      el("span", "ps-sample-top"),
      el("span", "ps-sample-windows", {}, el("i"), el("i")),
      el("span", "ps-sample-options", {}, el("i"), el("i"), el("b")),
    );
    Array.from(box.children).forEach((button, i) => {
      const screen = el("span", "ps-appearance", { "aria-hidden": "true" });
      if (i !== 2) screen.append(sample("light"));
      if (i !== 1) screen.append(sample("dark"));
      button.prepend(screen);
    });
    return box;
  }
  function previewPane(i, n, item) {
    const pane = el("div", "ps-pane " + (i % 2 ? "ps-even" : "ps-odd"));
    if (item && n <= 3) {
      pane.classList.add("ps-app-pane");
      pane.append(Sequence({value:i+1}), appIcon(item), txt(item.app, "ps-pane-index ps-elide"));
    } else {
      pane.append(txt(String(i + 1), "ps-pane-index"));
    }
    return pane;
  }
  function LayoutPreview({ items, count = items?.length ?? 2, layout = 0, display = 0 } = {}) {
    const p = el("figure", "ps-preview", {
      "aria-label": displayNames[display] + " · " + layouts[layout] + " · " + count + " 个窗口",
    });
    if (count === 0) {
      p.classList.add("ps-unset");
      p.append(txt("选择至少 2 个窗口"));
      return p;
    }
    const n = count,
      kind = layout === 0 ? (count > 3 ? 3 : 1) : layout;
    if (n === 1) p.classList.add("ps-solo");
    const mx = kind === 1 ? n : kind === 2 && n > 1 ? 2 : Math.ceil(Math.sqrt(n));
    const rows = kind === 2 && n > 1 ? n - 1 : Math.ceil(n / mx);
    if (mx > 8 || rows > 4 || n > 16) {
      const description = kind === 2 ? "1 个主窗 · " + (n - 1) + " 个辅窗" : layouts[kind] + "布局";
      p.classList.add("ps-preview-summary");
      p.append(
        el("div", "ps-pane ps-odd", {}, txt(n + " 个窗口", "ps-preview-count"), txt(description)),
      );
      return p;
    }
    p.style.setProperty(
      "--cols",
      kind === 2 && n > 1 ? "minmax(0, 2fr) minmax(0, 1fr)" : "repeat(" + Math.min(mx, n) + ", minmax(0, 1fr))",
    );
    p.style.setProperty("--rows", rows);
    p.classList.toggle("ps-main-side", kind === 2 && n > 1);
    if (n > 3) p.classList.add("ps-tiny-preview");
    if (mx > 4 || rows > 3) p.classList.add("ps-dense-preview");
    for (let i = 0; i < n; i++) {
      p.append(previewPane(i, n, items?.[i]));
    }
    return p;
  }
  function DisplayPicker({ value = 0, items = displayNames, onChange = noop } = {}) {
    const box = el("div", "ps-displays", { role: "radiogroup", "aria-label": "目标显示器" });
    function choose(i) {
      value = i;
      Array.from(box.children).forEach((b, j) => {
        b.setAttribute("aria-checked", String(i === j));
        b.tabIndex = i === j ? 0 : -1;
      });
      box.children[i].focus();
      onChange(i);
    }
    items.forEach((label, i) => {
      const button = el(
        "button",
        "ps-display",
        {
          type: "button",
          role: "radio",
          tabindex: i === value ? 0 : -1,
          "data-key": "display" + i,
          "aria-checked": String(i === value),
          onclick: () => choose(i),
          onkeydown: (e) => {
            if (!plain(e)) return;
            if (!["ArrowRight", "ArrowDown", "ArrowLeft", "ArrowUp"].includes(e.key)) return;
            e.stopPropagation();
            e.preventDefault();
            choose(
              (i + items.length + (["ArrowDown", "ArrowRight"].includes(e.key) ? 1 : -1)) %
                items.length,
            );
          },
        },
        el("span", "ps-screen", {}, String(i + 1)),
        txt(label),
        ic("check", 14),
      );
      box.append(button);
    });
    return box;
  }
  const graphemes = new Intl.Segmenter("zh", { granularity: "grapheme" });
  const splitTitle = (s) => Array.from(graphemes.segment(s), (part) => part.segment);
  function sharedLength(left, right) {
    let n = 0;
    while (n < left.length && left[n] === right?.[n]) n++;
    return n;
  }
  function shortTitle(parts, shared) {
    if (parts.length <= 14) return;
    const title = parts.join(""),
      head = parts.slice(0, 4).join("").trimEnd(),
      ext = title.match(/\.[a-z0-9]{1,6}$/i)?.[0] || "";
    if (shared < 5) {
      if (parts.length <= 28) return;
      return parts.slice(0, 6).join("") + "…" + parts.slice(-8).join("");
    }
    const before = parts.slice(0, shared).join(""),
      mark = before.search(/[·|—–/\\：:][^·|—–/\\：:]*$/);
    if (mark !== -1) {
      const suffix = title.slice(mark + 1).trimStart();
      if (splitTitle(suffix).length <= 9) {
        const lead = title.slice(0, mark).trimEnd().replace(/(?:（[^（）]*）|\([^()]*\)|【[^【】]*】)$/, "");
        return splitTitle(lead).slice(0, 6).join("").trimEnd() + "…" + suffix;
      }
    }
    const version = /第[0-9]{1,8}版/g;
    for (const hit of title.matchAll(version)) {
      if (hit.index <= before.length && before.length < hit.index + hit[0].length)
        return head + "…" + hit[0] + ext;
    }
    const left = Math.max(4, shared - 2),
      right = Math.min(parts.length, left + 7);
    return head + "…" + parts.slice(left, right).join("") + (right < parts.length ? "…" : "");
  }
  function discriminate(items) {
    const byApp = new Map();
    for (const item of items) {
      if (!byApp.has(item.app)) byApp.set(item.app, new Map());
      const group = byApp.get(item.app);
      if (!group.has(item.title)) group.set(item.title, splitTitle(item.title));
    }
    for (const group of byApp.values()) {
      const names = [...group.keys()].sort();
      let previous = 0;
      names.forEach((name, i) => {
        const parts = group.get(name),
          next = sharedLength(parts, group.get(names[i + 1]));
        group.set(name, shortTitle(parts, Math.max(previous, next)));
        previous = next;
      });
    }
    return items.map((item) => ({
      ...item,
      label: item.label || byApp.get(item.app).get(item.title),
    }));
  }
  function WindowTile({ item = sampleItems()[0], order = 0, onClick = noop, onKey = noop } = {}) {
    const b = el("button", "ps-tile", {
      "aria-label": item.app + " · " + item.title + (order ? " · 顺序 " + order : ""),
      "aria-pressed": String(!!order),
      type: "button",
      title: item.reason || item.title,
      "data-key": "tile" + escID(item.id),
      onclick: () => onClick(item.id),
      disabled: !!item.reason,
      onkeydown: onKey,
    });
    if (order) b.classList.add(order % 2 ? "ps-odd" : "ps-even");
    const image = el("span", "ps-thumbnail", { "aria-hidden": "true" });
    if (item.src) {
      image.append(el("img", "ps-source", { src: item.src, alt: "", draggable: "false" }));
    } else if (item.thumbnail != null) {
      const index = item.thumbnail,
        row = Math.floor(index / 2),
        y = [0, 356, 664][row],
        h = [355, 307, 359][row];
      image.style.backgroundSize = "200% " + 102400 / h + "%";
      image.style.backgroundImage = 'url("' + resource("Samples/windows.png") + '")';
      image.style.backgroundPosition = (index % 2) * 100 + "% " + (100 * y) / (1024 - h) + "%";
    } else image.append(ic("image-off", 24));
    if (order) image.append(Sequence({ value: order }));
    b.append(
      image,
      row(
        "ps-titlebar",
        appIcon(item),
        col(
          "ps-window-copy",
          txt(titleOf(item), "ps-title"),
          txt(item.reason || item.app, "ps-caption"),
        ),
        txt(String((item.display || 0) + 1), "ps-screen ps-screen-mini"),
      ),
    );
    return b;
  }
  function OrderList({ items = sampleItems().slice(0, 2), onChange = noop } = {}) {
    const box = el("ol", "ps-order", { "aria-label": "已选窗口的排布顺序" });
    function change(i, to, focus) {
      const next = items.slice(),
        [entry] = next.splice(i, 1);
      if (to !== null) next.splice(to, 0, entry);
      items = next;
      draw();
      onChange(next, focus);
      if (box.isConnected && focus) box.querySelector('[data-key="' + focus + '"]')?.focus();
    }
    function draw() {
      box.replaceChildren();
      for (const [i, item] of items.entries()) {
        const id = escID(item.id),
          key = "item" + id;
        const jump = (by) => {
          if (i + by >= 0 && i + by < items.length) change(i, i + by, key);
        };
        const middle = el(
          "button",
          "ps-mover",
          {
            "data-key": key,
            type: "button",
            title: item.title + " · Alt+↑ / Alt+↓ 调整顺序",
            "aria-label": "第 " + (i + 1) + " 个窗口，" + item.title + "，Alt 加方向键调整顺序",
            onkeydown: (e) => {
              if (composing(e) || modifiers(e).join() !== "Alt") return;
              if (["ArrowDown", "ArrowUp"].includes(e.key)) {
                e.preventDefault();
                e.stopPropagation();
                if (!e.repeat) jump(e.key === "ArrowDown" ? 1 : -1);
              }
            },
            onclick: () => jump(i === items.length - 1 ? -1 : 1),
          },
          appIcon(item),
          txt(titleOf(item), "ps-elide"),
        );
        const entry = el(
          "li",
          "ps-row ps-entry",
          { "data-id": id },
          Sequence({ value: i + 1 }),
          middle,
          iconBtn("chevron-up", "上移 " + item.title, () => jump(-1), "up" + id, i === 0),
          iconBtn(
            "chevron-down",
            "下移 " + item.title,
            () => jump(1),
            "down" + id,
            i === items.length - 1,
          ),
          iconBtn(
            "x",
            "移除 " + item.title,
            () =>
              change(
                i,
                null,
                items.length > 1 ? "item" + escID((items[i + 1] || items[i - 1]).id) : null,
              ),
            "remove" + id,
          ),
        );
        box.append(entry);
      }
      if (!items.length) box.append(el("li", "ps-hint", {}, "勾选窗口后，在这里调整顺序"));
    }
    draw();
    return box;
  }

  function EmptyState({ kind = "start", onAction } = {}) {
    const search = kind === "search",
      limited = kind === "display";
    const title = search
      ? "没有匹配的窗口"
      : limited
        ? "目标屏幕上没有可排布的窗口"
        : "还没有可排布的窗口";
    const note = search
      ? "试试更短的名称，或按 Esc 清空搜索。"
      : limited
        ? "可以从其他屏幕选择窗口，排布时仍保留当前目标。"
        : "打开两份文档或两个应用，再刷新窗口列表。";
    const scene = el("div", "ps-empty-icon", { "aria-hidden": "true" },
      ic(search ? "search" : limited ? "monitor" : "panels-top-left", 28));
    const action = onAction
      ? Button({
          label: search ? "清空搜索" : limited ? "显示全部屏幕" : "刷新窗口",
          kind: "outline",
          icon: search ? "x" : limited ? "monitor" : "refresh-cw",
          onClick: () => onAction(kind),
        })
      : null;
    return col("ps-empty", scene, txt(title, "ps-heading"), txt(note, "ps-muted"), action);
  }

  function Overview({
    items = sampleItems(),
    selected = [0, 1],
    settings = base(),
    display = 0,
    layout = settings.layout,
    live = settings.live,
    stage = true,
    onAction = noop,
  } = {}) {
    const entries = discriminate(items);
    let scope = 0,
      expand = false,
      phrase = "",
      cursor = 0,
      manual = selected.length > 1,
      order = selected.filter((id) => entries.some((i) => i.id === id && !i.reason));
    const host = surface("ps-hud ps-paper");
    host.setAttribute("aria-label", "窗口总览");
    host.tabIndex = -1;
    const side = col("ps-rail"),
      board = el("div", "ps-board", { "aria-label": "窗口列表" });
    const signal = el("span", "ps-offscreen", { role: "status" });
    const visible = () =>
      entries.filter(
        (i) =>
          (!i.minimized || expand) &&
          (!scope || i.display === display) &&
          (i.title + " " + i.app).toLowerCase().includes(phrase.trim().toLowerCase()),
      );
    const current = () => order.map((id) => entries.find((i) => i.id === id));
    const search = SearchBox({
      onChange: (v) => {
        phrase = v;
        cursor = 0;
        board.scrollTop = 0;
        drawBoard();
      },
      onKey: (e) => {
        if (e.key === "Escape" && e.defaultPrevented) focusCursor();
        if (plain(e) && e.key === "ArrowDown") {
          e.preventDefault();
          board.querySelector("button:not([disabled])")?.focus();
        }
      },
    });
    const input = search.querySelector("input");
    const columns = () => getComputedStyle(board).gridTemplateColumns.split(" ").length;
    const keysets = { 1: "ASDFJK", 2: "QWASZX", 3: "QWEASD", 4: "QWERASDF" };
    const shortcuts = new Map();
    function updateKeys() {
      shortcuts.clear();
      if (!host.isConnected) return;
      const keys = phrase || document.activeElement === input ? "" : keysets[columns()] || "";
      const bounds = board.getBoundingClientRect();
      const clip = body.getBoundingClientRect();
      const top = Math.max(bounds.top, clip.top, 0);
      const bottom = Math.min(bounds.bottom, clip.bottom, innerHeight);
      let slot = 0;
      for (const tile of board.querySelectorAll(".ps-tile")) {
        if (slot === keys.length) break;
        const r = tile.getBoundingClientRect();
        if (r.top < top) continue;
        if (r.bottom > bottom) break;
        if (!tile.disabled) shortcuts.set(keys[slot], tile);
        slot++;
      }
      for (const tile of board.querySelectorAll("[aria-keyshortcuts]")) {
        if (shortcuts.get(tile.getAttribute("aria-keyshortcuts")) === tile) continue;
        tile.removeAttribute("aria-keyshortcuts");
        tile.querySelector(".ps-key").remove();
      }
      for (const [keys, tile] of shortcuts) {
        if (tile.getAttribute("aria-keyshortcuts") === keys) continue;
        tile.setAttribute("aria-keyshortcuts", keys);
        tile.querySelector(".ps-thumbnail").append(Shortcut({ keys }));
      }
    }
    const viewport = new IntersectionObserver(updateKeys, { threshold: [0, 0.5, 1] });
    new ResizeObserver(updateKeys).observe(board);
    host.addEventListener("scroll", (event) => {
      updateKeys();
      if (event.target !== board || !board.contains(document.activeElement)) return;
      const current = document.activeElement.getBoundingClientRect();
      const viewport = board.getBoundingClientRect();
      if (current.top >= viewport.top && current.bottom <= viewport.bottom) return;
      shortcuts.values().next().value?.focus({ preventScroll: true });
    }, true);
    input.addEventListener("focus", updateKeys);
    input.addEventListener("blur", updateKeys);
    const choices = Segmented({
      label: "显示范围",
      id: "scope",
      options: ["全部屏幕", "仅目标屏"],
      onChange: (v) => {
        scope = v;
        drawBoard();
      },
    });
    const count = txt("", "ps-amount");
    const toggle = Button({
      label: "已最小化的窗口",
      icon: "chevron-down",
      kind: "quiet",
      id: "minimized",
      onClick: () => {
        expand = !expand;
        toggle.setAttribute("aria-expanded", String(expand));
        drawBoard();
      },
    });
    toggle.setAttribute("aria-expanded", "false");
    toggle.hidden = !items.some((i) => i.minimized);
    function apply(key) {
      const y = board.scrollTop,
        oy = side.querySelector(".ps-order")?.scrollTop || 0;
      drawBoard();
      drawSide();
      board.scrollTop = y;
      side.querySelector(".ps-order").scrollTop = oy;
      if (key) {
        const target = host.querySelector('[data-key="' + key + '"]');
        if (target && !target.disabled) {
          target.focus({ preventScroll: true });
          target.scrollIntoView({ block: "nearest", inline: "nearest" });
        }
      }
      updateKeys();
      if (entry) entry.disabled = !order.length;
      signal.textContent =
        "已选 " +
        order.length +
        " 个窗口，" +
        displayNames[display] +
        "，" +
        layouts[layout] +
        "布局";
    }
    function select(id, continueSearch) {
      manual = true;
      order = order.includes(id) ? order.filter((k) => k !== id) : order.concat([id]);
      cursor = visible().findIndex((i) => i.id === id);
      if (continueSearch) {
        input.value = "";
        input.dispatchEvent(new Event("input", { bubbles: true }));
        apply("find");
        return;
      }
      apply("tile" + escID(id));
    }
    function quick(n) {
      manual = true;
      order = visible()
        .filter((i) => !i.reason)
        .slice(0, n)
        .map((i) => i.id);
      apply("quick" + n);
    }
    function commit(type, items) {
      if (items.length >= (type === "stage" ? 1 : 2))
        onAction(type, { items, order: items.map((i) => i.id), layout, display, live });
    }
    function updateArrange() {
      const button = side.querySelector('[data-key="arrange"]');
      if (!button) return;
      const match = phrase.trim() ? visible()[cursor] : null;
      const blocked = phrase.trim() && (!match || !order.includes(match.id));
      button.disabled = order.length < 2 || Boolean(blocked);
      const label = order.length < 2
        ? "选择至少 2 个窗口"
        : blocked
          ? (match ? "先勾选搜索结果" : "没有匹配的窗口")
          : live ? "排布并创建活组" : "排布 " + order.length + " 个窗口";
      button.firstElementChild.textContent = label;
      button.setAttribute("aria-label", label);
    }
    function drawBoard() {
      const list = visible();
      count.textContent = String(list.length);
      if (!list[cursor] || list[cursor].reason) cursor = list.findIndex((i) => !i.reason);
      updateArrange();
      viewport.disconnect();
      board.replaceChildren();
      if (!list.length) {
        const kind = phrase.trim() ? "search" : scope ? "display" : "start";
        board.append(
          EmptyState({
            kind,
            onAction: (reason) => {
              if (reason === "search") search.querySelector('[data-key="clear"]').click();
              else if (reason === "display") choices.querySelector('[data-key="scope0"]').click();
              else onAction("refresh");
            },
          }),
        );
        return;
      }
      list.forEach((item, i) => {
        const b = WindowTile({
          item,
          order: order.indexOf(item.id) + 1,
          onClick: (id) => select(id, false),
          onKey: (e) => {
            if (!plain(e)) return;
            const cols = columns();
            const by = { ArrowUp: -cols, ArrowDown: cols, ArrowLeft: -1, ArrowRight: 1 }[e.key];
            if (!by) return;
            e.preventDefault();
            e.stopPropagation();
            let j = i + by;
            while (list[j]?.reason) j += by;
            if (!list[j]) return;
            board.children[j].focus();
          },
        });
        b.tabIndex = i === cursor ? 0 : -1;
        b.onfocus = () => {
          if (i === cursor) return;
          board.children[cursor].tabIndex = -1;
          cursor = i;
          b.tabIndex = 0;
          updateArrange();
        };
        board.append(b);
        viewport.observe(b);
      });
      updateKeys();
    }
    function drawSide() {
      const displayBox = col(
        "ps-block",
        titleLine("目标显示器"),
        DisplayPicker({
          value: display,
          onChange: (v) => {
            display = v;
            apply("display" + v);
          },
        }),
      );
      const preview = LayoutPreview({ items: current(), layout, display });
      const layoutsBox = col(
        "ps-block",
        titleLine("布局", txt(settings.gap + " px 间距", "ps-caption")),
        Segmented({
          label: "布局",
          id: "layout",
          options: layouts,
          icons: layoutIcons,
          stack: true,
          value: layout,
          onChange: (v) => {
            layout = v;
            apply("layout" + v);
          },
        }),
        preview,
      );
      const rotate = Button({
        label: order.length > 2 ? "轮换" : "交换",
        icon: "arrow-right-left",
        compact: true,
        kind: "quiet",
        id: "rotate",
        disabled: order.length < 2,
        onClick: () => {
          manual = true;
          order = [...order.slice(1), order[0]];
          apply("rotate");
        },
      });
      const sequence = col(
        "ps-block ps-sequence",
        titleLine("已选窗口  " + order.length, rotate),
        OrderList({
          items: current(),
          onChange: (next, key) => {
            manual = true;
            order = next.map((i) => i.id);
            apply(key || "find");
          },
        }),
      );
      const group = row(
        "ps-between ps-live",
        row("ps-row-label", ic("layers", 18), txt("创建活组")),
        Switch({
          value: live,
          onChange: (v) => {
            live = v;
            apply("linked");
          },
        }),
      );
      const arrange = Button({
        kind: "main",
        id: "arrange",
        onClick: () => commit("arrange", current()),
      });
      arrange.append(ic("corner-down-left", 18));
      side.replaceChildren(displayBox, layoutsBox, sequence, group, arrange);
      updateArrange();
    }
    const recents = [2, 3].map((n) => Button({
      label: "最近 " + n + " 窗", kind: "quiet", id: "quick" + n, onClick: () => quick(n),
    }));
    const left = col(
      "ps-overview-main",
      row("ps-between ps-window-line", row("ps-section", el("h3", "", {}, "窗口"), count), choices),
      board,
      toggle,
    );
    const top = row(
      "ps-bar ps-between",
      brand(),
      search,
      row("ps-recents", ...recents),
      row(
        "ps-actions",
        stage
          ? Button({
              label: "演示所选窗口",
              tip: "演示所选窗口",
              iconOnly: true,
              icon: "monitor",
              kind: "quiet",
              id: "stage",
              onClick: () => commit("stage", current()),
            })
          : null,
        iconBtn("settings", "设置", () => onAction("settings"), "settings"),
        iconBtn("x", "关闭窗口总览", () => onAction("close"), "close"),
      ),
    );
    const foot = row(
      "ps-footer ps-between",
      row(
        "ps-row-label",
        Button({
          label: "撤销上次排布",
          icon: "undo-2",
          kind: "quiet",
          id: "undo",
          onClick: () => onAction("undo"),
        }),
        settings.enabled[3] ? Shortcut({ keys: settings.keys[3] }) : null,
      ),
      row("ps-hints"),
    );
    const hints = foot.querySelector(".ps-hints");
    function hintRow(alt = false) {
      const search = document.activeElement === input;
      const list = alt
        ? [["L", "范围"], ["M", "切屏"], ["G", "活组"], ["S", "轮换"], ["↑↓", "排序"], ["0–3", "自动 / 等宽 / 主辅 / 网格"]]
        : search
          ? [["↓", "进入列表"], ["Shift+Enter", "勾选后继续"], ["Esc", "返回"]]
          : [["↑↓←→", "移动"], ["Space", "勾选"], ["Alt", "按住查看快捷键"], ["Esc", "收起"]];
      hints.replaceChildren(...list.map(([keys, label]) => row("ps-hint-pair", Shortcut({ keys, grouped: true }), txt(label))));
    }
    hintRow();
    input.addEventListener("focus", () => hintRow());
    input.addEventListener("blur", () => hintRow());
    host.addEventListener("keyup", (e) => {
      if (e.key === "Alt") hintRow();
    });
    host.addEventListener("focusout", (e) => {
      if (!host.contains(e.relatedTarget)) hintRow();
    });
    const body = row("ps-body", left, side);
    host.append(top, body, foot, signal);
    const entry = host.querySelector('[data-key="stage"]');
    function focusCursor() {
      const tile = board.querySelector(".ps-tile[tabindex='0']");
      (tile || host).focus({ preventScroll: true });
      tile?.scrollIntoView({ block: "nearest", inline: "nearest" });
    }
    function command(key, editing) {
      const target = host.querySelector('[data-key="' + key + '"]');
      if (!target || target.disabled) return;
      target.click();
      if (editing) input.focus();
      else focusCursor();
    }
    host.addEventListener("keydown", (e) => {
      if (e.defaultPrevented) return;
      const key = e.key.toUpperCase();
      const mod = modifiers(e).join("+");
      const editing = e.target === input;
      const tile = e.target.closest(".ps-tile");
      const selecting = editing || tile || e.target === host;
      const activate = e.key === "Enter" || e.key === " ";
      if (composing(e) || e.repeat) {
        if (activate && !editing) e.preventDefault();
        return;
      }
      if (mod === "Ctrl" && key === "F") {
        e.preventDefault();
        input.focus();
        input.select();
        return;
      }
      if (!mod && e.key === "Escape") {
        e.preventDefault();
        if (phrase) {
          search.querySelector('[data-key="clear"]').click();
          focusCursor();
        } else if (editing) focusCursor();
        else onAction("close");
        return;
      }
      if (mod === "Alt" && key === "ALT") {
        e.preventDefault();
        hintRow(true);
        return;
      }
      if (mod === "Alt") {
        const action = {
          L: "scope" + (1 - scope),
          M: "display" + (1 - display),
          G: "linked",
          S: "rotate",
        }[key];
        if (action || /^[0-3]$/.test(key)) {
          e.preventDefault();
          command(action || "layout" + key, editing);
          return;
        }
        if (selecting && ["ArrowUp", "ArrowDown"].includes(e.key)) {
          e.preventDefault();
          const selected = visible()[cursor];
          if (selected) command((e.key === "ArrowUp" ? "up" : "down") + escID(selected.id), editing);
          return;
        }
      }
      if (selecting && e.key === "Enter") {
        e.preventDefault();
        if (mod === "Shift") {
          const match = visible()[cursor];
          if (match && !match.reason && (!editing || phrase.trim())) select(match.id, true);
          return;
        }
        if (mod === "Ctrl" && !manual && !editing && !phrase && !scope) {
          commit("arrange", entries.filter((i) => !i.reason && !i.minimized).slice(0, 2));
          return;
        }
        if (!mod) side.querySelector('[data-key="arrange"]').click();
        return;
      }
      if (mod && activate && !editing) e.preventDefault();
      if (mod || editing || phrase || key.length !== 1) return;
      updateKeys();
      const target = shortcuts.get(key);
      if (!target) return;
      e.preventDefault();
      target.click();
    });
    apply(null);
    return host;
  }

  function GroupToolbar({ count = 2, sync = false, eligible = true, onAction = noop } = {}) {
    const hint = txt(count + " 个窗口", "ps-toolbar-hint");
    const grip = el(
      "button",
      "ps-gt-grip",
      { type: "button", title: "拖动工具条，方向键可微调", "aria-label": "移动工具条" },
      ic("grip-vertical"),
    );
    const bar = surface("ps-toolbar ps-row", grip, hint);
    let origin,
      dx = 0,
      dy = 0;
    function move(x, y) {
      const r = bar.getBoundingClientRect(),
        parent = (bar.offsetParent || document.documentElement).getBoundingClientRect();
      const bound = (v, l, h) => Math.min(Math.max(v, l), Math.max(h, l));
      dx = bound(x, dx + parent.left - r.left, dx + parent.right - r.right);
      dy = bound(y, dy + parent.top - r.top, dy + parent.bottom - r.bottom);
      bar.style.transform = "translate(" + dx + "px," + dy + "px)";
    }
    grip.onpointerdown = (e) => {
      origin = [e.clientX - dx, e.clientY - dy, dx, dy];
      grip.setPointerCapture(e.pointerId);
    };
    grip.onpointermove = (e) => {
      if (origin) move(e.clientX - origin[0], e.clientY - origin[1]);
    };
    grip.onpointerup = () => {
      origin = null;
    };
    function cancel() {
      if (origin) move(origin[2], origin[3]);
      origin = null;
    }
    grip.onpointercancel = cancel;
    grip.onkeydown = (e) => {
      if (e.key === "Escape" && origin) {
        e.stopPropagation();
        cancel();
      }
      const step = e.shiftKey ? 10 : 1,
        by = {
          ArrowUp: [0, -step],
          ArrowDown: [0, step],
          ArrowLeft: [-step, 0],
          ArrowRight: [step, 0],
        }[e.key];
      if (by) {
        e.preventDefault();
        move(dx + by[0], dy + by[1]);
      }
    };
    for (const [id, icon, label] of [
      ["sync", "arrow-down-up", eligible ? "同步滚动" : "暂不支持"],
      ["swap", "arrow-right-left", "交换位置"],
      ["dissolve", "x", "解散并恢复"],
    ]) {
      const b = iconBtn(
        icon,
        label,
        () => {
          if (id === "sync") {
            sync = !sync;
            b.setAttribute("aria-pressed", String(sync));
            hint.textContent = sync ? "关闭同步" : "同步滚动";
          }
          onAction(id, sync);
        },
        id,
        id === "sync" && !eligible,
      );
      if (id === "sync") b.setAttribute("aria-pressed", String(sync));
      b.onmouseenter = b.onfocus = () => {
        hint.textContent = id === "sync" && sync ? "关闭同步" : label;
      };
      b.onmouseleave = b.onblur = () => {
        hint.textContent = count + " 个窗口";
      };
      bar.append(b);
    }
    return bar;
  }
  function Divider({ value = 50, min = 20, max = 80, onChange = noop } = {}) {
    const line = el("div", "ps-divider", {
      role: "separator",
      "aria-orientation": "vertical",
      "aria-label": "窗口比例",
      tabIndex: 0,
      "aria-valuemin": min,
      "aria-valuemax": max,
    });
    const readout = el("output", "ps-ratio");
    const frame = surface("ps-split", previewPane(0, 2, false), line, previewPane(1, 2, false));
    line.append(el("span", "ps-handle"), readout);
    let before = null;
    function update(v) {
      value = Math.max(min, Math.min(max, Math.round(v)));
      frame.style.setProperty("--leading", value + "%");
      line.setAttribute("aria-valuenow", value);
      line.setAttribute("aria-valuetext", value + "% 比 " + (100 - value) + "%");
      readout.textContent = value + "%  /  " + (100 - value) + "%";
      line.classList.toggle("ps-limit", value === min || value === max);
    }
    const revert = () => {
      if (before != null) update(before);
      before = null;
    };
    line.onpointerdown = (e) => {
      line.focus();
      before = value;
      line.setPointerCapture(e.pointerId);
    };
    line.onpointermove = (e) => {
      if (before == null) return;
      const r = frame.getBoundingClientRect();
      update((100 * (e.clientX - r.left)) / r.width);
    };
    line.onpointerup = () => {
      if (before != null) onChange(value);
      before = null;
    };
    line.onpointercancel = revert;
    line.ondblclick = () => {
      update(50);
      onChange(value);
    };
    line.onkeydown = (e) => {
      if (e.key === "Escape" && before != null) {
        e.stopPropagation();
        revert();
        return;
      }
      const v = { ArrowRight: value + 1, ArrowLeft: value - 1, Home: min, End: max }[e.key];
      if (v == null) return;
      e.preventDefault();
      update(v);
      onChange(value);
    };
    update(value);
    return frame;
  }
  const dropTemplates = [
    { name: "等宽", columns: "1fr 1fr", zones: ["左半屏", "右半屏"] },
    { name: "主辅", columns: "2fr 1fr", zones: ["左侧主窗", "右侧辅窗"] },
    { name: "网格", columns: "1fr 1fr", zones: ["左上", "右上", "左下", "右下"] },
    { name: "三列", columns: "1fr 1fr 1fr", zones: ["左列", "中列", "右列"] },
    { name: "上下", columns: "1fr", zones: ["上半屏", "下半屏"] },
    { name: "辅主", columns: "1fr 2fr", zones: ["左侧辅窗", "右侧主窗"] },
  ];
  function DropOverlay({
    required = ["Shift"],
    held = ["Shift"],
    value = 0,
    onChange = noop,
  } = {}) {
    const matches = (pressed) =>
      required.length > 0 &&
      required.every((key) => pressed.includes(key) && mods.includes(key)) &&
      pressed.every((key) => required.includes(key));
    const root = surface("ps-drop");
    if (!matches(held)) {
      root.hidden = true;
      return root;
    }
    root.tabIndex = -1;
    const fields = el("div", "ps-fields");
    const digits = !required.includes("Win");
    let template = 0, wheel = 0, pointer = null;
    const picker = Segmented({
      label: "投放模板",
      id: "drop",
      options: dropTemplates.map(({ name }, i) => (digits ? i + 1 + " " + name : name)),
      onChange: (index) => {
        template = index;
        wheel = 0;
        draw();
        hitTest();
      },
    });
    for (const button of picker.children) {
      button.onpointerenter = () => {
        if (button.getAttribute("aria-checked") === "false") button.click();
      };
    }
    function choose(i) {
      if (value === i) return;
      value = i;
      [...fields.children].forEach((b, j) => {
        b.setAttribute("aria-pressed", String(i === j));
        b.lastElementChild.hidden = i !== j;
      });
      if (i >= 0) onChange(i);
    }
    function hitTest() {
      const zone = pointer && document.elementFromPoint(pointer.x, pointer.y)?.closest(".ps-zone");
      choose(Array.from(fields.children).indexOf(zone));
    }
    function draw() {
      const { columns, zones } = dropTemplates[template];
      if (fields.contains(document.activeElement)) root.focus({ preventScroll: true });
      fields.style.gridTemplateColumns = columns;
      fields.replaceChildren(...zones.map((label, i) => el(
        "button",
        "ps-zone",
        {
          "aria-pressed": String(value === i),
          type: "button",
          "aria-label": label,
          onfocus: () => choose(i),
          onclick: () => choose(i),
        },
        txt(pad(i + 1), "ps-zone-number"),
        txt(label, "ps-heading"),
        el("span", "ps-zone-note", { hidden: i !== value }, "松开鼠标投放"),
      )));
    }
    root.onpointermove = (e) => {
      pointer = { x: e.clientX, y: e.clientY };
      hitTest();
    };
    root.onpointerleave = () => {
      pointer = null;
      choose(-1);
    };
    root.onkeydown = (e) => {
      if (!digits || composing(e) || !matches(modifiers(e))) return;
      if (!/^(Digit|Numpad)[1-6]$/.test(e.code)) return;
      e.preventDefault();
      if (!e.repeat) picker.children[Number(e.code.at(-1)) - 1].click();
    };
    root.addEventListener("wheel", (e) => {
      if (e.getModifierState("AltGraph") || !matches(modifiers(e))) return;
      e.preventDefault();
      const delta = Math.abs(e.deltaY) >= Math.abs(e.deltaX) ? e.deltaY : e.deltaX;
      if (delta * wheel < 0) wheel = 0;
      wheel += delta * [window.devicePixelRatio, 32, 240][e.deltaMode];
      if (Math.abs(wheel) < 72) return;
      const n = dropTemplates.length;
      picker.children[(template + Math.sign(wheel) + n) % n].click();
    }, { passive: false });
    draw();
    root.append(
      picker,
      fields,
      row(
        "ps-drop-line",
        Shortcut({ keys: required.join("+") }),
        txt(digits ? "按住修饰键，用 1 至 6 或滚轮切换模板" : "含 Win 时仅用滚轮或划过模板切换"),
      ),
    );
    return root;
  }
  function StageBar({
    allowed = 2,
    hidden = ["文档 3", "浏览器窗口", "文件夹"],
    blocked = 0,
    active = false,
    pending = false,
    excluded = true,
    onAction = noop,
  } = {}) {
    const root = surface("ps-stage ps-col");
    let index = 0;
    hidden = hidden.slice();
    function draw(key) {
      const total = hidden.length;
      const first = txt(
        pending ? "待恢复 · " + total + " 个窗口" : "演示中 · 放行 " + allowed + " · 隐藏 " + total,
        "ps-label",
      );
      const output = Button({
        label: active ? "关闭输出" : "打开输出",
        kind: "main",
        compact: true,
        id: "output",
        disabled: pending || !allowed,
        onClick: () => {
          active = !active;
          onAction("output", active);
          draw("output");
        },
      });
      const leave = Button({
        label: pending ? "重试恢复" : "退出演示",
        compact: true,
        id: "leave",
        onClick: () => onAction(pending ? "retry" : "exit"),
      });
      const fold = Button({
        label: "收起",
        compact: true,
        kind: "quiet",
        id: "fold",
        onClick: () => onAction("fold"),
      });
      const bar = row("ps-stage-head", first, output, leave, fold);
      function browse(d, key) {
        index = (index + d + total) % total;
        draw(key);
      }
      let middle;
      if (pending || !total)
        middle = txt(
          pending ? "请重试恢复其余窗口，再开始新的演示。" : "当前没有隐藏窗口",
          "ps-stage-label",
        );
      else
        middle = row(
          "ps-stage-middle",
          iconBtn("chevron-right", "上一个隐藏窗口", () => browse(-1, "prev"), "prev"),
          el(
            "span",
            "ps-stage-name",
            { title: excluded ? hidden[index] : null },
            excluded ? hidden[index] : "隐藏窗口 " + (index + 1),
          ),
          txt(index + 1 + " / " + total, "ps-num"),
          iconBtn("chevron-right", "下一个隐藏窗口", () => browse(1, "next"), "next"),
          Button({
            label: "放行",
            compact: true,
            id: "release",
            onClick: () => {
              const released = hidden.splice(index, 1)[0];
              allowed++;
              index = Math.max(0, Math.min(index, hidden.length - 1));
              onAction("release", released);
              draw(hidden.length ? "release" : "output");
            },
          }),
        );
      const risk = pending
        ? "仍有窗口未恢复"
        : blocked
          ? blocked + " 个窗口无法隐藏"
          : !excluded
            ? "控制栏可能被录入画面"
            : "";
      const note = pending
        ? "输出已停止"
        : active
          ? "仅共享「PaneSet 演示输出」窗口"
          : "请先打开输出，勿共享原桌面";
      root.replaceChildren(
        bar,
        middle,
        Message({
          tone: risk ? "error" : active ? "ok" : "warn",
          text: [risk, note].filter(Boolean).join("。"),
        }),
      );
      if (key) root.querySelector('[data-key="' + key + '"]')?.focus();
    }
    if (pending || !allowed) active = false;
    draw();
    return root;
  }
  function UndoToast({ count = 2, display = "主屏幕", onAction = noop, valid = true } = {}) {
    const root = surface("ps-toast ps-row");
    const message = el(
      "span",
      "ps-toast-copy",
      { role: "status" },
      "已将 " + count + " 个窗口排布到" + display,
    );
    const dismiss = iconBtn(
      "x",
      "关闭提示",
      () => {
        root.hidden = true;
        onAction("dismiss");
      },
      "dismiss",
    );
    root.append(ic("circle-check", 18), message);
    if (valid)
      root.append(
        Button({
          label: "撤销",
          kind: "quiet",
          compact: true,
          icon: "undo-2",
          id: "undo",
          onClick: () => {
            if (!valid) return;
            valid = false;
            message.textContent = "已撤销本次排布";
            root.querySelector('[data-key="undo"]')?.remove();
            dismiss.focus();
            onAction("undo");
          },
        }),
      );
    root.append(dismiss);
    return root;
  }
  function TrayMenu({
    settings = base(),
    history = ["2 个窗口 · 主屏幕", "3 个窗口 · 副屏幕"],
    conflict = false,
    onAction = noop,
  } = {}) {
    const panel = surface("ps-tray ps-col ps-paper", row("ps-tray-brand", brand()));
    if (conflict)
      panel.append(Message({ tone: "warn", text: "部分全局快捷键冲突，可通过菜单执行。" }));
    function item(s, icon, id, keys, detail) {
      const btn = Button({ label: s, kind: "quiet", icon, onClick: () => onAction(id), id });
      if (keys) btn.append(Shortcut({ keys }));
      if (detail) btn.append(txt(detail, "ps-caption"));
      return btn;
    }
    for (const { slot, label, icon, id } of actions)
      panel.append(item(label, icon, id, settings.enabled[slot] ? settings.keys[slot] : null));
    panel.append(txt("最近排布", "ps-tray-title"));
    if (!history.length) panel.append(txt("暂无排布记录", "ps-tray-empty ps-caption"));
    history
      .slice(0, 3)
      .forEach((h, i) => panel.append(item(h, "rotate-ccw", "restore" + i, null, "恢复")));
    panel.append(
      el("hr", "ps-rule"),
      item("设置", "settings", "settings"),
      item("刷新", "refresh-cw", "refresh"),
      item("退出", "power", "quit"),
    );
    return panel;
  }

  function Settings({ page = 4, settings = base(), onChange = noop, onClose = noop } = {}) {
    const data = {
      ...base(),
      ...settings,
      keys: hotkeys.map((key, i) => settings.keys[i] ?? key),
      enabled: hotkeys.map((key, i) => settings.enabled[i] ?? Boolean(key)),
      modifiers: [...settings.modifiers],
    };
    const panel = surface("ps-settings ps-paper");
    const main = col("ps-content");
    const saveHint = el("span", "ps-caption", { role: "status" });
    const title = el("h2", "ps-heading", {}, navigation[page]);
    const sys = window.matchMedia("(prefers-color-scheme:dark)");
    const updated = () => {
      saveHint.textContent = "已应用更改";
      onChange({
        ...data,
        keys: [...data.keys],
        enabled: [...data.enabled],
        modifiers: [...data.modifiers],
      });
    };
    const tone = () => {
      panel.dataset.theme =
        data.theme === 0 ? (sys.matches ? "dark" : "light") : data.theme === 1 ? "light" : "dark";
    };
    const transparency = (v) => panel.style.setProperty("--panel-opacity", 100 - v + "%");
    const jump = (n, key) => {
      page = n;
      saveHint.textContent = "";
      main.scrollTop = 0;
      draw(key);
    };
    const column = col(
      "ps-settings-menu",
      brand(),
      SideNavigation({ value: page, onChange: (n) => jump(n) }),
    );
    const reset = Button({
      label: "恢复此页默认设置",
      icon: "rotate-ccw",
      id: "reset",
      kind: "quiet",
      onClick: () => {
        const fresh = base();
        for (const key of [
          ["startup"],
          ["keys", "enabled", "modifiers"],
          ["gap", "layout", "drag"],
          ["live"],
          ["theme", "transparency"],
          [],
        ][page])
          data[key] = fresh[key];
        updated();
        draw();
        saveHint.textContent = "已恢复此页默认设置";
      },
    });
    const header = row(
      "ps-between ps-settings-title",
      title,
      iconBtn("x", "关闭设置", onClose, "settings-close"),
    );
    const card = (label, description, control) => SettingRow({ label, description, control });
    const group = (heading, ...items) =>
      col("ps-cluster", el("h3", "", {}, heading), col("ps-stack", ...items));
    const option = (name, label) =>
      Switch({
        label,
        id: name,
        value: data[name],
        onChange: (v) => {
          data[name] = v;
          updated();
        },
      });
    const set = (name, i) => {
      data[name] = i;
      updated();
    };
    const description = txt("", "ps-caption");
    function draw(key) {
      title.textContent = navigation[page];
      main.replaceChildren();
      reset.hidden = page === 5;
      tone();
      transparency(data.transparency);
      if (page === 0)
        main.append(
          group(
            "启动",
            card(
              "登录时启动 PaneSet",
              "登录 Windows 后在通知区域运行。",
              option("startup", "登录时启动 PaneSet"),
            ),
          ),
          group(
            "窗口总览",
            card(
              "打开窗口总览",
              "可以在快捷键页更改组合键。",
              Shortcut({ keys: data.enabled[0] ? data.keys[0] : "已禁用" }),
            ),
          ),
        );
      if (page === 1) {
        const conflicts = (key, index) =>
          data.keys.some((k, i) => i !== index && data.enabled[i] && key === k);
        const editor = (label, i) => {
          const id = "binding" + i;
          return card(
            label,
            null,
            row(
              "ps-edit-control",
              KeyEditor({
                id,
                label,
                value: data.keys[i] || "未绑定",
                enabled: !data.keys[i] || data.enabled[i] || conflicts(data.keys[i], i),
                validate: (k) => (conflicts(k, i) ? "这个组合键已在使用" : ""),
                onChange: (k) => {
                  data.keys[i] = k;
                  data.enabled[i] = true;
                  updated();
                  draw(id);
                },
              }),
              Switch({
                id: "bind" + i,
                label: "启用" + label,
                value: data.enabled[i],
                onChange: (v) => {
                  if (v && (!data.keys[i] || conflicts(data.keys[i], i))) {
                    draw(id);
                    saveHint.textContent = data.keys[i] ? "这个组合键已在使用，请重新绑定" : "";
                    main.querySelector('[data-key="' + id + '"]').click();
                    return;
                  }
                  data.enabled[i] = v;
                  updated();
                  draw("bind" + i);
                },
              }),
            ),
          );
        };
        const modsBox = row("ps-modifiers");
        const message = txt("", "ps-caption");
        message.setAttribute("role", "status");
        for (const m of mods) {
          const id = "modifier" + m;
          modsBox.append(
            Button({
              label: m,
              id,
              kind: "soft",
              compact: true,
              pressed: data.modifiers.includes(m),
              onClick: () => {
                if (data.modifiers.includes(m) && data.modifiers.length === 1) {
                  message.textContent = "至少保留一个修饰键。";
                  return;
                }
                set(
                  "modifiers",
                  mods.filter((n) =>
                    n === m ? !data.modifiers.includes(n) : data.modifiers.includes(n),
                  ),
                );
                draw(id);
              },
            }),
          );
        }
        const combo = data.modifiers.join("+");
        const warning =
          data.enabled[3] && data.keys[3] === hotkeys[3]
            ? Message({
                tone: "warn",
                text: "Ctrl+Alt+Z 可能与 Photoshop 冲突。",
                action: "改用 Ctrl+Shift+Z",
                onClick: () => {
                  if (conflicts("Ctrl+Shift+Z", 3)) {
                    saveHint.textContent = "Ctrl+Shift+Z 已在使用";
                    return;
                  }
                  data.keys[3] = "Ctrl+Shift+Z";
                  updated();
                  draw("binding3");
                },
              })
            : null;
        main.append(
          group("全局快捷键", ...actions.map(({ slot, label }) => editor(label, slot)), warning),
          group(
            "拖动投放",
            card("拖动修饰键", "仅按住 " + combo + " 时显示投放分区。", modsBox),
            message,
          ),
        );
      }
      if (page === 2) {
        const gaps = [0, 6, 12, 16];
        main.append(
          group(
            "排布方式",
            card(
              "默认布局",
              null,
              Segmented({
                label: "默认布局",
                options: layouts,
                id: "layout",
                value: data.layout,
                onChange: (i) => set("layout", i),
              }),
            ),
            card(
              "窗口间距",
              "当前间距为 " + data.gap + " px。",
              Segmented({
                label: "窗口间距",
                id: "gap",
                options: gaps.map(String),
                value: gaps.indexOf(data.gap),
                onChange: (i) => {
                  set("gap", gaps[i]);
                  draw("gap" + i);
                },
              }),
            ),
          ),
          group(
            "拖动窗口",
            card(
              "显示投放分区",
              "按住 " + data.modifiers.join("+") + " 拖动标题栏，" +
                (data.modifiers.includes("Win") ? "用滚轮或划过模板切换。" : "用 1 至 6 或滚轮切换模板。"),
              option("drag", "显示投放分区"),
            ),
          ),
        );
      }
      if (page === 3)
        main.append(
          group(
            "联动",
            card(
              "默认创建活组",
              "同组窗口一起置前，拖动中缝可联动调整大小。",
              option("live", "默认创建活组"),
            ),
            card(
              "同步滚动",
              "在支持的应用中，使用活组工具条开启同步滚动。",
              ic("arrow-down-up", 18),
            ),
          ),
          Divider({ value: 58 }),
        );
      if (page === 4) {
        main.append(
          group(
            "主题",
            ThemePicker({
              value: data.theme,
              onChange: (i) => {
                set("theme", i);
                tone();
              },
            }),
          ),
          group(
            "透明效果",
            card(
              "背景透明度",
              "仅调整面板背景，文字、图标和窗口预览保持清晰。",
              Slider({
                value: data.transparency,
                onPreview: transparency,
                onChange: (v) => set("transparency", v),
              }),
            ),
          ),
        );
        description.textContent = "系统关闭透明效果时，面板使用不透明背景。";
        main.append(description);
      }
      if (page === 5)
        main.append(
          group(
            "PaneSet · 设计预览",
            card("运行环境", "示例界面使用本地素材，未连接守护进程。", ic("info", 18)),
            card("Windows 绘制", "Direct2D · DirectComposition · DWM", ic("monitor", 18)),
            card("权限", "跟随当前用户权限。", ic("app-window", 18)),
          ),
          Message({ tone: "info", text: "演示时请仅共享独立的「PaneSet 演示输出」窗口。" }),
        );
      if (key) main.querySelector('[data-key="' + key + '"]')?.focus();
    }
    const footer = row("ps-between ps-setting-footer", saveHint, reset);
    panel.append(column, col("ps-setting-pane", header, main, footer));
    panel.onkeydown = (e) => {
      if (!e.defaultPrevented && plain(e) && !e.repeat && e.key === "Escape") {
        e.stopPropagation();
        onClose();
      }
    };
    draw();
    return panel;
  }

  window.PaneSet = Object.freeze({
    Icon,
    Button,
    Sequence,
    Shortcut,
    Segmented,
    Switch,
    Slider,
    SearchBox,
    Message,
    SettingRow,
    KeyEditor,
    SideNavigation,
    WindowTile,
    DisplayPicker,
    LayoutPreview,
    OrderList,
    ThemePicker,
    EmptyState,
    GroupToolbar,
    Divider,
    DropOverlay,
    StageBar,
    UndoToast,
    TrayMenu,
    Overview,
    Settings,
    sampleItems,
    defaults: base,
  });
})();
