function grid(n) {
  const cols =
    n <= 1
      ? 1
      : st.layout === 2
        ? 2
        : st.layout === 1 || (st.layout === 0 && n <= 3)
          ? n
          : Math.ceil(Math.sqrt(n));
  const rows = st.layout === 2 ? Math.max(n - 1, 1) : Math.ceil(Math.max(1, n) / cols);
  return (
    'grid-template-columns:' +
    (st.layout === 2 && n > 1 ? '2fr 1fr' : 'repeat(' + cols + ',minmax(0,1fr))') +
    ';grid-template-rows:repeat(' +
    rows +
    ',minmax(0,1fr))'
  );
}
function windowTitle(i) {
  const w = windows[i];
  return w.title + ' · ' + applications[w.app] + ' · ' + (w.screen ? '副屏' : '主屏');
}
function mini(fill = false) {
  const n = st.order.length;
  if (!fill && style === 1 && n > 4) {
    const pair = st.order
      .slice(0, 2)
      .map(
        (i, j) =>
          button('preview-' + i, '<b>' + (j + 1) + '</b>' + app(i, 16), 'pane', windowTitle(i)),
      );
    return (
      '<div class="preview summary">' +
      pair.join('') +
      '<button data-do="style-0" class="pane" title="' +
      st.order.slice(2).map(windowTitle).join('&#10;') +
      '">+' +
      (n - 2) +
      '</button></div>'
    );
  }
  const gap = fill ? 'gap:' + settings.gap + 'px;' : '';
  const cells = st.order.map((i, j) => {
    const content = fill ? screen(i) : '<b>' + (j + 1) + '</b>' + app(i, n > 4 ? 17 : 26);
    const span = j === 0 && n > 2 && st.layout === 2 ? 'style="grid-row:1/-1"' : '';
    if (!fill) return button('preview-' + i, content, 'pane', windowTitle(i), span);
    return '<div class="pane" title="' + windowTitle(i) + '" ' + span + '>' + content + '</div>';
  });
  return (
    '<div class="' +
    (fill ? 'map' : 'preview') +
    (n > 4 ? ' dense' : '') +
    '" style="' +
    gap +
    grid(n) +
    '">' +
    (cells.join('') || '<div class="pane">先选一扇窗</div>') +
    '</div>'
  );
}
function options(k, a, cur = -1, r = false) {
  return st.menu === k
    ? '<div class="menu ' +
        (r ? 'right' : '') +
        '">' +
        a
          .map((v, i) =>
            button(k + '-' + i, v + space + (cur === i ? ic('check', 14) : ''), cur === i ? 'here' : ''),
          )
          .join('') +
        '</div>'
    : '';
}
const scope = () =>
  '<div class="menu-wrap">' +
  button('menu-scope', ['全部窗口', '本屏', '副屏'][st.scope] + ic('chevron-down', 14), 'labelbtn') +
  options('scope', ['全部窗口', '本屏窗口', '副屏窗口'], st.scope) +
  '</div>';
const monitor = () =>
  st.scope
    ? '<span class="row target">' + ic('monitor', 16) + (st.monitor ? '副屏' : '主屏') + '</span>'
    : '<div class="menu-wrap">' +
      button(
        'menu-screen',
        ic('monitor', 16) + (st.monitor ? '副屏' : '主屏') + ic('chevron-down', 14),
        'target',
      ) +
      options('screen', ['主屏', '副屏'], st.monitor, true) +
      '</div>';
function recipes() {
  return (
    '<div class="layoutChoices">' +
    lay
      .map((v, i) =>
        button(
          'layout-' + i,
          layoutIcon(i) + v + (st.mode ? key(i) : ''),
          st.layout === i ? 'active' : '',
          v + ' · Alt+' + i,
          'aria-pressed="' + (st.layout === i) + '"',
        ),
      )
      .join('') +
    '</div>'
  );
}
function inScope(i) {
  return !st.scope || windows[i].screen === st.scope - 1;
}
function outsideCount() {
  return st.order.filter((i) => !inScope(i)).length;
}
function candidates() {
  return windows
    .slice(0, st.count)
    .map((w, i) => i)
    .filter(inScope);
}
function currentFiles() {
  const q = st.search.trim().toLowerCase();
  return candidates().filter((i) => windowTitle(i).toLowerCase().includes(q));
}
function cards() {
  const ids = currentFiles();
  if (!ids.length)
    return (
      '<div class="blank">' +
      ic('search', 26) +
      '<h3>没有匹配的窗口</h3>' +
      button('clear', '清空搜索', 'softBtn') +
      '</div>'
    );
  return ids
    .map((i, j) => {
      const pos = st.order.indexOf(i);
      const badge = letter[j] ? '<span class="token">' + letter[j] + '</span>' : '';
      const index = pos >= 0 ? '<span class="orderNo">' + (pos + 1) + '</span>' : '';
      const thumb = '<div class="thumb">' + screen(i) + badge + index + '</div>';
      const title = '<div class="winLabel">' + app(i, 16) + '<span>' + windows[i].title + '</span></div>';
      return button(
        'select-' + i,
        thumb + title,
        'tile' + (pos < 0 ? '' : ' selected'),
        windowTitle(i) + (letter[j] ? ' · ' + letter[j] : ''),
        'aria-pressed="' + (pos >= 0) + '"',
      );
    })
    .join('');
}
function orderAction() {
  return st.order.length > 2 ? '轮换' : '交换';
}
function keyTips() {
  if (st.notice) return '<strong>' + st.notice + '</strong>';
  if (st.mode)
    return (
      hint('0–3', '布局') +
      hint('G', '联动') +
      (st.scope ? '' : hint('M', '屏幕')) +
      hint('O', style === 1 ? '展开' : '收起') +
      hint('S', orderAction()) +
      hint('↑ ↓', '调序') +
      hint('L', '范围')
    );
  if (outsideCount() && st.order.length < 2)
    return hint('Alt+O', '查看范围外窗口') + hint('空格', '加选窗口');
  if (outsideCount())
    return (
      '<strong class="outside">范围外 ' +
      outsideCount() +
      ' 窗</strong>' +
      hint('Alt+O', '排序') +
      hint('Enter', '核对总数')
    );
  const ids = currentFiles().slice(0, letter.length);
  const index = ids.findIndex((i) => !st.order.includes(i));
  const pick = ids.length
    ? hint(letter[Math.max(0, index)], index < 0 ? '切换选择' : '加选窗口')
    : hint('Esc', '清空搜索');
  const order = style === 1 ? hint('Alt+O', '展开排序') : hint('Alt+O', '返回底栏') + hint('Alt+↑↓', '调序');
  return pick + order + hint('Alt', '查看快捷键') + hint('Ctrl+Z', '撤销选择');
}
function instructions() {
  const ids = currentFiles();
  const hidden = st.order.filter((i) => !ids.includes(i)).length;
  const msg =
    outsideCount() && st.order.length < 2
      ? '已选窗口在范围外。再选一扇窗，或切换到全部窗口。'
      : outsideCount()
        ? '已选 ' +
          st.order.length +
          ' 窗，含范围外 ' +
          outsideCount() +
          ' 窗。按 Enter 核对总数，再按一次排布到' +
          (st.monitor ? '副屏' : '主屏') +
          '。'
        : hidden
          ? '有 ' + hidden + ' 扇已选窗口未显示，展开顺序可查看。'
          : st.search
            ? '搜索框内按 Enter 切换首项，按 ↓ 进入结果。'
            : '字母或空格选窗，Alt + O 切换排序侧栏，Alt + S 交换或轮换，Enter 确认。';
  caption(msg, opts('count', ['6 窗', '20 窗'], st.count === 6 ? 0 : 1));
}
function search(value) {
  st.notice = '';
  st.search = value;
  st.focus = currentFiles()[0] ?? -1;
  $('.tiles').innerHTML = cards();
  $('.tiles').scrollTop = 0;
  $('.tips').innerHTML = keyTips();
  instructions();
  fit();
}
function focusItem(i) {
  const tile = $('.tiles [data-do="select-' + i + '"]');
  if (!tile) return;
  tile.focus({ preventScroll: true });
  tile.scrollIntoView({ block: 'nearest', inline: 'nearest' });
}
document.addEventListener('focusin', (e) => {
  if (e.target.matches('.tile')) st.focus = Number(e.target.dataset.do.split('-')[1]);
});
function orderPanel() {
  const n = st.order.length;
  const list = st.order
    .map(
      (i, j) =>
        '<div class="line" data-window="' +
        i +
        '"><span class="index">' +
        (j + 1) +
        '</span>' +
        app(i, 16) +
        button('row-' + i, windows[i].title, 'ell', windowTitle(i)) +
        (inScope(i) ? '' : '<small class="outside">' + (windows[i].screen ? '副屏' : '主屏') + '</small>') +
        space +
        '<div class="reorder">' +
        (j ? ib('rise-' + j, 'chevron-up', '上移', 14) : '') +
        (j < n - 1 ? ib('lower-' + j, 'chevron-down', '下移', 14) : '') +
        ib('remove-' + i, 'x', '移除', 14) +
        '</div></div>',
    )
    .join('');
  const label = outsideCount() ? '确认排布 ' + n + ' 窗' : '确认排布';
  const confirm = button(
    'apply',
    label + ic('return', 16),
    'primary',
    label + ' · Enter',
    n >= 2 ? '' : 'disabled',
  );
  const link =
    '<div class="row link">' +
    (style === 0 ? ic(settings.liveGroup ? 'link' : 'unlink', 16) : '') +
    (style === 1 ? '联动' : '排布后联动') +
    flip('link', settings.liveGroup, '排布后联动 · Alt+G') +
    '</div>';
  if (style === 1)
    return surface(
      mini() +
        button(
          'swap',
          ic('arrow-right-left', 16),
          'iconBtn',
          orderAction() + ' · Alt+S',
          n >= 2 ? '' : 'disabled',
        ) +
        '<div class="vertical">' +
        button('style-0', '已选 ' + n + ' 窗' + ic('chev', 13), 'miniToggle', '展开排序 · Alt+O') +
        monitor() +
        '</div>' +
        space +
        recipes() +
        space +
        link +
        confirm,
      'traybar',
    );
  return (
    '<div class="stack rail">' +
    surface('<div class="apart"><h2>排布预览</h2>' + monitor() + '</div>' + mini() + recipes(), 'inspect') +
    joint() +
    surface(
      '<div class="apart">' +
        button('style-1', ic('panel-left', 15) + '已选 ' + n + ' 窗', 'miniToggle', '收起排序 · Alt+O') +
        button(
          'swap',
          ic('arrow-right-left', 14) + orderAction(),
          'toolbar-link',
          orderAction() + ' · Alt+S',
          n >= 2 ? '' : 'disabled',
        ) +
        '</div><div class="winList">' +
        (list || '<p>按缩略图上的字母选窗</p>') +
        '</div>' +
        space +
        link +
        confirm,
      'order',
    ) +
    '</div>'
  );
}
const toast = (v, act = 'undo', text = '撤销') =>
  '<div class="toast" role="status">' + ic('check', 18) + v + button(act, text) + '</div>';
function overview() {
  let recent =
    '<div class="menu-wrap">' +
    button('menu-recent', '最近使用' + ic('chevron-down', 14), 'labelbtn') +
    options('recent', ['最近 2 窗', '最近 3 窗'], -1, true) +
    '</div>';
  let header =
    '<div class="titlebar"><div class="brand">' +
    mark +
    '<h1>选窗排布</h1></div>' +
    scope() +
    space +
    recent +
    '<label class="input">' +
    ic('search', 16) +
    '<input type="search" id="query" autocomplete="off" placeholder="搜索窗口" aria-label="搜索窗口">' +
    combo('Ctrl+F') +
    '</label></div>';
  const tip = '<div class="tips">' + keyTips() + '</div>';
  let footer = surface(
    tip + space + ib('page-settings', 'settings', '设置') + ib('exit', 'x', '关闭', 16),
    'keytips',
  );
  let large = surface(header + '<div class="tiles">' + cards() + '</div>', 'entry');
  let content = large + joint() + footer;
  product.innerHTML = st.done
    ? '<div class="applied" style="background-image:var(--fog)"><div class="map-layer">' +
      (st.done === true
        ? mini(true) +
          toast(
            (st.monitor ? '副屏' : '主屏') +
              '已排布 ' +
              st.order.length +
              ' 窗' +
              (settings.liveGroup ? ' · 已联动' : ''),
          )
        : toast('已关闭总览', 'undo', '重新打开')) +
      '</div></div>'
    : '<div class="shell oFrame">' +
      (style === 1
        ? large + joint() + orderPanel() + joint('small') + footer
        : '<div class="stack">' + content + '</div>' + orderPanel()) +
      '</div>';
  const input = $('#query');
  if (input) input.value = st.search;
  if (st.done) caption('仅在此页演示，不会移动桌面窗口。');
  else instructions();
}
function saveOrder() {
  st.notice = '';
  st.undo.push({
    order: st.order.slice(),
    layout: st.layout,
    focus: st.focus,
    monitor: st.monitor,
    scope: st.scope,
  });
}
function choose(i) {
  saveOrder();
  st.focus = i;
  if (st.order.includes(i)) st.order = st.order.filter((v) => v !== i);
  else st.order.push(i);
  render();
  focusItem(i);
  if (st.order.includes(i)) $('.tile[data-do="select-' + i + '"]')?.classList.add('fresh');
  say('已选 ' + st.order.length + ' 窗');
}
function orderNotice(message) {
  st.notice = message;
  $('.tips').innerHTML = keyTips();
  say(message);
}
function focusRow(index) {
  const row = $('.winList [data-do="row-' + index + '"]');
  row?.focus({ preventScroll: true });
  row?.scrollIntoView({ block: 'nearest' });
}
function alter(j, by) {
  if (j < 0) return orderNotice('先勾选当前窗口，再调整顺序');
  const k = j + by;
  if (k < 0 || k >= st.order.length) return;
  const row = document.activeElement.closest('.winList .line');
  saveOrder();
  [st.order[j], st.order[k]] = [st.order[k], st.order[j]];
  if (currentFiles().includes(st.order[k])) st.focus = st.order[k];
  render();
  if (row) focusRow(st.order[k]);
  else $('.winList [data-window="' + st.order[k] + '"]')?.scrollIntoView({ block: 'nearest' });
  say('已调整顺序，首窗为' + windows[st.order[0]].title);
}
function openOverview(scope, count) {
  st.scope = scope;
  st.order = candidates().slice(0, count);
  st.focus = 0;
  st.monitor = 0;
  st.notice = '';
  st.done = false;
  st.search = '';
  st.menu = '';
  st.undo = [];
  st.layout = settings.layout;
  goto('overview');
  focusItem(st.focus);
}
function oa(k, j) {
  st.notice = '';
  if (k === 'select') return choose(j);
  if (k === 'preview' && style === 1) {
    layoutSwitch(0);
    return focusRow(j);
  }
  if (k === 'row' || k === 'preview') {
    if (!inScope(j)) return orderNotice('该窗口在当前范围外，仍保留选择');
    if (!currentFiles().includes(j)) search('');
    $('#query').value = st.search;
    return focusItem(j);
  }
  if (k === 'remove') {
    choose(j);
    return $('.miniToggle').focus();
  }
  if (k === 'menu') st.menu = st.menu === j ? '' : j;
  if (k === 'count') {
    st.count = j ? 20 : 6;
    st.order = st.order.filter((i) => i < st.count);
    st.undo = [];
    st.focus = currentFiles()[0] ?? -1;
  }
  if (k === 'scope') {
    saveOrder();
    st.scope = j;
    st.menu = '';
    st.focus = currentFiles()[0] ?? -1;
    if (j) st.monitor = j - 1;
  }
  if (k === 'screen' && !st.scope) {
    saveOrder();
    st.monitor = j;
    st.menu = '';
  }
  if (k === 'recent') {
    saveOrder();
    st.search = '';
    st.order = candidates().slice(0, j + 2);
    st.focus = st.order.at(-1);
    st.menu = '';
  }
  if (k === 'layout') {
    saveOrder();
    st.layout = j;
  }
  if (k === 'link') settings.liveGroup = !settings.liveGroup;
  if (k === 'swap') {
    if (st.order.length < 2) return;
    saveOrder();
    st.order.push(st.order.shift());
    render();
    say('已' + orderAction() + '，首窗为' + windows[st.order[0]].title);
    return;
  }
  if (k === 'rise' || k === 'lower') return alter(j, k === 'rise' ? -1 : 1);
  if (k === 'undo') {
    if (st.done) st.done = false;
    else if (st.undo.length) Object.assign(st, st.undo.pop());
  }
  if (k === 'apply') {
    if (st.order.length < 2) {
      caption('至少选择两扇窗才能排布。');
      return;
    }
    st.done = true;
    st.mode = false;
  }
  if (k === 'exit') st.done = 'closed';
  if (k === 'clear') {
    st.search = '';
    st.focus = candidates()[0];
  }
  render();
  if (k === 'scope' || k === 'clear' || k === 'recent') focusItem(st.focus);
}
