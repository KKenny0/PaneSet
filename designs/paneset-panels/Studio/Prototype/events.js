document.documentElement.style.setProperty('--fog', 'url(' + assets.fog + ')');
function layoutSwitch(i) {
  const fromOrder = document.activeElement.closest('.miniToggle, .winList, .preview');
  settings.trial = null;
  style = i;
  if (section === 'overview' && i < 2) {
    overviewStyle = i;
    history.replaceState({ overviewStyle }, '');
  }
  st.mode = false;
  st.notice = '';
  record = -1;
  st.menu = '';
  moving = null;
  render();
  if (fromOrder) $('.miniToggle')?.focus({ preventScroll: true });
}
function themed(i) {
  compareColor(validColour[i]);
  render();
}
function changePage(k) {
  if (k === 'drag' && (!settings.drag || section === 'settings')) {
    drag.state = settings.drag ? 'hover' : 'idle';
    drag.hit = 0;
  }
  goto(k);
}
document.addEventListener('click', (e) => {
  let ctl = e.target.closest('[data-do]');
  if (!ctl) {
    if (
      inDrag() &&
      drag.state === 'hover' &&
      e.target.closest('.desk') &&
      !e.target.closest('#dragToolkit') &&
      !e.target.closest('.title')
    ) {
      drag.hit = zoneAt(where(e));
      endDemo('done');
    } else if (section === 'overview' && st.menu) {
      st.menu = '';
      render();
    }
    return;
  }
  const [k, p] = ctl.dataset.do.split('-'),
    j = p && /^[0-9]+$/.test(p) ? Number(p) : p;
  if (k === 'page') {
    if (section === 'settings' && e.target.closest('.hints')) return openOverview(1, 1);
    return changePage(p);
  }
  if (k === 'reset') {
    color = q.get('color');
    init();
    overviewStyle = 1;
    history.replaceState({ overviewStyle }, '');
    style = section === 'overview' ? 1 : 0;
    render();
    return;
  }
  if (k === 'style') {
    layoutSwitch(j);
    if (section === 'overview' && narrow.matches && ctl.classList.contains('miniToggle')) {
      $('.miniToggle')?.scrollIntoView({ block: 'center' });
    }
    return;
  }
  if (k === 'color') return themed(j);
  if (section === 'overview') oa(k, j);
  else if (section === 'settings') prefs(k, j);
  else if (section === 'drag') demo(k, j);
  else if (section === 'linked' || section === 'phone') {
    if (k === 'scene') {
      card.desktop = j === 1;
      render();
      return;
    }
    let pair = section === 'linked' ? card : phone;
    if (k === 'replace') {
      pair.other = !pair.other;
      pair.swap = true;
    }
    if (k === 'detach') pair.linked = !pair.linked;
    render();
    const effect = k === 'replace' ? 'replacing' : pair.linked ? 'connecting' : 'detaching';
    product.classList.add(effect);
  } else if (section === 'system') {
    if (k === 'stage') stage.on = !stage.on;
    if (k === 'history') stage.history = !stage.history;
    if (k === 'historyClose') stage.history = false;
    if (k === 'toggleDoc') stage.show = !stage.show;
    render();
  }
});
const sampleAt = (e) => document.elementFromPoint(e.clientX, e.clientY)?.closest('.trialZones button');
product.addEventListener('pointerdown', (e) => {
  const zones = e.target.closest('.trialZones');
  if (!zones || e.button !== 0 || !e.target.closest('button')) return;
  zones.setPointerCapture(e.pointerId);
  zones.classList.add('dragging');
});
product.addEventListener('pointermove', (e) => {
  const zones = e.target.closest('.trialZones.dragging');
  if (!zones?.hasPointerCapture(e.pointerId)) return;
  const target = sampleAt(e);
  for (const zone of zones.children) zone.classList.toggle('hot', zone === target);
});
product.addEventListener('pointerup', (e) => {
  const zones = e.target.closest('.trialZones.dragging');
  if (zones?.hasPointerCapture(e.pointerId)) dropSample(sampleAt(e), e);
});
product.addEventListener('lostpointercapture', (e) => {
  if (e.target.matches('.trialZones.dragging')) dropSample(null, e);
});
document.addEventListener('input', (e) => {
  if (e.target.id === 'transparency') return previewTransparency(e.target.valueAsNumber);
  if (e.target.id !== 'query') return;
  search(e.target.value);
});
const reservedKeys = new Map([
  ['Ctrl+F', '选窗搜索'],
  ['Ctrl+Z', '撤销选择'],
  ['Win+F', '选窗搜索'],
  ['Win+Z', '撤销选择'],
  ['Alt+G', '切换联动'],
  ['Alt+O', '切换排序侧栏'],
  ['Alt+S', '交换或轮换窗口'],
  ['Alt+L', '切换范围'],
  ['Alt+M', '切换屏幕'],
  ['Alt+ArrowUp', '上移窗口'],
  ['Alt+ArrowDown', '下移窗口'],
  ...lay.map((name, i) => ['Alt+' + i, name + '布局']),
]);
function dragConflict(value) {
  return settings.drag && !settings.mods.includes('Win') && /\+[1-6]$/.test(value) && value.slice(0, -2) === settings.mods.join('+');
}
function checkDragKeys() {
  const i = settings.keys.findIndex((key, i) => settings.enabled[i] && dragConflict(key));
  if (i >= 0) return showConflict(i, settingNames[i] + ' 的 ' + settings.keys[i] + ' 与拖动模板快捷键冲突。');
  render();
}
function conflictReason(index, value) {
  const other = settings.keys.findIndex((k, i) => i !== index && settings.enabled[i] && k === value);
  if (other >= 0) return value + ' 已用于「' + settingNames[other] + '」。';
  const local = reservedKeys.get(value);
  if (local) return value + ' 与总览中的「' + local + '」冲突。';
  if (dragConflict(value)) return value + ' 与拖动模板快捷键冲突。';
  return '';
}
function showConflict(index, reason) {
  const suggestion = [
    'Ctrl+Shift+Z',
    'Ctrl+Shift+K',
    'Ctrl+Shift+J',
    'Ctrl+Shift+H',
    'Ctrl+Shift+U',
    'Ctrl+Shift+Y',
  ].find((v) => v !== settings.keys[index] && !conflictReason(index, v));
  settings.conflict = { index, reason, suggestion };
  render();
}
function bindKey(index, value) {
  const reason = conflictReason(index, value);
  if (reason) return showConflict(index, reason);
  settings.keys[index] = value;
  settings.enabled[index] = true;
  settings.conflict = null;
  record = -1;
  settings.msg = '已将' + settingNames[index] + '设为 ' + value + '。';
  checkDragKeys();
  $('[data-do="record-' + index + '"]')?.focus();
}
function chord(e) {
  const parts = modifiers.filter(
    (v, i) => [e.ctrlKey, e.altKey, e.shiftKey, e.metaKey][i],
  );
  const key = /^Digit\d$/.test(e.code)
    ? e.code.slice(5)
    : e.code === 'Space'
      ? 'Space'
      : e.key.length === 1
        ? e.key.toUpperCase()
        : e.key;
  return [...parts, key].join('+');
}
function recordKey(e) {
  if (e.key === 'Tab') {
    record = -1;
    settings.msg = '';
    render();
    return;
  }
  e.preventDefault();
  if (e.repeat || ['Control', 'Shift', 'Alt', 'Meta', 'Process', 'Dead'].includes(e.key)) return;
  const index = record;
  if (e.key === 'Escape') {
    prefs('endRec');
    return;
  }
  const value = chord(e);
  if (
    !/^(?:(?:Ctrl|Alt|Shift|Win)\+)+(?:[A-Z0-9]|Space|Arrow(?:Up|Down|Left|Right)|F(?:[1-9]|1[0-2]))$/.test(
      value,
    )
  ) {
    settings.msg = '请按修饰键与字母、数字、方向键、空格或功能键的组合。';
    settings.conflict = null;
    render();
    return;
  }
  bindKey(index, value);
}
function shortcut(index) {
  if (index === 4) {
    if (inDrag() && drag.state === 'done') return demo('undodrop');
    if (st.done === true) {
      st.done = false;
      goto('overview');
      focusItem(st.focus);
    } else say('当前没有可撤销的排布');
    return;
  }
  if (index < 2) return openOverview(index === 0 ? 1 : 0, 1);
  openOverview(index === 2 ? 1 : 0, index === 2 ? windows.length : 2);
  st.layout = index === 2 ? 0 : 1;
  oa('apply');
}
function hot(e) {
  if (style === 2 || e.isComposing || e.key === 'Process') return;
  const v = e.key,
    value = chord(e);
  if (section === 'settings' && record >= 0) return recordKey(e);
  if (section === 'settings' && settings.trial !== null) {
    const dragging = $('.trialZones.dragging');
    if (v === 'Escape') {
      e.preventDefault();
      if (e.repeat) return;
      return dragging ? dropSample(null, e) : prefs('tryDrag');
    }
    if (dragging) return;
    const zone = e.target.closest('.trialZones button');
    if (zone && (v === 'Enter' || v === ' ')) {
      e.preventDefault();
      if (!e.repeat) dropSample(zone, e);
      return;
    }
  }
  if (inDrag()) {
    if (v === 'Escape' && (moving || drag.state === 'hover')) {
      e.preventDefault();
      endDemo('cancel');
      return;
    }
    if (moving && ['Control', 'Shift', 'Alt', 'Meta'].includes(v)) {
      e.preventDefault();
      updateDrag(e, moving.last);
      return;
    }
    if (!moving && v === 'Enter' && drag.state === 'hover' && !e.target.closest('button')) {
      e.preventDefault();
      endDemo('done');
      return;
    }
    const digit = /^(Digit|Numpad)[1-6]$/.test(e.code) ? e.code.at(-1) : v;
    if (drag.state === 'hover' && !settings.mods.includes('Win') && /^[1-6]$/.test(digit) && (hasMod(e) || value === digit)) {
      e.preventDefault();
      demo('zone', Number(digit) - 1);
      return;
    }
    if (moving) return;
  }
  const index = settings.keys.findIndex((key, i) => settings.enabled[i] && value === key);
  if (index >= 0) {
    e.preventDefault();
    if (!e.repeat) shortcut(index);
    return;
  }
  if (section === 'settings') {
    if (v === 'Escape') {
      e.preventDefault();
      if (settings.conflict) prefs('dismiss');
      else goto('overview');
    }
    return;
  }
  if (section !== 'overview') return;
  if (st.done) {
    if (v === 'Escape' || value === 'Ctrl+Z' || value === 'Win+Z') {
      e.preventDefault();
      oa('undo');
    }
    return;
  }
  if (st.notice) {
    st.notice = '';
    $('.tips').innerHTML = keyTips();
  }
  if (value === 'Ctrl+,') {
    e.preventDefault();
    return goto('settings');
  }
  if (value === 'Ctrl+F' || value === 'Win+F') {
    e.preventDefault();
    $('#query').focus();
    $('#query').select();
    return;
  }
  if (e.target.id === 'query' && !(e.altKey && reservedKeys.has(value))) {
    if (v === 'Escape') {
      e.preventDefault();
      if (st.search) {
        $('#query').value = '';
        search('');
      } else focusItem(st.focus);
    } else if (v === 'Enter' && st.focus >= 0) {
      e.preventDefault();
      choose(st.focus);
      if (e.shiftKey) {
        $('#query').focus();
        $('#query').select();
      }
    } else if (['ArrowDown', 'ArrowUp'].includes(v)) {
      e.preventDefault();
      focusItem(st.focus);
    }
    return;
  }
  if (e.repeat && !/^Arrow/.test(v)) {
    e.preventDefault();
    return;
  }
  if (v === 'Escape') {
    e.preventDefault();
    if (st.menu) {
      st.menu = '';
      render();
    } else if (e.target.closest('.winList, .miniToggle, .preview')) focusItem(st.focus);
    else if (st.search) oa('clear');
    else oa('exit');
    return;
  }
  if (value === 'Ctrl+Z' || value === 'Win+Z') {
    e.preventDefault();
    oa('undo');
    return;
  }
  if (e.ctrlKey || e.metaKey || e.shiftKey) return;
  if (v === 'Alt') {
    e.preventDefault();
    st.mode = true;
    render();
    return;
  }
  const row = e.target.closest('.winList .line');
  const preview = e.target.closest('[data-do^="preview-"]');
  const candidate = row ? Number(row.dataset.window) : preview ? Number(preview.dataset.do.slice(8)) : st.focus;
  if (e.altKey) {
    if (!reservedKeys.has(value)) return;
    e.preventDefault();
    const p = st.order.indexOf(candidate);
    if (/^[0-3]$/.test(v)) oa('layout', Number(v));
    if (value === 'Alt+G') oa('link');
    if (value === 'Alt+O') layoutSwitch(1 - style);
    if (value === 'Alt+S') oa('swap');
    if (value === 'Alt+M') oa('screen', 1 - st.monitor);
    if (value === 'Alt+L') oa('scope', st.scope ? 0 : 1);
    if (v === 'ArrowUp') alter(p, -1);
    if (v === 'ArrowDown') alter(p, 1);
    return;
  }
  if ((row || preview) && ['ArrowUp', 'ArrowDown', 'Delete'].includes(v)) {
    e.preventDefault();
    if (v === 'Delete') return oa('remove', candidate);
    const next = st.order.indexOf(candidate) + (v === 'ArrowUp' ? -1 : 1);
    if (style === 1) layoutSwitch(0);
    return focusRow(st.order[next] ?? candidate);
  }
  if (e.target.closest('button:not(.tile),a') && (v === 'Enter' || v === ' ')) return;
  const ids = currentFiles(),
    current = ids.indexOf(st.focus),
    idx = letter.indexOf(v.toUpperCase());
  if (idx >= 0 && ids.length > idx) {
    e.preventDefault();
    choose(ids[idx]);
    return;
  }
  if (/^Arrow/.test(v)) {
    e.preventDefault();
    const cols = getComputedStyle($('.tiles')).gridTemplateColumns.split(' ').length;
    const offset = { ArrowUp: -cols, ArrowDown: cols, ArrowLeft: -1, ArrowRight: 1 }[v];
    focusItem(ids[Math.max(0, Math.min(ids.length - 1, current + offset))]);
    return;
  }
  if (v === ' ' && current >= 0) {
    e.preventDefault();
    choose(st.focus);
  }
  if (v === 'Enter') {
    e.preventDefault();
    const confirm = $('[data-do="apply"]');
    if (outsideCount() && !confirm.disabled) {
      confirm.focus();
      say('已选 ' + st.order.length + ' 窗，含范围外 ' + outsideCount() + ' 窗。再次按 Enter 确认。');
      return;
    }
    oa('apply');
  }
}
document.addEventListener('keydown', hot);
document.addEventListener('keyup', (e) => {
  if (inDrag() && moving) updateDrag(e, moving.last);
  if (e.key === 'Alt' && st.mode) {
    e.preventDefault();
    st.mode = false;
    if (section === 'overview') render();
  }
});
window.addEventListener('blur', () => {
  if (moving) endDemo('cancel');
  if (st.mode) {
    st.mode = false;
    if (section === 'overview') render();
  }
});
route();
document.fonts.ready.then(fit);
