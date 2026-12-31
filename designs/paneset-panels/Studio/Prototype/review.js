const reviewParts = {
  overview: [
    ['scope', '选窗范围', '[data-do="menu-scope"]', 'DisplayPicker'],
    ['display', '目标屏幕', '[data-do="menu-screen"],.target', 'DisplayPicker'],
    ['search', '搜索窗口', '.input', 'SearchBox'],
    ['letter', '选窗键位', '.tile .token', 'Keycap'],
    ['number', '选中序号', '.orderNo', 'Sequence'],
    ['tile', '窗口卡片', '.tile', 'WindowTile'],
    ['layout', '布局选择', '.layoutChoices', 'LayoutSelector'],
    ['preview', '排布预览', '.preview', 'LayoutPreview'],
    ['order', '顺序列表', '.winList', 'OrderList'],
    ['switch', '联动', '[data-do="link"]', 'Switch'],
    ['confirm', '确认排布', '[data-do="apply"]', 'Button'],
    ['keys', '按键提示', '.keytips', 'Shortcut'],
    ['bar', '已选窗口', '.traybar', 'Overview'],
    ['done', '排布提示', '.toast', 'UndoToast'],
  ],
  settings: [
    ['navigation', '页面导航', '.navigation', 'Settings'],
    ['shortcut', '录制快捷键', '[data-do^="record-"]', 'KeyEditor'],
    ['conflict', '快捷键冲突', '.conflict', 'Message'],
    ['hints', '试选窗口', '.hints', 'Message'],
    ['trial', '试拖区域', '.trialZones', 'DropOverlay'],
    ['drag-keys', '拖动修饰键', '.modKeys', 'Segmented'],
    ['drag', '拖动排布', '.prefBottom', 'SettingRow'],
    ['cut', '分区连接', '.sidecut', 'Joint'],
    ['slider', '背景透明度', 'input[type="range"]', 'Slider'],
    ['hint', '选窗按键说明', '.keyhint', 'Message'],
    ['row', '设置项', '.settingRow', 'SettingRow'],
    ['page', '内容区', '.prefBody', 'Settings'],
  ],
  drag: [
    ['templates', '布局模板', '.dTools', 'LayoutSelector'],
    ['release', '松手提示', '.dTip', 'Message'],
    ['target', '投放区域', '.z', 'DropOverlay'],
    ['title', '标题栏', '#handle', 'Frame'],
    ['result', '投放结果', '.toast', 'UndoToast'],
  ],
  linked: [
    ['first', '固定窗口', '.leftDoc,.refPair.first', 'ReferencePanel'],
    ['second', '替换窗口', '.rightDoc,.refPair.second', 'ReferencePanel'],
    ['controls', '联动操作', '.pairFoot,.refPair.tail', 'GroupToolbar'],
    ['pair', '并排关系', '.desktopPair,.pairWrap', 'RelationPair'],
  ],
  system: [
    ['tray', '托盘菜单', '.menuSheet', 'TrayMenu'],
    ['undo', '排布提示', '.systemToast', 'UndoToast'],
    ['control', '演示控制', '.outputPane', 'StageBar'],
    ['output', '演示输出', '.viewer', 'OutputView'],
  ],
  phone: [
    ['fixed', '固定窗口', '.first', 'ReferencePanel'],
    ['compare', '并排对照', '.second', 'RelationPair'],
    ['replace', '替换操作', '.tail', 'Remote'],
  ],
};
const reviewJoint = ['joint', '面板连接', '.join', 'Joint'];
let inspecting = false;
function restoreReview() {
  const [page, id, tone, variant, detail, selection = ''] = location.hash.slice(1).split('~');
  if (!id || !Object.hasOwn(reviewParts, page) || !validColour.includes(tone)) return false;
  const part = id.split('.')[0];
  if (![...reviewParts[page], reviewJoint].some(([key]) => key === part)) return false;
  section = page;
  style = variant === '1' ? 1 : 0;
  color = tone;
  init();
  if (page === 'settings' && /^[0-5]$/.test(detail)) {
    settings.tab = Number(detail);
    if (part === 'trial') settings.trial = 0;
    if (part === 'conflict') {
      prefs('occupied');
      beginReview(id);
      return true;
    }
  }
  if (page === 'drag' && /^[0-5]$/.test(detail)) {
    drag.layout = Number(detail);
    if (part === 'result') drag.state = 'done';
  }
  if (page === 'linked') card.desktop = detail === '1';
  if (page === 'overview') {
    overviewStyle = style;
    if (part === 'done') st.done = true;
    if (detail === '20') st.count = 20;
    if (/^[0-3][01][01][0-2]-[a-t]{0,20}$/.test(selection)) {
      const [layout, linked, monitor, scope] = selection.slice(0, 4).split('').map(Number);
      const order = Array.from(selection.slice(5), (letter) => letter.charCodeAt(0) - 97);
      if (new Set(order).size === order.length && order.every((i) => i < st.count)) {
        Object.assign(st, { order, layout, monitor, scope });
        settings.liveGroup = Boolean(linked);
      }
    }
  }
  render();
  beginReview(id);
  return true;
}
function leaveReview() {
  if (!inspecting) return;
  inspecting = false;
  product.onclick = null;
  product.removeAttribute('data-review');
  history.replaceState({ overviewStyle }, '', '#' + section);
}
function beginReview(id = '') {
  const candidates = [];
  for (const [key, title, selector, component] of [...reviewParts[section], reviewJoint]) {
    const matches = Array.from(product.querySelectorAll(selector)).filter((el) => el.getClientRects().length);
    matches.forEach((element, index) =>
      candidates.push({
        id: index ? key + '.' + (index + 1) : key,
        title: title + (matches.length > 1 ? ' ' + (index + 1) : ''),
        element,
        component,
      }),
    );
  }
  if (!candidates.length) return;
  inspecting = true;
  product.setAttribute('data-review', '');
  const toggle = $('#reviewToggle');
  toggle.setAttribute('aria-pressed', 'true');
  toggle.textContent = '退出定位';
  const guide = $('#guide');
  guide.innerHTML =
    '<div class="reviewPanel"><select aria-label="定位元素"></select><span class="reviewMetrics"></span><input aria-label="相对定位符" readonly><button type="button">复制定位符</button></div>';
  const list = guide.querySelector('select');
  const input = guide.querySelector('input');
  const copy = guide.querySelector('button');
  for (const item of candidates) list.add(new Option(item.title, item.id));
  function pick(entry, reveal) {
    const { element, component } = entry;
    product.querySelector('[data-highlight]')?.removeAttribute('data-highlight');
    element.setAttribute('data-highlight', '');
    const detail = {
      settings: settings.tab,
      drag: drag.layout,
      overview: st.count,
      linked: Number(card.desktop),
    }[section];
    const parts = [section, entry.id, color, style, detail];
    if (section === 'overview') {
      const ids = st.order.map((i) => String.fromCharCode(97 + i)).join('');
      const selection = [st.layout, Number(settings.liveGroup), st.monitor, st.scope].join('') + '-' + ids;
      if (selection !== '0000-ab') parts.push(selection);
    }
    const token = '#' + parts.filter((x) => x != null).join('~');
    history.replaceState({ overviewStyle }, '', token);
    input.value = 'PaneSet.html' + token;
    list.value = entry.id;
    const metrics = $('.reviewMetrics');
    const label = assets.workbench ? document.createElement('a') : document.createElement('b');
    if (assets.workbench) label.href = assets.workbench + '#components/' + component;
    label.textContent = component;
    const size = element.getBoundingClientRect();
    const scale = product.getBoundingClientRect().width / product.offsetWidth;
    metrics.replaceChildren(
      label,
      ' · ' + Math.round(size.width / scale) + ' × ' + Math.round(size.height / scale) + ' px',
    );
    copy.textContent = '复制定位符';
    say('已定位' + entry.title);
    fit();
    if (reveal) element.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  }
  list.onchange = () => pick(candidates[list.selectedIndex], true);
  input.onclick = () => input.select();
  copy.onclick = async () => {
    try {
      await navigator.clipboard.writeText(input.value);
      copy.textContent = '已复制';
    } catch {
      input.focus();
      input.select();
      copy.textContent = '请手动复制';
    }
    say(copy.textContent);
  };
  product.onclick = (e) => {
    if (!inspecting) return;
    const hit = candidates.find((entry) => entry.element.contains(e.target));
    if (hit) pick(hit, false);
    e.preventDefault();
    e.stopPropagation();
  };
  const current = candidates.find((c) => c.id === id);
  pick(current || candidates[0], !!id);
  if (id && !current) {
    copy.textContent = '原元素当前不可见';
    say('原元素当前不可见，请重新选择');
  }
  if (!id) list.focus({ preventScroll: true });
}
function addReviewToggle() {
  if (style === 2 || record !== -1 || moving) return;
  const toggle = document.createElement('button');
  toggle.id = 'reviewToggle';
  toggle.textContent = '定位元素';
  toggle.setAttribute('aria-pressed', 'false');
  toggle.onclick = (e) => {
    e.stopPropagation();
    if (inspecting) {
      leaveReview();
      render();
      $('#reviewToggle')?.focus({ preventScroll: true });
    } else beginReview();
  };
  $('#tools nav').append(toggle);
}
document.addEventListener(
  'keydown',
  (e) => {
    if (!inspecting) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      $('#reviewToggle').click();
    }
    e.stopPropagation();
  },
  true,
);
for (const event of ['pointerdown', 'pointermove', 'wheel']) {
  product.addEventListener(
    event,
    (e) => {
      if (!inspecting) return;
      e.stopImmediatePropagation();
      if (event === 'pointerdown') e.preventDefault();
    },
    { capture: true },
  );
}
