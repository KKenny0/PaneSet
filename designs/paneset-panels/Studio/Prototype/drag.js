function locations() {
  const h = 596,
    w = 1080,
    gap = settings.gap,
    full = w - gap,
    three = w - 2 * gap,
    half = (h - gap) / 2,
    a = Math.floor((full * 2) / 3),
    b = full - a,
    one = Math.floor(full / 2),
    t = Math.floor(three / 3);
  return [
    [
      [0, 0, one, h, '左半屏 · 50%'],
      [one + gap, 0, full - one, h, '右半屏 · 50%'],
    ],
    [
      [0, 0, a, h, '主工作区 · 2/3'],
      [a + gap, 0, b, h, '侧对照栏 · 1/3'],
    ],
    [
      [0, 0, one, half, '左上象限'],
      [one + gap, 0, full - one, half, '右上象限'],
      [0, half + gap, one, half, '左下象限'],
      [one + gap, half + gap, full - one, half, '右下象限'],
    ],
    [
      [0, 0, t, h, '左栏 · 1/3'],
      [t + gap, 0, Math.floor(2 * three / 3) - t, h, '中栏 · 1/3'],
      [Math.floor(2 * three / 3) + 2 * gap, 0, Math.ceil(three / 3), h, '右栏 · 1/3'],
    ],
    [
      [0, 0, w, half, '上半屏 · 50%'],
      [0, half + gap, w, half, '下半屏 · 50%'],
    ],
    [
      [0, 0, b, h, '侧参考栏 · 1/3'],
      [b + gap, 0, a, h, '主工作区 · 2/3'],
    ],
  ][drag.layout];
}
function where(e) {
  const r = product.getBoundingClientRect();
  return [((e.clientX - r.left) * 1104) / r.width - 12, ((e.clientY - r.top) * 620) / r.height - 12];
}
function zoneAt([x, y]) {
  const bar = $('#dragToolkit');
  if (
    bar &&
    x >= bar.offsetLeft - bar.offsetWidth / 2 - 12 &&
    x < bar.offsetLeft + bar.offsetWidth / 2 - 12 &&
    y >= bar.offsetTop - 12 &&
    y < bar.offsetTop + bar.offsetHeight - 12
  )
    return -2;
  return locations().findIndex(([l, t, w, h]) => x >= l && x < l + w && y >= t && y < t + h);
}
const pos = ([x, y, w, h]) =>
  'left:' + (x + 12) + 'px;top:' + (y + 12) + 'px;width:' + w + 'px;height:' + h + 'px';
function dIcon(k) {
  const boxes = [
    [
      [0, 0, 14, 17],
      [17, 0, 14, 17],
    ],
    [
      [0, 0, 19, 17],
      [22, 0, 9, 17],
    ],
    [
      [0, 0, 14, 7],
      [17, 0, 14, 7],
      [0, 10, 14, 7],
      [17, 10, 14, 7],
    ],
    [
      [0, 0, 8, 17],
      [11, 0, 8, 17],
      [22, 0, 8, 17],
    ],
    [
      [0, 0, 31, 7],
      [0, 10, 31, 7],
    ],
    [
      [0, 0, 9, 17],
      [12, 0, 19, 17],
    ],
  ][k];
  return (
    '<svg viewBox="-1 -1 33 19" stroke="currentColor" stroke-width="1.4" fill="none">' +
    boxes
      .map(
        ([x, y, w, h]) => '<rect x="' + x + '" y="' + y + '" width="' + w + '" height="' + h + '" rx="1.6"/>',
      )
      .join('') +
    '</svg>'
  );
}
function book() {
  const rows = [
    ['显示器', 8, 1850],
    ['笔记本电脑', 3, 6200],
    ['扩展坞', 10, 460],
    ['键盘与鼠标', 12, 220],
    ['移动硬盘', 4, 340],
    ['安装调试', 1, 3800],
    ['运输与保险', 1, 1200],
  ];
  const value = (n) => n.toLocaleString('en-US', { minimumFractionDigits: 2 });
  let v =
    '<div class="workbook"><div class="bar"><span>开始</span><span>插入</span><span>页面布局</span><span>公式</span><span>数据</span><span>审阅</span><span>视图</span></div><div class="fx"><span>D4</span><i>ƒx</i> = B4 * C4</div><div class="xl letters"><span></span><span>A</span><span>B</span><span>C</span><span>D</span></div><div class="xl head"><span>1</span><em>采购明细</em><b>数量</b><b>预算单价</b><b>预算金额</b></div>';
  for (let n = 2; n <= 23; n++) {
    const row = rows[n - 2];
    v +=
      '<div class="xl ' +
      (n === 4 ? 'hi' : n === 9 ? 'total' : '') +
      '"><span>' +
      n +
      '</span>' +
      (row
        ? '<em>' +
          row[0] +
          '</em><b>' +
          row[1] +
          '</b><b>' +
          value(row[2]) +
          '</b><b>' +
          value(row[1] * row[2]) +
          '</b>'
        : n === 9
          ? '<em>合计</em><b></b><b></b><b>' + value(rows.reduce((t, r) => t + r[1] * r[2], 0)) + '</b>'
          : '<em></em><b></b><b></b><b></b>') +
      '</div>';
  }
  return v + '</div>';
}
function movable(position) {
  return (
    '<div class="sheetWindow" style="' +
    pos(position) +
    '"><div class="title" id="handle" title="拖动这里">' +
    app(1, 15) +
    '年度预算.xlsx' +
    space +
    ic('minus', 15) +
    ic('app-window', 14) +
    ic('x', 15) +
    '</div>' +
    book() +
    '</div>'
  );
}
function drop() {
  const boxes = locations(),
    open = drag.state === 'hover',
    success = drag.state === 'done';
  const digits = !settings.mods.includes('Win');
  const switchTip = digits ? '1–6 或滚轮切换' : '滚轮切换';
  const actionTip = drag.hit >= 0 ? '松开鼠标排布' : '移入分区再松手';
  const divider = '<i class="divider"></i>';
  const tool =
    '<div id="dragToolkit">' +
    surface(
      zoneTypes
        .map((v, j) =>
          button(
            'zone-' + j,
            dIcon(j) + '<span>' + (digits ? '<small>' + (j + 1) + '</small>' : '') +
              (style === 0 || !digits ? v : '') + '</span>',
            j === drag.layout ? 'on' : '',
            v,
          ),
        )
        .join(''),
      'dTools',
    ) +
    (style === 0 ? joint('small') : '') +
    surface(
      '<strong>' + actionTip + '</strong>' + divider +
        (style === 0 ? switchTip + divider : '') +
        '先松 ' + combo(settings.mods.join('+')) + ' 继续移动' + divider + key('Esc') + ' 取消',
      'dTip',
    ) +
    '</div>';
  const rects = boxes
    .map(
      (c, i) =>
        '<div class="z ' +
        (drag.hit === i ? 'sel' : '') +
        '" style="position:absolute;' +
        pos(c) +
        '" data-index="' +
        i +
        '"><div class="z-name">' +
        (drag.hit === i
          ? '<b class="row">' + dot + c[4] + '</b><p>' + c[2] + ' × ' + c[3] + ' px</p>'
          : '<strong>' + c[4] + '</strong>') +
        '</div></div>',
    )
    .join('');
  const curs =
    drag.hit < 0 || moving || drag.state !== 'hover'
      ? ''
      : '<svg viewBox="0 0 20 28" class="ghost" style="left:' +
        (drag.left + 190) +
        'px;top:' +
        (drag.top + 20) +
        'px"><path d="M2 2v20l5-5 4 9 4-2-4-9h7Z" fill="#111417" stroke="#fff" stroke-width="1.35" stroke-linejoin="round"/></svg>';

  const messages = {
    free: '已松开修饰键，继续普通移动',
    idle: settings.drag
      ? '按住 ' + settings.mods.join(' + ') + ' 拖动标题栏'
      : '拖动排布已停用，当前仅移动窗口',
    cancel: '已取消排布，窗口已回到起点',
    fixed: '窗口大小固定，保留当前位置',
    denied: '管理员窗口权限更高，无法调整，请改用普通权限窗口',
    busy: '窗口暂时无响应，保留当前位置',
    toolbar: '模板栏只用于选择，请在高亮分区内松手',
    outside: '松手位置在分区外，已保留移动后的位置',
  };
  const text = messages[drag.state];
  const action = drag.state === 'busy' ? button('retry', '重试') : button('ack', '知道了');
  const undo = settings.enabled[4] && !narrow.matches ? '撤销' + combo(settings.keys[4]) : '撤销';
  const notice = success
    ? toast('已投放至' + boxes[drag.hit][4], 'undodrop', undo)
    : drag.state === 'idle'
      ? '<div class="flag">' + ic('mouse-pointer-2', 15) + text + '</div>'
      : '<div class="toast" role="status">' + ic('info', 17) + text + action + '</div>';
  const sheet = movable(success ? boxes[drag.hit] : [drag.left, drag.top, 452, 249]);
  product.innerHTML =
    '<div class="desk ' +
    (open ? 'dragging' : '') +
    '">' +
    sheet +
    (open ? rects + tool + curs : narrow.matches ? '' : notice) +
    '</div>';
  const touchTools = !narrow.matches
    ? ''
    : open
      ? '<div class="touchTemplates">' +
        zoneTypes
          .map((name, i) =>
            button(
              'zone-' + i,
              name,
              drag.layout === i ? 'on' : '',
              name,
              'aria-pressed="' + (drag.layout === i) + '"',
            ),
          )
          .join('') +
        '</div>'
      : notice;
  const actions = open
    ? button('letgo', '先松鼠标') +
      button('unhold', '先松修饰键') +
      button('fixed', '固定尺寸') +
      button('denied', '权限受限') +
      button('busy', '暂时无响应')
    : settings.drag
      ? button('again', '返回预览')
      : button('page-settings', '打开设置');
  const guide = narrow.matches
    ? '点按模板和分区试排。拖动示例窗口需按住 ' + settings.mods.join(' + ') + ' 才会显示分区。'
    : (digits ? '按 1–6、滚动滚轮或划过模板切换布局。' : '滚动滚轮或划过模板切换布局。') + 'Esc 取消。';
  caption(
    open
      ? guide
      : success
        ? '排布结果和预览使用同一组坐标。'
        : settings.drag
          ? '仅移动示例窗口。'
          : '拖动排布已停用，按住修饰键也只移动窗口。',
    touchTools +
      '<div class="dragActions">' +
      actions +
      (settings.drag ? button('practice', '自行拖动') : '') +
      '</div>',
  );
}
function endDemo(state) {
  if (state === 'cancel' || state === 'undo') {
    [drag.left, drag.top] = drag.origin;
    if (state === 'undo') state = 'idle';
  }
  if (state === 'done' && drag.hit < 0) state = drag.hit === -2 ? 'toolbar' : 'outside';
  drag.state = state;
  const id = moving?.id;
  moving = null;
  if (id != null && product.hasPointerCapture(id)) product.releasePointerCapture(id);
  render();
  say($('.toast, .flag')?.innerText || '拖动预览');
}
function demo(k, j) {
  if (k === 'zone') {
    drag.layout = j;
    if (moving) drag.hit = zoneAt(moving.last);
    else {
      drag.hit = 0;
      drag.left = j === 3 ? 38 : j === 2 ? 14 : 92;
      drag.top = j === 2 || j === 4 ? 150 : 174;
      drag.origin = [drag.left, drag.top];
    }
    drop();
    fit();
    return;
  }
  if (k === 'again' || k === 'practice') {
    drag.hit = 0;
    drag.left = 230;
    drag.top = 170;
    drag.origin = [230, 170];
    return endDemo(k === 'again' && settings.drag ? 'hover' : 'idle');
  }
  const result = {
    letgo: 'done',
    unhold: 'free',
    fixed: 'fixed',
    denied: 'denied',
    busy: 'busy',
    retry: 'done',
    ack: 'idle',
    undodrop: 'undo',
  }[k];
  if (result) endDemo(result);
}
function hasMod(e) {
  return (
    settings.mods.includes('Ctrl') === e.ctrlKey &&
    settings.mods.includes('Alt') === e.altKey &&
    settings.mods.includes('Shift') === e.shiftKey &&
    settings.mods.includes('Win') === e.metaKey
  );
}
const inDrag = () => section === 'drag' && style !== 2;
function updateDrag(e, pt) {
  const allowed = settings.drag && hasMod(e);
  const state = allowed ? 'hover' : 'idle';
  moving.last = pt;
  moving.was ||= allowed;
  drag.left = Math.max(-315, Math.min(928, pt[0] - moving.x));
  drag.top = Math.max(0, Math.min(563, pt[1] - moving.y));
  const old = drag.layout;
  const button =
    allowed &&
    e.type === 'pointermove' &&
    document.elementFromPoint(e.clientX, e.clientY)?.closest('[data-do^="zone-"]');
  if (button) drag.layout = Number(button.dataset.do.split('-')[1]);
  const redraw = state !== drag.state || old !== drag.layout;
  drag.state = state;
  if (redraw) drop();
  const hit = allowed ? zoneAt(pt) : -1;
  if (redraw || hit !== drag.hit) {
    drag.hit = hit;
    drop();
    fit();
    return;
  }
  const n = $('.sheetWindow');
  n.style.left = drag.left + 12 + 'px';
  n.style.top = drag.top + 12 + 'px';
}
product.addEventListener('pointerdown', (e) => {
  if (!inDrag() || moving || e.button !== 0 || !e.target.closest('#handle') || drag.state === 'done') return;
  const pt = where(e);
  drag.origin = [drag.left, drag.top];
  moving = { id: e.pointerId, last: pt, x: pt[0] - drag.left, y: pt[1] - drag.top, was: false };
  product.setPointerCapture(e.pointerId);
  e.preventDefault();
  updateDrag(e, pt);
});
product.addEventListener('contextmenu', (e) => {
  if (!inDrag() || !moving) return;
  e.preventDefault();
  endDemo('cancel');
});
product.addEventListener('pointermove', (e) => {
  if (!inDrag()) return;
  if (moving) {
    if (e.pointerId === moving.id) updateDrag(e, where(e));
    return;
  }
  if (drag.state !== 'hover' || !e.target.closest('.desk')) return;
  const hit = zoneAt(where(e));
  if (hit !== drag.hit) {
    drag.hit = hit;
    drop();
    fit();
  }
});
product.addEventListener('pointerup', (e) => {
  if (!moving || e.pointerId !== moving.id) return;
  if (e.button !== 0) return endDemo('cancel');
  if (drag.state !== 'hover' || !hasMod(e)) return endDemo(moving.was ? 'free' : 'idle');
  drag.hit = zoneAt(where(e));
  endDemo('done');
});
for (const event of ['pointercancel', 'lostpointercapture'])
  product.addEventListener(event, (e) => {
    if (moving?.id === e.pointerId) endDemo('cancel');
  });
product.addEventListener(
  'wheel',
  (e) => {
    if (!inDrag() || drag.state !== 'hover' || Math.abs(e.deltaY) < 1) return;
    e.preventDefault();
    demo('zone', (drag.layout + (e.deltaY > 0 ? 1 : 5)) % 6);
  },
  { passive: false },
);
