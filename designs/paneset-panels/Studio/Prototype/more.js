const categories = ['常规', '快捷键', '窗口排布', '活组', '外观', '关于与诊断'];
const navIcon = ['settings', 'keyboard', 'layout', 'link', 'appearance', 'info'];
const settingNames = ['本屏选窗', '打开窗口总览', '排布当前屏幕', '最近两窗并排', '撤销上次排布'];
const details = [
  '只列出当前显示器上的窗口，确认后排布',
  '从所有屏幕选窗，确认后排布',
  '排布当前显示器上的窗口',
  '并排显示最近使用的两个窗口',
  '恢复上一次排布前的位置和大小',
];
const themeChoices = [
  ['system', '跟随系统'],
  ['light', '浅色'],
  ['dark', '深色'],
];
function prefHeader() {
  return (
    '<div class="apart prefTop"><h1>' +
    categories[settings.tab] +
    '</h1>' +
    ib('page-overview', 'x', '返回总览', 18) +
    '</div>'
  );
}
function prefFooter() {
  const shortcuts = settings.tab === 1;
  const help = shortcuts ? button('keyguide', ic('keyboard', 16) + '选窗快捷键') : '';
  const feedback = shortcuts ? '' : '<span role="status">' + settings.msg + '</span>';
  const reset = button(shortcuts ? 'resetkeys' : 'resetpage', ic('undo-2', 15) + '恢复此页默认设置');
  return '<div class="apart prefFoot">' + help + feedback + reset + '</div>';
}
function shortcutRow(name, i) {
  const on = settings.enabled[i];
  const help = button(
    'help-' + i,
    '<span>' + name + '</span>' + ic('info', 14),
    'act',
    name + ' · ' + details[i],
  );
  const edit = button(
    'record-' + i,
    record === i ? '请按组合键' : on ? combo(settings.keys[i]) : '<span class="offtext">已停用</span>',
    'recordBtn ' + (record === i ? 'active' : ''),
    '设置' + name,
  );
  const enable = style === 0
    ? button(
        'enable-' + i,
        on ? '停用' : '启用',
        'keyToggle',
        (on ? '停用' : '启用') + name,
        'role="switch" aria-checked="' + on + '"',
      )
    : flip('enable-' + i, on, '启用' + name);
  return (
    '<div class="settingRow ' +
    (record === i ? 'activeEditor' : '') +
    '">' +
    help +
    edit +
    enable +
    (record === i ? ib('endRec', 'x', '取消录制', 15) : '') +
    '</div>'
  );
}
function conflictAlert() {
  const issue = settings.conflict;
  if (!issue) return '';
  return (
    '<div class="conflict" role="alert">' +
    ic('info', 16) +
    '<span>' + issue.reason + '</span>' +
    space +
    button('suggest', '改用 ' + issue.suggestion, 'textlink') +
    ib('dismiss', 'x', '取消更改', 15) +
    '</div>'
  );
}
function undoAlternative() {
  return ['Ctrl+Shift+Z', 'Ctrl+Alt+Shift+Z'].find((key) => !conflictReason(4, key));
}
function shortcutSettings() {
  const hint = settings.msg ||
    (record >= 0
      ? '按下新的组合键，按 Esc 取消。'
      : settings.open >= 0
        ? details[settings.open]
        : settings.enabled[0]
          ? '按 ' + settings.keys[0] + ' 选窗，再按字母加选。'
          : '本屏选窗已停用，可从托盘菜单选窗。');
  const warning = settings.enabled[4] && settings.keys[4] === 'Ctrl+Alt+Z' && !settings.conflict;
  const alternative = undoAlternative();
  const advice = warning
    ? '<div class="apart undoAdvice">Ctrl+Alt+Z 可能与 Photoshop 冲突' +
      (alternative ? button('fixUndo', '改用 ' + alternative, 'textlink') : '') +
      '</div>'
    : '';
  return (
    surface(
      prefHeader() +
        '<div class="apart prefHead"><h2>键盘选窗</h2><small>点击键位编辑</small></div><div class="fields">' +
        settingNames.map(shortcutRow).join('') +
        '</div>' + advice,
      'prefGroup',
    ) +
    conflictAlert() +
    surface(
      '<div class="keyhint" role="status">' +
        ic(record >= 0 ? 'keyboard' : 'info', 15) + hint +
        '</div>' +
        button('page-overview', '试选窗口' + ic('chev', 14), 'textlink'),
      'hints',
    ) +
    (style === 0 ? '<div class="sidecut" aria-hidden="true"></div>' : joint()) +
    dragSettings(false)
  );
}
function trialZones() {
  const zones = ['左侧', '右侧'].map((side, i) =>
    button('trialZone-' + i, settings.trial === i ? '示例窗口' : side, settings.trial === i ? 'placed' : '', side),
  );
  return '<div class="trialZones">' + zones.join('') + '</div>';
}
function dropSample(zone, event) {
  const matched = zone && hasMod(event);
  settings.trial = matched ? Number(zone.dataset.do.split('-')[1]) : 0;
  settings.msg = !zone
    ? '已取消试拖'
    : matched
      ? '示例窗口已放在' + (settings.trial === 0 ? '左侧' : '右侧')
      : '请只按住 ' + settings.mods.join('+') + '，先松开鼠标。';
  render();
  if (zone) $('[data-do="' + zone.dataset.do + '"]').focus({ preventScroll: true });
}
function dragSettings(layout) {
  const mod = settings.mods.join('+');
  const inline = style === 0 && !narrow.matches;
  const active = settings.trial !== null;
  let description = '按住 ' + mod + ' 拖动标题栏。先松鼠标投放，先松修饰键继续移动。';
  let note = '拖动时按 1–6、滚动滚轮或划过模板切换布局。';
  if (settings.mods.includes('Win')) note = '含 Win 时，数字键由系统处理。用滚轮或划过模板切换布局。';
  if (mod === 'Shift') note = '拖动时按 1–6 切换模板。Shift 可能与 FancyZones 冲突。';
  if (!settings.drag) {
    description = '投放分区已关闭，仍保留修饰键 ' + mod + '。';
    note = '开启投放分区后可试拖。';
  }
  if (active) {
    description = '按住 ' + mod + ' 拖动示例窗口，或聚焦分区后按 ' + mod + '+Enter。';
    note = '试拖只移动示例窗口。按 Esc 退出。';
  }
  const keys = modifiers.map((name, i) => {
    const active = settings.mods.includes(name);
    return button('mod-' + i, name, active ? 'on' : '', name, 'aria-pressed="' + active + '"');
  });
  const group = active
    ? trialZones()
    : inline || settings.drag || layout
      ? '<div class="modKeys">' + keys.join('') + '</div>'
      : '';
  const label = active ? '结束试拖' : settings.drag ? '试拖窗口' : '查看停用效果';
  const trial = inline && !settings.drag
    ? ''
    : button(inline ? 'tryDrag' : 'page-drag', label + ic('chev', 14), 'textlink');
  return surface(
    '<div class="apart prefHead"><h2>拖动排布</h2><div class="row">' +
      (layout ? '<p>显示投放分区</p>' : '') +
      flip('dragOn', settings.drag, '显示投放分区') +
      '</div></div><p>' + description + '</p><div class="apart dragControls">' +
      (layout ? trial + group : group + trial) +
      '</div><p>' + note + '</p>',
    'prefBottom' + (layout ? ' layoutDrag' : ''),
  );
}
function generalSettings() {
  return `<section class="prefSection startup">
    <h2>启动方式</h2>
    <h3>手动启动</h3>
    <p>预览版独立运行，不更改 Windows 登录启动项。</p>
  </section>
  <section class="prefSection trayInfo">
    <h2>通知区域</h2>
    <p>单击托盘图标打开菜单，可选窗、排布或恢复窗口。</p>
    <p>关闭设置后继续运行。要结束运行，请在托盘菜单中选择「退出」。</p>
  </section>`;
}
function layoutSettings() {
  const choices = ['自动', '等宽', '主辅', '网格'].map((name, i) => layoutIcon(i) + name);
  return `<section class="prefSection layoutOptions">
    <h2>布局与间距</h2>
    <div class="settingRow"><h3>默认布局</h3>${opts('deflayout', choices, settings.layout)}</div>
    <div class="settingRow"><h3>窗口间距　${settings.gap} px</h3>${opts('gap', gaps, gaps.indexOf(settings.gap))}</div>
  </section>${conflictAlert()}${dragSettings(true)}`;
}
function liveSettings() {
  return `<section class="prefSection liveDefault">
    <h2>排布后联动</h2>
    <p>同组窗口一起置前，拖动中缝可联动调整大小。</p>
    <div class="apart"><h3>默认创建活组</h3>${flip('liveGroup', settings.liveGroup, '默认创建活组')}</div>
  </section>
  <section class="prefSection">
    <h2>同步滚动</h2>
    <p>在活组工具条中开启同步滚动。当前支持符合条件的 Chrome 和 Edge 窗口。</p>
  </section>`;
}
function themeChoice([id, label], index) {
  const sample = '<span class="samplePane"><i></i><i></i></span>';
  return button(
    'theme-' + index,
    '<span aria-hidden="true" class="themeSample" data-theme="' + id + '">' +
      sample + (id === 'system' ? sample : '') + '</span>' + label,
    'themeChoice',
    label,
    'aria-pressed="' + (settings.theme === id) + '"',
  );
}
function appearanceSettings() {
  return `<section class="prefSection themePrefs">
    <div class="apart"><h2>主题</h2><p>显示缩放　${Math.round(devicePixelRatio * 100)}%</p></div>
    <div class="themeChoices${settings.paperWhite ? ' paperWhite' : ''}">${themeChoices.map(themeChoice).join('')}</div>
  </section>
  <section class="prefSection backgroundPrefs">
    <div class="settingRow">
      <h3><label for="transparency">背景透明度</label></h3>
      <div class="transparency">
        ${button('decrease', '−', 'step', '降低背景透明度')}
        <input id="transparency" type="range" min="0" max="40" step="1" value="${settings.transparency}">
        ${button('increase', '+', 'step', '提高背景透明度')}
        <output for="transparency"></output>
      </div>
    </div>
    <p>仅调整面板背景，文字、图标和窗口预览保持清晰。</p>
    <div class="settingRow"><h3>纸白</h3><p>仅用于浅色主题</p>${space}${flip('paperWhite', settings.paperWhite, '纸白')}</div>
    <div class="settingRow"><h3>减少动态效果</h3>${space}${flip('motion', settings.reducedMotion, '减少动态效果')}</div>
  </section>`;
}
function previewTransparency(value) {
  const slider = $('#transparency');
  if (slider) slider.value = value;
  settings.transparency = slider ? slider.valueAsNumber : value;
  $('.prefFrame').style.setProperty('--panel-opacity', 100 - settings.transparency + '%');
  if (!slider) return;
  const label = slider.value + '%';
  slider.setAttribute('aria-valuetext', label);
  slider.style.setProperty('--fill', (settings.transparency / slider.max) * 100 + '%');
  $('.transparency output').value = label;
}
function diagnosticsSettings() {
  return `<section class="prefSection diagnostics">
    <h2>关于 PaneSet</h2>
    <div class="settingRow"><h3>预览版</h3><p>0.4.0-alpha.1</p></div>
    <div class="settingRow"><h3>守护进程</h3><p>未连接</p></div>
    <div class="settingRow"><h3>权限</h3><p>跟随当前用户权限</p></div>
  </section>
  <section class="prefSection diagnostics">
    <h2>环境与配置</h2>
    <div class="settingRow"><h3>绘制方式</h3><p>Direct2D · DirectComposition · DWM</p></div>
    <div class="settingRow"><h3>窗口隐藏</h3><p>标准隐藏</p></div>
    <div class="settingRow"><h3>配置文件</h3><p>%LOCALAPPDATA%\\PaneSet-Panels-Preview\\settings-v2.json</p></div>
  </section>`;
}
function preferences() {
  const nav =
    '<nav class="navigation" aria-label="设置"><div class="brand">' +
    mark +
    '<strong>PaneSet</strong></div>' +
    categories
      .map(
        (n, i) =>
          (i === 5 ? space : '') +
          button(
            'nav-' + i,
            ic(navIcon[i], 17) + n,
            'navBtn ' + (settings.tab === i ? 'on' : ''),
            n,
            'aria-pressed="' + (settings.tab === i) + '"',
          ),
      )
      .join('') +
    '</nav>';
  const tabs = [generalSettings, shortcutSettings, layoutSettings, liveSettings, appearanceSettings, diagnosticsSettings];
  const content = tabs[settings.tab]();
  const body = settings.tab === 1 ? content : surface(prefHeader() + content, 'prefGroup spacer');
  const foot = settings.tab > 0 && settings.tab < 5 ? prefFooter() : '';
  product.innerHTML = `<div class="shell prefFrame">${nav}<div class="prefBody">${body}${foot}</div></div>`;
  previewTransparency(settings.transparency);
  const actions = {
    1: button('occupied', '演练快捷键占用', 'softBtn'),
    3: button('page-linked', '试用并排对照' + ic('chev', 14), 'softBtn'),
    5: button('page-drag', '查看拖动反馈', 'softBtn'),
  };
  const notes = {
    4: '背景透明度仅在原型设置面板内预览。',
    5: '此页展示 Windows 预览版的配置示例。原型仅使用本地素材。',
  };
  caption(notes[settings.tab] || '所有设置仅在原型内生效。', actions[settings.tab]);
}
function resetPage() {
  if (settings.tab === 1) {
    settings.keys = defaultKeys.slice();
    settings.enabled.fill(true);
    settings.open = -1;
  }
  if (settings.tab === 2) {
    Object.assign(settings, layoutDefaults);
    st.layout = settings.layout;
  }
  if (settings.tab === 1 || settings.tab === 2) {
    Object.assign(settings, dragDefaults());
    drag.state = 'hover';
    drag.hit = 0;
  }
  if (settings.tab === 3) settings.liveGroup = false;
  if (settings.tab === 4) Object.assign(settings, appearanceDefaults);
  settings.msg = '已恢复此页默认设置';
}
function prefs(k, j) {
  if (k === 'trialZone') return;
  const issue = settings.conflict;
  settings.conflict = null;
  settings.msg = '';
  if (k !== 'record') record = -1;
  if (['nav', 'record', 'dragOn', 'resetkeys', 'resetpage'].includes(k)) settings.trial = null;
  if (k === 'tryDrag') settings.trial = settings.trial === null ? 0 : null;
  if (k === 'suggest') return bindKey(issue.index, issue.suggestion);
  if (k === 'fixUndo') return bindKey(4, undoAlternative());
  if (k === 'occupied') return showConflict(4, '示例应用已占用 ' + settings.keys[4] + '。');
  if (k === 'nav') {
    settings.tab = j;
    settings.open = -1;
  }
  if (k === 'record') {
    record = record === j ? -1 : j;
    settings.open = -1;
  }
  if (k === 'help') settings.open = settings.open === j ? -1 : j;
  if (k === 'enable') {
    if (!settings.enabled[j]) return bindKey(j, settings.keys[j]);
    settings.enabled[j] = false;
    settings.msg = '已停用' + settingNames[j] + '快捷键。';
  }
  if (k === 'gap') settings.gap = gaps[j];
  if (k === 'deflayout') settings.layout = st.layout = j;
  if (k === 'liveGroup') settings.liveGroup = !settings.liveGroup;
  if (k === 'theme') settings.theme = themeChoices[j][0];
  if (k === 'paperWhite') settings.paperWhite = !settings.paperWhite;
  if (k === 'motion') settings.reducedMotion = !settings.reducedMotion;
  if (k === 'decrease' || k === 'increase')
    return previewTransparency(settings.transparency + (k === 'increase' ? 1 : -1));
  if (k === 'dragOn') {
    settings.drag = !settings.drag;
    drag.state = settings.drag ? 'hover' : 'idle';
    drag.hit = 0;
  }
  if (k === 'keyguide')
    settings.msg =
      '点击已选或按 Alt+O 展开或收起排序侧栏。Alt+S 交换两窗或轮换多窗，Alt+↑/↓ 调整顺序，Alt+G 切换联动。含范围外窗口时，在网格按两次 Enter，先核对总数，再排布。';
  if (k === 'mod') {
    const v = modifiers[j];
    const was = settings.mods.includes(v);
    if (was && settings.mods.length === 1) settings.msg = '至少保留一个修饰键，可先选择其他键。';
    else settings.mods = modifiers.filter((x) => (x === v ? !was : settings.mods.includes(x)));
  }
  if (k === 'resetkeys' || k === 'resetpage') resetPage();
  if (k === 'mod' || k === 'dragOn') return checkDragKeys();
  render();
  if (k === 'record') $('[data-do="record-' + j + '"]').focus({ preventScroll: true });
  if (k === 'tryDrag') $('[data-do="tryDrag"]').focus({ preventScroll: true });
}
function linked() {
  const switcher = opts('scene', ['关系示意', '桌面窗口'], Number(card.desktop));
  if (card.desktop) {
    const second = card.other ? 2 : 0;
    const control = surface(
      '<div class="row">' +
        ic(card.linked ? 'link' : 'unlink', 16) +
        (card.linked ? '已联动' : '独立调整') +
        '</div>' +
        button('replace', ic('arrow-right-left', 15) + '替换右窗', 'chip') +
        button('detach', card.linked ? '解除联动' : '重新联动', 'chip'),
      'floatingTools',
    );
    product.innerHTML =
      '<div class="desktopPair">' +
      screen(1) +
      screen(second) +
      control +
      '</div>';
    caption(
      '合成窗口示例。将指针移到窗口上方的联动工具条，或按 Tab 展开。',
      switcher,
    );
    return;
  }
  const charges = [
    ['设备采购', 12, 42000, 40600, 39800],
    ['安装调试', 1, 3800, 3600, 4500],
    ['运输与保险', 1, 1200, 900, 1000],
  ];
  function doc(isLeft) {
    let i = isLeft ? 2 : card.other ? 4 : 3;
    const v = isLeft ? '年度预算.xlsx' : card.other ? '丙方报价.pdf' : '乙方报价.pdf';
    const intro = isLeft ? '采购明细 · 第 2 季度' : card.other ? '第 3 页 · 交付清单' : '第 4 页 · 设备单价';
    return surface(
      '<div class="apart"><div class="row docname">' +
        (isLeft ? app(1, 19) : ic('app-window', 18)) +
        '<b>' +
        v +
        '</b></div>' +
        (isLeft ? '<span class="relabel">' + dot + '固定</span>' : ic('dots')) +
        '</div><div class="docLine">' +
        intro +
        '</div><h1>' +
        (isLeft ? '采购预算' : card.other ? '丙方报价' : '乙方报价') +
        '</h1><div class="tableHead"><span>项目</span><span>数量</span><span>金额（元）</span></div>' +
        charges
          .map(
            (r) =>
              '<div class="quoteLine"><span>' +
              r[0] +
              '</span><span>' +
              r[1] +
              '</span><b>' +
              r[i].toLocaleString() +
              '</b></div>',
          )
          .join('') +
        '<div class="sum">合计<b>¥ ' +
        charges.reduce((n, r) => n + r[i], 0).toLocaleString() +
        '</b></div>' +
        space +
        '<div class="rowMode">' +
        (isLeft
          ? ic('pin', 15) + '保持在左侧'
          : ic(card.linked ? 'link' : 'unlink', 18) + (card.linked ? '与预算表联动' : '独立调整')) +
        '</div>',
      isLeft ? 'leftDoc' : 'rightDoc',
    );
  }
  product.innerHTML =
    '<div class="panelCanvas"><div class="pairWrap">' +
    doc(true) +
    '<div class="crossJoin ' +
    (card.linked ? '' : 'off') +
    '"></div>' +
    doc(false) +
    '</div>' +
    joint(card.linked ? '' : 'apart') +
    surface(
      '<div><h2>' +
        (card.linked ? '并排对照' : '独立调整') +
        '</h2><p>' +
        (card.swap
          ? (card.other ? '乙' : '丙') + '方报价已回到原位，预算表位置不变。'
          : '切换右侧报价时，左侧预算表保持原位。') +
        '</p></div><div class="row">' +
        button('detach', ic(card.linked ? 'unlink' : 'link') + (card.linked ? '解除联动' : '重新联动')) +
        button('replace', ic('arrow-right-left', 16) + '换一份报价', 'primary') +
        '</div>',
      'pairFoot',
    ) +
    '</div>';
  caption('这是窗口关系示意。试试换一份报价，再解除联动，观察两页之间的变化。', switcher);
}
function mobile() {
  const a = surface(
    '<h3>年度预算.xlsx</h3><p>采购明细 · 第 2 季度</p>' +
      space +
      '<div class="dotmark">' +
      dot +
      '固定在左侧</div><p>切换报价时，预算表保持原位。</p>',
    'refPair first',
  );
  const b = surface(
    '<h3>' +
      (phone.other ? '丙' : '乙') +
      '方报价.pdf</h3><p>' +
      (phone.other ? '第 3 页 · 交付清单' : '第 4 页 · 设备单价') +
      '</p>' +
      space +
      '<h1>' +
      (phone.linked ? '并排对照' : '单独调整') +
      '</h1>',
    'refPair second',
  );
  const c = surface(
    '<h3>替换右侧窗口</h3><p style="margin-top:9px">' +
      (phone.other
        ? '乙方报价已回到原位，预算表保持原位。'
        : '换入另一份报价，原报价窗口会回到之前的位置。') +
      '</p>' +
      space +
      '<div class="apart">' +
      button('replace', ic('arrow-right-left', 16) + '换一份报价') +
      button('detach', ic(phone.linked ? 'unlink' : 'link', 18) + (phone.linked ? '解除联动' : '重新联动')) +
      '</div>',
    'refPair tail',
  );
  product.innerHTML =
    '<div class="refWrap">' + a + joint(phone.linked ? 'pair' : 'pair apart') + b + joint() + c + '</div>';
  caption('手机控制示例。换窗仅影响右侧报价，预算表保持原位。');
}
function system() {
  const line = (id, icon, text, key = '') =>
    button(id, ic(icon, 16) + text + space + '<small>' + key + '</small>');
  const tray = surface(
    '<h3 class="row">' +
      mark +
      'PaneSet</h3>' +
      line(
        'page-overview',
        'panels-top-left',
        '选窗排布',
        settings.enabled[0] ? settings.keys[0] : '已停用',
      ) +
      line('page-drag', 'mouse-pointer-2', '拖动排布', settings.drag ? settings.mods.join(' + ') : '已停用') +
      line('page-linked', 'link', '管理活组') +
      '<hr>' +
      line('history', 'undo-2', '恢复窗口', '2 条记录') +
      line('page-settings', 'settings', '设置') +
      '<hr>' +
      line('stage', 'monitor', stage.on ? '关闭演示输出' : '打开演示输出'),
    'menuSheet',
  );
  const hist = stage.history
    ? joint() +
      surface(
        '<strong>最近的排布</strong><div class="vertical">' +
          button('historyClose', '年度预算 · 项目资料', 'chip') +
          button('historyClose', '设计稿 · 项目资料', 'chip') +
          '</div>',
        'historyText',
      )
    : '';
  const cast = surface(
    '<div class="apart stageHead"><h2>演示控制</h2>' +
      button('stage', stage.on ? '关闭输出' : '打开输出', 'primary') +
      '</div><div class="apart"><span class="row">' +
      app(1, 18) +
      '年度预算.xlsx</span>' +
      button('toggleDoc', stage.show ? '移出演示' : '加入演示', 'labelbtn') +
      '</div><div class="apart"><span class="row">' +
      app(0, 18) +
      'The Alpine Journal</span><small>' +
      (stage.on ? '正在演示' : '已选') +
      '</small></div>',
    'outputPane',
  );
  const out =
    '<div class="viewer">' +
    (stage.on ? (stage.show ? screen(1) : '') + screen(0) : '<span class="offline">输出已关闭</span>') +
    '</div>';
  product.innerHTML =
    '<div class="surfaces"><div class="stack"><div class="exItem">托盘菜单</div>' +
    tray +
    hist +
    '<div class="exItem two">排布提示</div>' +
    surface(
      ic('check', 16) + '已排布两窗' + space + button('page-overview', '撤销', 'textlink'),
      'systemToast',
    ) +
    '</div><div class="stack"><div class="exItem">操作端</div>' +
    cast +
    joint() +
    surface(
      '<p class="darkLabel">' +
        (stage.on
          ? '只共享「PaneSet 演示输出」窗口，避免共享整个桌面。'
          : '演示输出关闭后，请在会议软件中停止共享。') +
        '</p>',
      'historyText',
    ) +
    '<div class="exItem two">演示输出</div>' +
    out +
    '</div></div>';
  if (!stage.show) $('.viewer').style.gridTemplateColumns = '1fr';
  caption('这里仅演示操作端和观众端的区别，不会录屏或连接会议。');
}
