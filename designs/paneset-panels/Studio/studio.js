
(function(){
'use strict';
const P=window.PaneSet;
const {h,div,span,txt,label,attr,toggle,on,action,val,num,reduced,ic,key,btn,ib,seg,docs,icons,svg}=P.tools;
const $=x=>document.querySelector(x);
const bar=h('header','top'),nav=h('nav','tabs'),tools=div('ps-line theme-tools'),main=h('main','flow'),status=attr(div('ps-sr'),{'aria-live':'polite'});
const screenNames=[['shape','形态'],['pick','选窗'],['drop','换窗'],['keys','设置'],['stage','演示'],['phone','手机'],['logo','标志'],['values','变量'],['components','组件'],['research','方法']];
const titles=Object.fromEntries(screenNames);
const labTop=(title,desc,extra)=>div('lab-title',div('ps-stack',h('h1','',title),txt(desc,'ps-muted')),extra);
const tag=(s)=>span('micro',s);
const heading=(t,s)=>div('ps-stack section-intro',h('h2','',t),txt(s,'ps-muted'));
const small=(s)=>txt(s,'ps-muted');
const jump=(name,z)=>attr(h('a','ps-jump',z,ic('right','sm')),{href:'#'+name});
const ext=(to,name)=>attr(h('a','ext',name,ic('external','sm')),{href:to,target:'_blank',rel:'noopener noreferrer'});
const screen=()=>location.hash.slice(1).split('/')[0]||'shape';
let active=null,theme=history.state?.theme==='dark'?'dark':'light';
let motion=history.state?.motion??(matchMedia('(prefers-reduced-motion:reduce)').matches?'reduce':'full');
const rememberView=(url=location.href)=>history.replaceState({theme,motion},'',url);
let onTheme=null,review=null;
const changetheme=()=>{
 rememberView();
 document.documentElement.dataset.theme=theme;document.body.dataset.motion=motion;
 const dark=theme==='dark';const next=dark?'切换浅色':'切换深色';
 const th=ib(dark?'sun':'moon',next,()=>{theme=dark?'light':'dark';changetheme();onTheme?.();tools.firstElementChild.focus({preventScroll:true})});
 const mo=toggle(ib(motion==='reduce'?'play':'pause','减少动效',()=>{motion=motion==='reduce'?'full':'reduce';changetheme();tools.lastElementChild.focus({preventScroll:true})}),motion==='reduce');
 mo.title=motion==='reduce'?'恢复动效':'减少动效';
 const back=attr(h('a','prototype-link','交互原型'),{href:'PaneSet.html'});
 tools.replaceChildren(th,back,mo)
}
function startup(){
 const logo=attr(h('a','home',P.Brand()),{href:'#shape','aria-label':'PaneSet 形态'});
 screenNames.forEach(([name,text],i)=>{
  const a=attr(h('a','tab',text),{href:'#'+name});
  if(i===6)a.classList.add('split-before');
  nav.append(a)
 });
 attr(nav,{'aria-label':'场景与设计系统'});
 bar.append(logo,nav,tools);document.body.prepend(bar,main,status);changetheme();
 window.addEventListener('hashchange',route);window.addEventListener('keydown',e=>active?.handle?.(e));
 window.addEventListener('keyup',e=>active?.release?.(e));
 window.addEventListener('blur',()=>active?.cancel?.());
 route()
}
function route(){
 rememberView();
 review?.dispose();review=null;
 active?.dispose?.();active=null;onTheme=null;
 const name=titles[screen()]?screen():'shape';
 document.title='PaneSet · '+titles[name];
 for(const a of nav.children){if(a.hash==='#'+name)a.setAttribute('aria-current','page');else a.removeAttribute('aria-current')}
 main.replaceChildren();main.dataset.screen=name;
 if(name==='shape')drawShape();
 else if(name==='logo')drawIdentity();
 else if(name==='components')drawLibrary();
 else if(name==='values')drawValues();
 else if(name==='research')drawStudy();
 else if(location.hash==='#keys/compare')drawComparison();
 else drawScene(name);
 const a=nav.querySelector('[aria-current=page]');
 nav.scrollLeft=a.offsetLeft-nav.offsetLeft-16;
 main.tabIndex=-1;main.focus({preventScroll:true});window.scrollTo(0,0);
}
function drawShape(){
 let index=2,axis='x',art=true,alt=false,slow=false;
 const note=attr(txt('','ps-muted relation-message'),{'aria-live':'polite'});
 const live=div('live-panel ps-fog');
 const holder=div('sample-hold');
 const test=div('shape-test');
 const picture=ib('photo','关闭照片背景',()=>{art=!art;live.classList.toggle('ps-fog',art);toggle(picture,art);picture.title=art?'关闭照片背景':'显示照片背景';picture.setAttribute('aria-label',picture.title)});
 toggle(picture,art);
 const speed=btn('慢放',()=>{slow=!slow;toggle(speed,slow)},'plain','clock');
 toggle(speed,slow);speed.title='慢放连接动画';
 const history=[];let undoing=false;
 const ref=P.ReferencePanel({onChange:(linked,changed,swapped)=>{
  set(swapped?index:linked?2:1,false,changed);
 }});
 live.append(ref);
 const sample=P.RelationPair({state:'linked'});
 const states=[['独立','两扇窗各自移动。没有选中时，保留各自的轮廓。'],['已选','数字表示排布次序。用户仍能单独移动其中一扇窗。'],['联动','两窗共用一段边缘。移动或调整大小时，另一扇窗会跟随。']];
 const choices=seg(states.map(c=>c[0]),2,i=>set(i),'关系状态');
 const axes=seg([['横排','split'],['竖排','rows']],0,i=>{axis=i?'y':'x';sample.setAxis(axis);attachHandle();holder.dataset.axis=axis;requestAnimationFrame(()=>sample.joints[0].refresh())},'排布方向');
 let grip;
 function attachHandle(){
  grip?.remove();
  grip=P.PullHandle({joint:sample.joints[0],axis,linked:index===2,label:'切换双窗联动',onChange:v=>set(v?2:1)});
  sample.joints[0].append(grip)
 }
 holder.dataset.axis='x';holder.append(sample);attachHandle();
 function set(i,from=true,next=alt){
  if(!undoing&&(i!==index||next!==alt))history.push([index,alt]);
  if(history.length>12)history.shift();
  index=i;alt=next;grip.sync(i===2);choices.select(i,false);const st=['apart','selected','linked'][i];
  if(from)ref.setRelation(i===2,false,true,slow);
  sample.querySelectorAll('.ps-clip')[1].textContent=alt?'丙方报价':'乙方报价';
  sample.setState(st,true,slow);note.textContent=states[i][1];
  if(i===0){
   ref.querySelector('h2').textContent='独立查看';ref.querySelector('.ps-pane-foot .ps-doc').textContent='替换参考内容'
  }else{
   ref.querySelector('h2').textContent=i===1?'准备排布':'并排对照';ref.querySelector('.ps-pane-foot .ps-doc').textContent='替换右侧窗口';
  }
 }
 const intro=div('ps-stack shape-lead',h('h1','','窗口之间的关系'),txt('从独立到联动，观察两扇窗的边界。','ps-muted'));
 const ctrl=div('ps-apart shape-toggle',choices,axes);
 const hint=div('ps-apart shape-hint',span('ps-line',ic('hand'),'拖开连接处，或点击切换联动。'),speed);
 function undo(){
  const prev=history.pop();if(!prev)return;
  undoing=true;if(prev[1]!==alt)ref.swap();set(prev[0]);undoing=false
 }
 const controls=()=>P.GroupToolbar({linked:index===2,onLink:v=>set(v?2:1),onSwap:()=>ref.swap(),swapLabel:'换一份报价',onUndo:undo,undoDisabled:!history.length});
 const quality=div('ps-stack shape-quality',div('ps-apart',h('h3','','紧凑工具条'),tag('联动、换窗、撤销')),div('compact-row',controls(),jump('drop','试用换窗')));
 const reflect=()=>{
  const g=quality.querySelector('.ps-bar');if(!g)return;
  const i=Array.from(g.querySelectorAll('button')).indexOf(document.activeElement);
  const next=controls();g.replaceWith(next);if(i>=0){const btns=next.querySelectorAll('button');btns[btns[i].disabled?0:i].focus({preventScroll:true})}
 };
 const hero=div('shape-hero',live,test);
 const name=div('ps-apart shape-prefix',jump('research','设计方法与案例'),picture);
 test.append(name,intro,ctrl,holder,note,hint,quality);
 const directions=div('shape-rules');
 const info=[
 ['01','底面决定归属','同一任务里的标题、内容和操作共用底面。彼此无关的窗口留出完整空隙。','components/JoinedSurface','连续底面'],
 ['02','凹口区分层级','浅开口连接主项与从属设置。深开口用于联动窗口。视觉上保持连续，操作时可以拆开。','keys','查看设置'],
 ['03','固定阅读顺序','标题、关键值、说明沿一条左边线排列。留白用来分开内容，紧凑时先移除空白，再折行。','phone','查看手机'],
 ['04','只移动变化处','拉开时两侧收窄，再出现完整间隙。替换只更新目标位置。减少动效时直接切换到结果。','drop','查看换窗']
 ];
 info.forEach(([k,title,desc,to,more])=>directions.append(div('shape-rule',tag(k),h('h3','',title),txt(desc),jump(to,more))));
 main.append(hero,directions,drawGeometry());
 set(2);reflect();
 const observer=new MutationObserver(()=>reflect());observer.observe(sample,{attributes:true,attributeFilter:['data-mode']});
 active={dispose:()=>observer.disconnect(),handle:e=>{if(e.repeat)return;if(e.ctrlKey&&e.code==='KeyZ'&&!e.altKey&&!e.shiftKey&&!e.metaKey){e.preventDefault();undo()}else if(e.altKey&&e.code==='KeyG'&&!e.ctrlKey&&!e.metaKey&&!e.shiftKey){e.preventDefault();set(index===2?1:2)}}}
}
function drawGeometry(){
 const n=div('geometry');
 const sample=div('geometry-work');
 const box=div('geometry-inner');
 const a=div('ps-apart',span('','主窗口'),ic('pin')),b=div('ps-apart',span('','参考窗口'),ic('document'));
 const demo=P.JoinedSurface({parts:[a,b],joins:['pair'],title:'开口与圆角预览'});
 box.append(demo);sample.append(box);
 const sheet=div('geo-controls');
 const label1=small('宽度 360，圆角 16，内容左右各留 22。调整下方数值，观察关系变化。');
 let depth=22,round=16,pad=22,progress=0;
 const sliders=div('ps-stack');
 const defs=[['开口高度',4,32,22,v=>depth=v],['外圆角',4,26,16,v=>round=v],['内容边距',12,32,22,v=>pad=v],['拉开行程',0,100,0,v=>progress=v]];
 const controls=defs.map(([text,min,max,value,f],i)=>{
  const slider=P.Slider({label:text,min,max,value,onChange:v=>{f(v);slider.querySelector('output').textContent=v+(i===3?'%':' px');change()}});
  slider.querySelector('output').textContent=value+(i===3?'%':' px');return slider
 });
 function change(){
  demo.style.setProperty('--joint-pair',depth+'px');demo.style.setProperty('--joint-narrow',depth+'px');
  [...demo.querySelectorAll('.ps-surface')].forEach(el=>{el.style.borderRadius=round+'px';el.style.padding=pad+'px'});
  demo.joints[0].setProgress(progress/100);
  const physical=demo.getBoundingClientRect().width;
  label1.textContent='宽度 '+Math.round(physical||360)+'，圆角 '+round+'，左右各留 '+pad+'。'+(progress>=num(demo,'joint-break')*100?'两块底面已分离。':'连接处与两段共用同一种底色。')
 }
 function reset(){
  controls.forEach((n,i)=>{const field=n.querySelector('input');field.value=defs[i][3];field.dispatchEvent(new Event('input'))})
 }
 sliders.append(...controls);
 sheet.append(div('ps-apart',h('h2','','轮廓参数'),btn('重置',reset,'plain','undo')),label1,sliders,small('本页以逻辑像素标注。拉开至 '+Math.round(num(document.body,'joint-break')*100)+'% 时断开，这是原型的试验值。'));
 n.append(sample,sheet);new ResizeObserver(change).observe(box);requestAnimationFrame(change);return n
}
let settings;
const reviewTargets={
 pick:[
  ['search','搜索框','.ps-search','SearchBox'],
  ['windows','窗口卡片','.ps-window-grid','WindowTile'],
  ['preview','布局预览','.ps-preview-slot','Miniature'],
  ['layout','布局选项','.ps-layout-choose','LayoutSelector'],
  ['order','选窗顺序','.ps-order','OrderList'],
  ['footer','确认与提示','.ps-ov-foot','Overview']
 ],
 drop:[
  ['source','换入窗口','.ps-draggable','DropOverlay'],
  ['target','原位与目标','.ps-drop-pair','JoinedSurface'],
  ['toolbar','活组操作','.ps-drop-tools','GroupToolbar'],
  ['feedback','撤销与提示','.ps-drop-bottom','DropOverlay']
 ],
 keys:[
  ['screen','本屏选窗','[data-action=screen]','KeyEditor'],
  ['summon','窗口总览','[data-action=summon]','KeyEditor'],
  ['all','当前屏幕','[data-action=all]','SettingRow'],
  ['recent','最近两窗','[data-action=recent]','SettingRow'],
  ['undo','撤销上次排布','[data-action=undo]','KeyEditor'],
  ['drag','拖动修饰键','.ps-mods','Settings']
 ],
 stage:[
  ['sources','来源列表','.ps-stage-sources','Presentation'],
  ['controls','演示控制','.ps-stage-bar','StageBar'],
  ['output','独立画面','.ps-output','OutputView']
 ],
 phone:[
  ['reference','固定参考值','.ps-remote-value','ReferenceStrip'],
  ['window','当前窗口','.ps-remote-stack','Remote'],
  ['input','输入授权','.ps-phone-edit','Remote']
 ]
};
function reviewPicker(name,shell){
 const rows=reviewTargets[name];
 const selector=attr(h('select','inspect-select',attr(h('option','','定位元素'),{value:''})),{'aria-label':'定位原型元素'});
 rows.forEach(([id,text])=>selector.append(attr(h('option','',text),{value:id})));
 const reference=div('inspect-ref');
 let current;
 function mark(scroll=false){
  const node=current&&shell.querySelector(current[2]);
  const old=shell.querySelector('.inspect-active');
  if(old!==node){old?.classList.remove('inspect-active');node?.classList.add('inspect-active')}
  if(node&&scroll)node.scrollIntoView({block:'nearest',inline:'nearest',behavior:'instant'})
 }
 function choose(value,write){
  current=rows.find(([id])=>id===value);
  selector.value=current?value:'';
  const hash='#'+name+(current?'/'+value:'');
  if(write)rememberView(hash);
  reference.replaceChildren();
  if(current)reference.append(h('code','',hash),jump('components/'+current[3],current[3]));
  mark(write)
 }
 selector.onchange=()=>choose(selector.value,true);
 selector.onkeydown=e=>e.stopPropagation();
 const observer=new MutationObserver(()=>mark());
 observer.observe(shell,{subtree:true,childList:true});
 const id=location.hash.split('/')[1];
 choose(id,false);
 if(current)requestAnimationFrame(()=>mark(true));
 return {view:div('inspect-tools',reference,selector),dispose:()=>observer.disconnect()}
}
function drawScene(name){
 const held=(settings?.mods||['Ctrl','Shift']).join(' + ');
 const entries={
 pick:['按键选窗','已选预算表。按 W、E 加选，Alt + 2 切主辅，Alt + G 联动，Enter 确认。',P.Overview],
 drop:['原位换窗','只替换右侧窗口，左侧主窗在拖动期间保持不动。',P.DropOverlay],
 keys:['快捷键设置','录制组合键并设置精确匹配，随时可以恢复个人示例。',P.Settings],
 stage:['演示输出','选择输出来源，暂停或移除窗口时观察输出画面。',P.Presentation],
 phone:['逐窗查看','在手机端固定预算，在两份报价之间切换，再向电脑端申请输入。',P.Remote]
 };
 const [,detail,create]=entries[name];
 const make=()=>create(name==='keys'?{initial:settings,onChange:x=>{settings=x}}:name==='pick'?{shortcuts:settings?.keys.map((x,i)=>settings.enabled[i]?x:'')}:name==='drop'?{modifiers:settings?.mods}:{});
 active=make();
 const notes={
  pick:'左上字母选窗，右上数字看顺序。Ctrl + Z 撤销选择，Alt + S 轮换，Alt + M 换屏，Alt + L 切换范围。',
  drop:'使用 '+held+' 拖动，或按 Enter 替换。Ctrl + Z 撤销。',
  keys:'录制的键位用于本页内的选窗和换窗演练。浏览器和系统已占用的按键可能优先响应。',
  stage:'仅演示画面状态，未采集桌面或建立共享连接。',
  phone:'手机示例只使用虚构文档。输入授权仅限当前窗口，切换或断开后自动收回。'
 };
 const shell=div('scene-shell scene-'+name,active);
 const hint=div('scene-tail',small(notes[name]),btn('重新演练',()=>{active?.dispose?.();active=make();shell.replaceChildren(active)},'plain','undo'));
 const top=div('scene-label',span('ps-line',tag('本地交互预览'),span('',detail)));
 review=reviewPicker(name,shell);
 if(name==='keys')review.view.prepend(jump('keys/compare','原生对照'));
 top.append(review.view);
 main.append(top,shell,hint);
}


function drawComparison(){
 const shot=alt=>attr(h('img'),{alt,width:880,height:660,draggable:false});
 const before=shot('调整前的 Windows 快捷键设置'),after=shot('调整后的 Windows 快捷键设置');
 const seam=attr(div('compare-seam',span('','‹ ›')),{'aria-hidden':true});
 const range=attr(h('input'),{type:'range',min:0,max:100,value:50,'aria-label':'调整前画面的显示比例','aria-describedby':'compare-help'});
 const image=div('compare-image',after,before,seam,range);
 const swatches=div('compare-samples');
 const controlGutter=73;
 const modes=seg(['调整前','左右对照','调整后'],1,i=>split([100,controlGutter,0][i]),'对照方式');
 function split(value){
  range.value=value;
  image.style.setProperty('--split',value+'%');
  seam.hidden=value===0||value===100;
  modes.select(value===100?0:value===0?2:1,false);
  range.setAttribute('aria-valuetext','调整前 '+value+'%，调整后 '+(100-value)+'%')
 }
 range.oninput=()=>split(range.valueAsNumber);
 split(controlGutter);
 const help=attr(small('左侧为上一版，右侧为新版。拖动分界线，或用左右方向键调整。'),{id:'compare-help'});
 const intro=div('compare-intro',tag('Windows 原生截图'),h('h1','','快捷键设置'),modes,help,swatches,jump('keys','返回交互设置'));
 main.append(div('native-compare',intro,image));
 onTheme=async()=>{
  const current=theme;
  [before.src,after.src]=SETTINGS_SHOTS[current];
  swatches.replaceChildren();
  await Promise.all([before.decode(),after.decode()]).catch(()=>{});
  if(!image.isConnected||theme!==current)return;
  const canvas=h('canvas');
  canvas.width=3;canvas.height=1;
  const ctx=canvas.getContext('2d');
  if(!ctx||!before.naturalWidth||!after.naturalWidth)return;
  [[before,186,46],[after,186,46],[after,645,88]].forEach(([img,x,y],i)=>ctx.drawImage(img,x,y,1,1,i,0,1,1));
  const pixels=ctx.getImageData(0,0,3,1).data;
  ['上一版导航区','新版导航区','新版设置区'].forEach((name,i)=>{
   const hex='#'+[...pixels.slice(4*i,4*i+3)].map(n=>n.toString(16).padStart(2,'0')).join('').toUpperCase();
   const chip=span('compare-chip');chip.style.backgroundColor=hex;
   swatches.append(div('compare-tone',chip,span('',name),h('code','',hex)))
  })
 };
 onTheme()
}

function drawIdentity(){
 const n=div('brand-grid'),large=div('large-lock'),app=div('large-app'),dark=div('brand-inks'),palette=div('brand-palette');
 const display=active=>{large.innerHTML=LOGOS[active];app.innerHTML=LOGOS.app;dark.innerHTML=LOGOS.stack;dark.append(div('brand-steps',[64,48,32,24,16].map(i=>{
  const m=h('img');m.src=LOGOS['p'+i];m.alt=i+' 像素反白标志';m.width=i;m.height=i;return div('',m,label(i+''))
 })))};
 display('horizontal');
 const options=seg(['横向','竖向','图形','字标'],0,i=>{
  large.innerHTML=LOGOS[['horizontal','vertical','mark','word'][i]];large.dataset.form=i
 });
 n.append(large,app,dark,palette);
 [['blue-1','标志色'],['blue-2','深色用标'],['paper-1','面板色']].forEach(([v,t])=>{
  const color=val(document.body,v);const sw=div('',span('',t),span('',color.toUpperCase()));sw.style.backgroundColor=color;palette.append(sw)
 });
 const specs=div('study-grid');
 [['轮廓','两块等宽的面板上下错位，在相邻边连接。大图与小图共享同一个方向。'],['小图','16 与 24 像素各有专用轮廓。深底上的反白版减薄连接处，保留两边的负空间。'],['字标','七个字母直接绘制为矢量路径。横向组合最小宽度 104 像素，更窄的位置使用独立标志。']].forEach(([t,x])=>specs.append(div('study-cell',h('h3','',t),txt(x))));
 main.append(labTop('错位双窗','标志取自两个联动窗口的外轮廓。界面沿用连接处的几何关系。',options),n,specs)
}
function drawValues(){
 const items=[],T=TOKENS;
 const names={color:'颜色',type:'字体',size:'尺寸',shape:'轮廓',spacing:'间距',motion:'动效',radius:'圆角',shadow:'阴影',opacity:'透明度'};
 for(const [family,group] of Object.entries(T)){
  if(family==='type'){group.groups.forEach(g=>g.styles.forEach(s=>items.push({...s,family,stack:g.family})));continue}
  if(!group.tokens)continue;
  group.tokens.forEach(token=>items.push({...token,family}))
 }
 const buttons=div('token-tabs'),results=div('token-list'),count=tag(''),q=P.SearchBox({hint:'查找名称或用途',onChange:v=>{filter=v;show()}});
 const tab=location.hash.split('/')[1];let selected=names[tab]?tab:'shape',filter='';
 function select(id){
  selected=id;filter='';q.querySelector('input').value='';q.querySelector('button').hidden=true;show();
  [...buttons.children].forEach(n=>toggle(n,n.dataset.id===selected))
 }
 function show(){
  const filtered=items.filter(x=>(filter||x.family===selected)&&(x.usage+x.name+names[x.family]).toLowerCase().includes(filter.toLowerCase().trim()));
  count.textContent=filtered.length+' / '+items.length+' 项';
  results.replaceChildren();
  for(const obj of filtered){
   const k=obj.family;
   const sw=div('token-swatch');const raw=obj.value;
   let resolved=k==='type'?obj.fontSize+' / '+obj.lineHeight+' · '+obj.fontWeight:val(document.body,obj.name);
   let original=typeof raw==='object'?raw[theme]:raw;
   if(k==='color'){sw.style.backgroundColor=resolved;resolved=resolved.toUpperCase()}
   if(k==='type'){sw.classList.add('token-font');sw.style.font='var(--text-'+obj.name+')';sw.textContent=obj.sample}
   if(k==='radius'){sw.style.borderRadius=resolved;sw.classList.add('token-radius')}
   if(k==='shadow'){sw.style.boxShadow=resolved;sw.classList.add('token-shadow')}
   if(k==='spacing'||k==='size'||k==='shape'){
    const r=span('measure');r.style.width=resolved.includes('%')?resolved:(parseFloat(resolved)||0)+'px';sw.append(r)
   }
   if(k==='opacity'){sw.style.backgroundColor='var(--action)';sw.style.opacity=resolved}
   if(k==='motion'){
    const m=ib('play','试播 '+obj.name,()=>{if(reduced(m))return;const t=k==='motion'&&resolved.endsWith('ms')?parseFloat(resolved):450;
     m.animate([{transform:'translateX(-8px)'},{transform:'translateX(18px)'},{transform:'translateX(0px)'}],{duration:t,easing:resolved.endsWith('ms')?'ease-out':resolved})
    });sw.append(m)
   }
   const text=k==='type'?obj.name:'--'+obj.name;
   const prop=div('token-property',h('code','',text),typeof original==='string'&&original.startsWith('{')?tag(original.slice(1,-1)):null);
   const copy=ib('copy','复制 '+text,async()=>{
    const st=k==='type'?'var(--text-'+obj.name+')':'var(--'+obj.name+')';
    try{await navigator.clipboard.writeText(st);copy.replaceChildren(ic('check'));setTimeout(()=>copy.replaceChildren(ic('copy')),1300)}catch{const range=document.createRange();range.selectNodeContents(prop.firstElementChild);window.getSelection().removeAllRanges();window.getSelection().addRange(range);status.textContent='已选择变量名，可手动复制'}
   });
   results.append(div('token-row token-'+k,sw,prop,h('code','token-value',resolved),txt(obj.usage),copy));
  }
  if(!filtered.length)results.append(P.EmptyState({title:'没有找到变量',detail:'尝试输入“边距”“联动”或英文名称。'}));
 }
 Object.entries(names).forEach(([k,t])=>{
  const b=btn(t,()=>{
   rememberView('#values/'+k);
   select(k)
  });b.dataset.id=k;buttons.append(b)
 });
 const head=labTop('设计变量','由基础值定义颜色和尺度，再按界面用途引用。切换主题可以查看实际取值。',q);
 main.append(head,div('values-toolbar',buttons,count),results);select(selected);onTheme=show
}
function drawLibrary(){
 const library=P.library,id=location.hash.split('/')[1];
 const groups=Array.from(new Set(library.map(x=>x.group)));
 let selected=library.find(x=>x.name===id)||library.find(x=>x.name==='JoinedSurface');
 const aside=div('lib-side'),menu=div('lib-menu'),body=div('lib-main'),picker=attr(h('select','lib-select'),{'aria-label':'选择组件'});
 const draw=()=>{
  [...menu.querySelectorAll('button')].forEach(n=>toggle(n,n.dataset.name===selected.name));
  picker.value=selected.name;
  const box=P.sample(selected.name);
  const title=div('ps-apart',h('h2','',selected.title),tag(selected.name));
  const detail=div('ps-stack component-info',title,txt(selected.desc,'ps-muted'));
  const props=selected.props.split('; ').filter(Boolean).map(e=>div('prop-row',h('code','',e)));
  const propsArea=h('details','api',h('summary','','参数与类型'),props.length?props:label('无必填参数'));
  const control=div('ps-apart sample-foot',label(selected.group),btn('重置示例',draw,'plain','undo'));
  body.replaceChildren(detail,box,control,propsArea);
  if(selected.width)box.classList.add('sample-page');
  if(selected.name==='Overview'||selected.name==='DropOverlay'){
   box.tabIndex=0;box.setAttribute('aria-label','点按此处后可使用示例快捷键')
  }
 };
 const set=k=>{
  selected=library.find(c=>c.name===k);
  rememberView('#components/'+selected.name);
  draw()
 };
 const find=P.SearchBox({hint:'筛选组件',onChange:v=>{const t=v.toLowerCase().trim();for(const e of menu.querySelectorAll('button'))e.hidden=!(e.textContent+e.dataset.name).toLowerCase().includes(t);for(const g of menu.children)g.hidden=![...g.querySelectorAll('button')].some(e=>!e.hidden)}});
 groups.forEach(title=>{
  const n=div('lib-group',tag(title));
  library.filter(x=>x.group===title).forEach(c=>{
   const b=btn(c.title,()=>set(c.name));b.dataset.name=c.name;n.append(b);picker.append(attr(h('option','',c.title+' ／ '+c.name),{value:c.name}))
  });
  menu.append(n)
 });
 picker.onchange=()=>set(picker.value);aside.append(find,menu);const shell=div('lib-shell',aside,picker,body);
 main.append(labTop('组件库','同一组组件用于形态样张和交互场景，示例可独立切换状态。',tag(library.length+' 项')),shell);
 draw();const focusItem=menu.querySelector('[aria-pressed=true]');if(focusItem)menu.scrollTop=Math.max(0,focusItem.offsetTop-menu.clientHeight*.40)
}
function drawMethod(){
 const left=div('method-columns');
 const line1=div('ps-apart',tag('编辑器'),key('Q'));
 const block=div('code-lines',
  h('code','',span('method-blue','fn '),'screen() {'),
  h('code','','    ',span('method-green','place'),'(&windows);'),
  h('code','','}'));
 const top=div('method-source',line1,block,h('strong','','layout.rs'));
 const low=div('method-result',div('ps-apart',tag('终端'),key('W')),div('ps-stack',P.Status({text:'测试通过',tone:'ok'}),h('code','','12 passed  ·  0 failed')));
 const code=P.JoinedSurface({parts:[top,low],joins:['pair'],title:'编辑器与终端联动'});
 code.classList.add('method-code');
 const codeGrip=P.PullHandle({joint:code.joints[0],linked:true,label:'编辑器与终端联动',onChange:v=>{
  const unit=code.closest('.method-unit');
  unit.querySelector('h3').textContent=v?'一起移动的窗口':'各自移动的窗口';
  unit.querySelector('.method-desc').textContent=v?'两块内容各有标题，共用连续的外轮廓。拉开连接处，编辑器和终端各自恢复独立边界。':'分开后保留标题、快捷键与顺序。点按中缝或向上拖回，恢复联动。'
 }});
 code.joints[0].append(codeGrip);
 const card=(name,sty,i)=>div('method-picture',div('method-photo '+sty),div('ps-apart',h('strong','',name),P.Sequence({index:i})));
 const photo=div('method-photos',card('海面.tif','ps-sea',1),card('雾.tif','ps-fog',2));
 const show=P.JoinedSurface({parts:[
  div('method-show',div('ps-apart',tag('观众画面'),ic('screen')),div('ps-stack',P.Status({text:'正在输出',tone:'ok'}),h('strong','','产品演示.pdf'))),
  div('ps-apart',span('','仅输出此窗口'),ic('document'))
 ],joins:['child'],title:'观众画面及范围'});
 const concealed=div('method-private',div('ps-apart',tag('仅自己可见'),ic('lock')),h('strong','','讲解提纲.md'));
 const stage=div('method-stage',show,concealed);
 const data=[
  ['01','挑选素材','独立的文件','底色与圆角一致，图像保持矩形。完整间隙保留各自的边界，数字只标出选择顺序。',photo,'pick','试用多窗选择'],
  ['02','编写和调试','一起移动的窗口','两块内容各有标题，共用连续的外轮廓。拉开连接处，编辑器和终端各自恢复独立边界。',code,'shape','试用窗口联动'],
  ['03','讲解与协作','共享范围与私人资料','输出窗口和范围说明用浅开口相连。私人提纲隔开一段完整空白，并明确标注可见范围。',stage,'stage','试用演示输出']
 ];
 data.forEach(([no,scene,name,desc,view,to,link])=>{
  const specimen=div('method-figure',view);
  const unit=h('section','method-unit',div('ps-apart method-unit-head',tag(no),tag(scene)),specimen,h('h3','',name),txt(desc,'method-desc'),jump(to,link));
  left.append(unit)
 });
 let showGuides=false;
 const g=toggle(btn('显示对齐线',()=>{
  showGuides=!showGuides;toggle(g,showGuides);
  g.querySelector('span').textContent=showGuides?'隐藏对齐线':'显示对齐线';attr(g,{'aria-label':g.querySelector('span').textContent});left.classList.toggle('guides',showGuides)
 },'subtle','grid'),false);
 const spacing=seg(['舒展','紧凑'],0,i=>{left.classList.toggle('dense',!!i);[...code.joints,...show.joints].forEach(j=>j.refresh())},'信息密度');
 const toolbar=div('ps-line method-controls',g,spacing);
 const cases=div('method-demo',labTop('从轮廓到窗口关系','同样的颜色、字体与圆角，根据任务决定连接哪两块内容。',toolbar),left);
 const rules=div('method-rules');
 const rows=[
 ['先划分内容','从操作结果判断边界。两个对象可分别移动，就各自保留完整外缘。标题、解释和操作只作用于同一对象，放在同一底面上。','组件','components/JoinedSurface'],
 ['用空白切分轮廓','把两段同色面板对齐，在边缘留出内凹圆头。圆头与直边相切，中间保持连通。只在需要表达从属或联动的地方开口。','调整开口','shape'],
 ['用排版安排阅读','标题、对象名和说明共用起始线。标题靠位置和字重突出，同组行距紧，跨组留白大。缩到工具条时先收短留白，再精简文字。','字体','values/type'],
 ['保持前景清晰','图像与渐变放在操作面之外。深色模式换前景和底面，保留明度层级。只在需要辨认选中、目标和风险时引入颜色，同时保留文字或符号。','颜色','values/color'],
 ['让动作解释变化','替换时固定主窗口。联动解除时只收窄连接处。按键、撤销、暂停共享立即生效。开启减少动效后跳过中间帧。','试用换窗','drop'],
 ['确定缩小后的取舍','主窗、参考窗的角色跨屏保留。手机先固定带时间的参考值，再逐窗查看大图。触控目标加大，输入权限按窗口单独处理。','手机','phone']
 ];
 rows.forEach(([name,desc,more,to])=>rules.append(div('method-rule',h('h3','',name),txt(desc),jump(to,more))));
 const specs=div('method-analysis',
  heading('从样张提取比例','尺寸以逻辑像素计。每项左边为截图估算，右边为 PaneSet 预览值。'),
  div('method-metrics',...[
   ['参考宽度','约 202','360'],['外圆角','约 9','16'],['左右内边距','约 12','22'],['大开口高度','约 12','22'],['小开口高度','约 5','8']
  ].map(([a,b,c])=>div('method-metric',tag(a),div('ps-line',span('method-raw',b),ic('arrow'),h('strong','',c))))),
  small('约 4.5% 的圆角和 6% 的内边距用于宽松面板。工具条开口收至 6，手机端操作目标至少 48。联动行程与断开阈值由原型设定。')
 );
 return div('method-wrap',cases,heading('换一个场景，怎样决定画法'),rules,specs)
}
function drawStudy(){
 const entries=[
 ['参考视频','Julian Fella · Linked Panels','暖白表面随拉动伸长、变窄、分离。黑色短标题沿左缘对齐，次要文字降低对比。','借用轮廓与动作的因果关系。选窗和演示无需重复视频中的三段结构。','https://visualexplorer.app/p/linked-panels-by-juli-fella-f9876b'],
 ['视觉分组','Nielsen Norman Group · 共同区域','同一边界内的元素容易被看作一组。可见边界可以改变读者对邻近元素的归类。','让内容与从属操作共用一块实色面。独立窗口之间保留完整间隙。','https://www.nngroup.com/articles/common-region/'],
 ['设计奖档案 · 品牌','D&AD 2023 · Mode','Gretel 为 Mode 设计了可变的模块图形与字体，使品牌能够适应探索和分析两类场景。','从双窗标志提取连接方式。只在归属或行为变化时改变界面轮廓。','https://www.dandad.org/work/d-ad-awards-archive/mode-brand-identity'],
 ['设计奖档案 · 工作流','Red Dot 2021 · NX Studio','同一窗口容纳浏览、处理和编辑。界面沿从左到右的顺序组织任务。','先选窗、后预览，再确认。常用布局留在手边，不另开向导。','https://www.red-dot.org/project/nx-studio-77714'],
 ['设计奖档案 · 分屏','iF · Opera One R2','浏览器将分屏、可移动媒体和命令入口放在一个模块化界面里。','主文档保持原位，替换次要窗口。快捷键切换布局时保留当前选择。','https://ifdesign.com/en/winner-ranking/project/opera-one-r2/706995'],
 ['设计奖档案 · 对照','iF · Whale','侧栏支持辅助任务，分屏可以并排查看相互关联的网页。','桌面上并排查看。手机上固定一个带时间的参考值，把空间让给当前窗口。','https://ifdesign.com/en/winner-ranking/project/whale-new-way-to-browse-the-web/285858'],
 ['设计奖档案 · 信息层级','Apple Design Awards 2024 · Crouton','在同一产品里处理查找、计划和烹饪。执行任务时突出当前最需要的信息。','选窗阶段显示候选和键位，拖动阶段只突出落点和原窗口去向。','https://developer.apple.com/design/awards/2024/'],
 ['设计奖档案 · 识别','Apple Design Awards 2023 · Flighty','沿用机场已有的信息呈现习惯，让乘客更容易找到关键资料。','保留真实窗口标题、缩略图和熟悉的键帽。专用图形只解释窗口之间的关系。','https://developer.apple.com/news/?id=970ncww4'],
 ['设计奖档案 · 开发','Apple Design Awards 2025 · Play','原型基于原生 SwiftUI 框架，交互和开发结构可以对应。','让组件示例、交互演练和令牌表读取同一份变量，再导出原生颜色与尺寸。','https://developer.apple.com/design/awards/2025/'],
 ['标志流程','kaankiziltug · logo-design-skill','以黑白概念、小尺寸、反白和轮廓检查推动选型。','比较双窗、字母和机器人三稿，确认错位双窗后再制作小尺寸、字标和套件。','https://github.com/kaankiziltug/logo-design-skill']
 ];
 const rows=div('research-grid');
 rows.append(div('study-row study-header',tag('来源'),tag('原案例的设计'),tag('PaneSet 的取舍')));
 entries.forEach(([type,title,what,why,to])=>rows.append(div('study-row',div('ps-stack',tag(type),ext(to,title)),txt(what),txt(why))));
 main.append(drawMethod(),labTop('调研与取舍','参考片用于分析轮廓与运动，获奖案例用于比较品牌、交互与工作流程。'),rows,
 heading('适用边界','键位、文件名、真实窗口内容和安全提示保持稳定。授权与断线使用文字、动作和状态共同表达。'),
 div('ps-line study-links',ext('https://rsms.me/inter/','Inter'),ext('https://github.com/google/fonts/tree/main/ofl/notosanssc','Noto Sans SC'),jump('shape','返回形态演练')))
}
startup()
})();