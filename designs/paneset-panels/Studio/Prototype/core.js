'use strict';
const narrow = matchMedia('(max-width: 760px)');
const $ = (s) => document.querySelector(s),
  all = (s) => Array.from(document.querySelectorAll(s)),
  product = $('#product'),
  view = $('#view');
function imageSource(url) {
  if (!url.startsWith('data:')) return url;
  const binary = atob(url.slice(url.indexOf(',') + 1));
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < bytes.length; i++) bytes[i] = binary.charCodeAt(i);
  return URL.createObjectURL(new Blob([bytes], { type: 'image/png' }));
}
assets.win = imageSource(assets.win);
assets.fog = imageSource(assets.fog);
for (const name of Object.keys(assets.old)) assets.old[name] = imageSource(assets.old[name]);
const legacy = ['shape', 'pick', 'drop', 'keys', 'stage', 'logo', 'values', 'components', 'research'];
function route() {
  if (restoreReview()) return;
  if (
    assets.workbench &&
    (legacy.includes(location.hash.slice(1).split('/')[0]) || location.hash.startsWith('#phone/'))
  ) {
    location.replace(assets.workbench + location.hash);
    return;
  }
  goto(defaultPage());
}
const pages = {
  overview: '总览',
  settings: '设置',
  drag: '拖动',
  linked: '联动',
  system: '托盘与演示',
  phone: '移动端',
};
const mark = '<span class="logo">' + assets.logo + '</span>';
const custom = {
  link: '<path d="M9.5 14.5l5-5m-6 1-2 2a4 4 0 0 0 5.7 5.7l2.4-2.4m.9-2.3 2-2a4 4 0 0 0-5.7-5.7L9.4 8.2"/>',
  unlink: '<path d="m8 16-2 2m12-12-2 2M5 14a4.3 4.3 0 0 0 6 6l3-3m5-7a4.3 4.3 0 0 0-6-6l-3 3M3 3l18 18"/>',
  alt: '<path d="M4 6h5l7 12h4M14 6h6"/>',
  dots: '<circle cx="5" cy="12" r="1" fill="currentColor"/><circle cx="12" cy="12" r="1" fill="currentColor"/><circle cx="19" cy="12" r="1" fill="currentColor"/>',
  play: '<path d="m7 4 13 8-13 8Z"/>',
  return: '<path d="M20 5v7a2 2 0 0 1-2 2H4m5-5-5 5 5 5"/>',
  check: '<path d="m5 12 4 4 10-10"/>',
  pin: '<path d="m13 4 7 7-2 2-2-.5-4 4v2l-7-7h2l4-4-.4-1.7zM5 19l4-4"/>',
  chev: '<path d="m9 6 6 6-6 6"/>',
  layout: '<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M14 4v16m0-8h7"/>',
  appearance: '<circle cx="12" cy="12" r="9"/><path fill="currentColor" d="M12 3a9 9 0 0 0 0 18Z"/>',
  settings:
    '<circle cx="12" cy="12" r="3.5"/><path d="M3.5 10V8L6 5l2.2.7L10 3h4l1.8 2.7L18 5l2.5 3v2l-2 2 2 2v2L18 19l-2.2-.7L14 21h-4l-1.8-2.7L6 19l-2.5-3v-2l2-2Z"/>',
};
const ic = (n, size = 17) =>
  '<span class="icon" aria-hidden="true" style="width:' +
  size +
  'px;height:' +
  size +
  'px">' +
  (assets.icons[n] ||
    '<svg viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.75" fill="none" stroke-linecap="round" stroke-linejoin="round">' +
      custom[n] +
      '</svg>') +
  '</span>';
const button = (id, body, c = '', title = '', extra = '') =>
  '<button data-do="' +
  id +
  '" class="' +
  c +
  '" ' +
  (title ? ' title="' + title + '" aria-label="' + title + '"' : '') +
  ' ' +
  extra +
  '>' +
  body +
  '</button>';
const ib = (id, n, tip, s = 17) => button(id, ic(n, s), 'iconBtn', tip),
  dot = '<i class="dot"></i>',
  space = '<span class="spacer"></span>';
const key = (k) => '<kbd>' + k + '</kbd>',
  combo = (s) => '<span class="combo">' + s.split('+').map(key).join('') + '</span>';
const joint = (c = '') => '<div aria-hidden="true" class="join ' + c + '"></div>',
  surface = (body, c = '') => '<section class="surface ' + c + '">' + body + '</section>';
const flip = (id, on, t) =>
  button(id, '<span></span>', 'flip ' + (on ? 'on' : ''), t, 'role="switch" aria-checked="' + on + '"');
const app = (i, n = 16) =>
  '<img class="app" alt="" src="' +
  assets.apps[windows[i].app] +
  '" width="' +
  n +
  '" height="' +
  n +
  '" draggable="false">';
const titles = [
  'The Alpine Journal',
  '年度预算.xlsx',
  'posts.ts',
  'Alpine Posters',
  'The Alpine Report',
  '风景摄影',
];
const applications = ['Chrome', 'Excel', 'VS Code', 'Figma', 'Word', '文件资源管理器'],
  letter = 'QWEASDZXCRFV',
  lay = ['自动', '等分', '主辅', '网格'],
  zoneTypes = ['两列', '主辅', '网格', '三列', '上下', '辅主'];
const windows = titles.map((title, app) => ({ title, app, screen: app < 4 ? 0 : 1 }));
for (let i = 1; i <= 14; i++) {
  windows.push({ title: '年度预算 · 第 ' + i + ' 版.xlsx', app: 1, screen: i % 2 });
}
const screen = (i) => {
  const { app, title } = windows[i];
  if (i >= titles.length)
    return (
      '<div class="shot sheetSample"><b>' +
      title +
      '</b><span>设备采购　　¥ ' +
      (42000 + i * 250).toLocaleString() +
      '</span></div>'
    );
  return (
    '<div class="shot" style="--iw:1536;--ih:1024;--x:' +
    (app % 2) * 768 +
    ';--y:' +
    [0, 0, 355, 355, 664, 664][app] +
    ';--h:' +
    [354, 354, 308, 308, 360, 360][app] +
    '"><img src="' +
    assets.win +
    '" alt="" draggable="false"></div>'
  );
};
const opts = (group, labels, i, cl = '') =>
  '<div class="segment ' +
  cl +
  '">' +
  labels
    .map((s, j) => button(group + '-' + j, s, i === j ? 'on' : '', '', 'aria-pressed="' + (i === j) + '"'))
    .join('') +
  '</div>';
const lp = (i) =>
  [
    '<rect x="2" y="2" width="7" height="6" rx="1"/><rect x="2" y="11" width="7" height="6" rx="1"/><rect x="12" y="11" width="7" height="6" rx="1"/><path d="M15.5 2v6m-3-3h6"/>',
    '<rect x="1" y="2" width="9" height="15" rx="1.5"/><rect x="13" y="2" width="9" height="15" rx="1.5"/>',
    '<rect x="1" y="2" width="12" height="15" rx="1.5"/><rect x="16" y="2" width="6" height="15" rx="1.5"/>',
    '<rect x="1" y="2" width="9" height="6" rx="1"/><rect x="13" y="2" width="9" height="6" rx="1"/><rect x="1" y="11" width="9" height="6" rx="1"/><rect x="13" y="11" width="9" height="6" rx="1"/>',
  ][i];
const layoutIcon = (i) =>
  '<svg viewBox="0 0 23 19" width="22" height="19" fill="none" stroke="currentColor" stroke-width="1.55" stroke-linecap="round">' +
  lp(i) +
  '</svg>';
const hint = (s, v) => '<span class="shortcut">' + combo(s) + v + '</span>';
const q = new URLSearchParams(location.search),
  defaultPage = () => (Object.hasOwn(pages, location.hash.slice(1)) ? location.hash.slice(1) : 'overview');
const validColour = ['snow', 'paper', 'night'],
  themes = ['中性白', '纸白', '石墨黑'],
  darkSystem = matchMedia('(prefers-color-scheme: dark)'),
  gaps = [0, 6, 12, 16],
  modifiers = ['Ctrl', 'Alt', 'Shift', 'Win'];
const appearanceDefaults = { theme: 'system', paperWhite: false, transparency: 0, reducedMotion: false };
const layoutDefaults = { layout: 0, gap: 12 };
const dragDefaults = () => ({ drag: true, mods: ['Alt'] });
function resolvedColor() {
  if (settings.theme === 'dark' || (settings.theme === 'system' && darkSystem.matches)) return 'night';
  return settings.paperWhite ? 'paper' : 'snow';
}
function compareColor(color) {
  settings.theme = color === 'night' ? 'dark' : 'light';
  if (color !== 'night') settings.paperWhite = color === 'paper';
}
let section = defaultPage(),
  color = q.get('color'),
  style =
    q.has('style') && ['0', '1', '2'].includes(q.get('style'))
      ? Number(q.get('style'))
      : section === 'overview'
        ? (history.state?.overviewStyle ?? 1)
        : 0,
  record = -1;
const defaultKeys = ['Ctrl+Shift+2', 'Ctrl+Alt+Space', 'Ctrl+Shift+1', 'Ctrl+Alt+2', 'Ctrl+Alt+Z'];
let st, settings, card, stage, phone, moving, drag;
let overviewStyle = section === 'overview' && style < 2 ? style : (history.state?.overviewStyle ?? 1);
const init = () => {
  st = {
    count: 6,
    order: [0, 1],
    focus: 1,
    layout: layoutDefaults.layout,
    monitor: 0,
    scope: 0,
    search: '',
    mode: false,
    done: false,
    menu: '',
    notice: '',
    undo: [],
  };
  settings = {
    tab: 1,
    keys: defaultKeys.slice(),
    conflict: null,
    enabled: [true, true, true, true, true],
    ...dragDefaults(),
    ...layoutDefaults,
    ...appearanceDefaults,
    liveGroup: false,
    trial: null,
    msg: '',
    open: -1,
  };
  if (validColour.includes(color)) compareColor(color);
  card = { linked: true, other: false, swap: false, desktop: false };
  stage = { on: true, history: false, show: true };
  phone = { linked: true, other: false };
  moving = null;
  drag = { layout: 0, hit: 0, state: 'hover', left: 230, top: 170, origin: [230, 170] };
  record = -1;
};
init();
function tools() {
  color = resolvedColor();
  document.documentElement.dataset.color = color;
  document.documentElement.dataset.motion = settings.reducedMotion ? 'reduce' : 'full';
  const desktop = ['overview', 'settings', 'drag'].includes(section);
  const variants = desktop
    ? section === 'overview'
      ? ['侧栏', '底栏', '上一版']
      : section === 'settings'
        ? ['连页', '列表', '上一版']
        : ['连页', '紧凑', '上一版']
    : [];
  if (!desktop) style = 0;
  $('#tools').innerHTML =
    '<div class="brand">' +
    mark +
    '<strong>PaneSet</strong><span>交互原型</span></div><nav aria-label="界面">' +
    Object.entries(pages)
      .map(([k, v]) =>
        button('page-' + k, v, section === k ? 'on' : '', '', 'aria-pressed="' + (section === k) + '"'),
      )
      .join('') +
    (assets.workbench ? '<a href="' + assets.workbench + '">设计工作台 ↗</a>' : '') +
    '</nav><div class="switches">' +
    (desktop ? opts('style', variants, style) : '') +
    '<div class="palette">' +
    themes
      .map((v, i) =>
        button(
          'color-' + i,
          '',
          validColour[i] === color && style !== 2 ? 'on' : '',
          v,
          'style="background:var(--sample-' + i + ')" ' + (style === 2 ? 'disabled' : ''),
        ),
      )
      .join('') +
    '</div></div>';
}
function fit() {
  const box = $('#fit'),
    w = product.offsetWidth,
    h = product.offsetHeight;
  const styleV = getComputedStyle(view),
    dw = view.clientWidth - parseFloat(styleV.paddingLeft) - parseFloat(styleV.paddingRight) - 2,
    dh = Math.max(
      280,
      innerHeight -
        $('#tools').offsetHeight -
        $('#guide').offsetHeight -
        parseFloat(styleV.paddingTop) -
        parseFloat(styleV.paddingBottom) -
        4,
    );
  const scrollable = section === 'phone' || (narrow.matches && style !== 2);
  const zoom = Math.max(0.05, Math.min(1, dw / w, scrollable ? 1 : dh / h));
  box.style.width = zoom * w + 'px';
  box.style.height = zoom * h + 'px';
  product.style.transform = 'scale(' + zoom + ')';
}
function caption(msg, act = '') {
  $('#guide').innerHTML =
    (act || '') + '<span>' + msg + '</span>' + button('reset', ic('rotate-ccw', 15) + '重置演示');
}
function say(s) {
  $('#live').textContent = s;
}
function goto(k) {
  leaveReview();
  if (k !== section) {
    if (moving) endDemo('cancel');
    section = k;
    style = k === 'overview' ? overviewStyle : 0;
    record = -1;
    settings.conflict = null;
    settings.trial = null;
    settings.msg = '';
    st.mode = false;
    st.menu = '';
    history.replaceState({ overviewStyle }, '', '#' + k);
  }
  render();
}
function render() {
  leaveReview();
  const active = document.activeElement;
  const keep = active.dataset.do;
  const caret = active.id === 'query' ? [active.selectionStart, active.selectionEnd] : null;
  const scroll = $('.tiles')?.scrollTop;
  const listScroll = $('.winList')?.scrollTop;
  tools();
  addReviewToggle();
  product.className = section + ' variant' + style;
  if (style === 2) {
    const old = assets.old[section];
    product.className = 'previous';
    product.innerHTML = '<img src="' + old + '" alt="原生回归截图">';
    product.querySelector('img').onload = fit;
    caption('上一版 Windows 原生静态对照图。切回左侧任一方案即可操作。');
  } else if (section === 'overview') overview();
  else if (section === 'settings') preferences();
  else if (section === 'drag') drop();
  else if (section === 'linked') linked();
  else if (section === 'system') system();
  else mobile();
  fit();
  if (scroll && $('.tiles')) $('.tiles').scrollTop = scroll;
  if (listScroll && $('.winList')) $('.winList').scrollTop = listScroll;
  if (caret && $('#query')) {
    $('#query').focus({ preventScroll: true });
    $('#query').setSelectionRange(...caret);
  }
  if (active.classList.contains('miniToggle')) $('.miniToggle')?.focus({ preventScroll: true });
  else if (keep && !keep.startsWith('page-') && !keep.startsWith('style-') && !keep.startsWith('count-')) {
    const next = all('[data-do="' + keep + '"]').find(
      (el) => el.classList.contains('tile') === active.classList.contains('tile'),
    );
    next?.focus({ preventScroll: true });
  }
  if ($('.tiles') && document.activeElement === document.body) focusItem(st.focus);
}
window.addEventListener('resize', fit);
darkSystem.addEventListener('change', () => {
  if (settings.theme !== 'system') return;
  color = resolvedColor();
  document.documentElement.dataset.color = color;
  all('.palette button').forEach((button, i) => button.classList.toggle('on', style !== 2 && validColour[i] === color));
});
narrow.addEventListener('change', () => {
  if (section === 'settings') {
    settings.trial = null;
    render();
  }
  if (inDrag()) render();
});
window.addEventListener('hashchange', route);
