
const docs=[
 {id:0,hot:'Q',name:'年度预算.xlsx',short:'年度预算',app:'表格',kind:'sheet',amount:'48,600',icon:'table',title:'采购预算'},
 {id:1,hot:'W',name:'乙方报价.pdf',short:'乙方报价',app:'文档',kind:'quote',amount:'46,200',icon:'document',title:'设备报价单'},
 {id:2,hot:'E',name:'采购合同.docx',short:'采购合同',app:'文稿',kind:'contract',icon:'document',title:'设备采购合同'},
 {id:3,hot:'A',name:'丙方报价.pdf',short:'丙方报价',app:'文档',kind:'bid',amount:'47,500',icon:'document',title:'采购与交付'},
 {id:4,hot:'S',name:'项目提案.pptx',short:'项目提案',app:'演示',kind:'deck',icon:'photo',title:'潮汐研究站'},
 {id:5,hot:'D',name:'评审记录.md',short:'评审记录',app:'笔记',kind:'memo',icon:'edit',title:'评审纪要'}
];
function ContentPreview({id=0}={}){
 const item=docs[id],sheet=div('ps-content ps-'+item.kind);
 attr(sheet,{'aria-hidden':'true'});
 const p=div('ps-page');
 const textline=(content,cls='')=>span(cls,content);
 const norm=(x,y,z)=>div('ps-data-row',span('',x),span('',y),span('',z));
 const lines=(rows)=>div('ps-lines',rows.map(len=>{const line=span('');line.style.width=len+'%';return line}));
 if(id===0){
  const cols=div('ps-cols',...['A','B','C','D','E'].map(c=>span('',c)));
  const nums=[['1','采购明细','数量','单价','预算'],['2','显示器','10','2,180','21,800'],['3','扩展坞','10','650','6,500'],['4','固态硬盘','12','740','8,880'],['5','支架','12','420','5,040'],['6','配件','20','319','6,380'],['7','合计','','','48,600']];
  p.append(cols,...nums.map(a=>div('ps-numbers',a.map(v=>span('',v)))))
 }else if(id===1){
  p.append(div('ps-apart',span('ps-paper-brand','Atelier B'),span('','Q2 / 04')),h('b','',item.title),norm('项目','数量','金额'),norm('外接显示器','10','20,800'),norm('扩展与存储','22','14,400'),norm('支架与附件','32','11,000'),div('ps-apart ps-total',span('','报价合计'),span('','¥ '+item.amount)))
 }else if(id===2){
  p.append(h('b','',item.title),span('','甲方与乙方就以下条款达成一致。'),lines([100,89,74]),h('strong','','一　采购与验收'),lines([100,98,91,68]),h('strong','','二　交付日期'),lines([100,95,70]))
 }else if(id===3){
  const chart=svg('M0 37L14 30L28 33L44 19L57 23L71 11L84 13L100 2','0 0 100 40');
  chart.setAttribute('preserveAspectRatio','none');
  p.append(span('','C　/　丙方报价'),h('b','','¥ '+item.amount),chart,div('ps-apart',span('','01 月'),span('','06 月')))
 }else if(id===4){
  p.classList.add('ps-sea');
  p.append(span('','项目提案　/　01'),h('b','',item.title),span('','Tidal Observatory'))
 }else{
  p.append(span('','项目　/　采购'),h('b','',item.title),...['核对年度预算','确认乙方付款条件','对比两家报价','标记交付日期'].map((v,i)=>div('ps-note-row',span('',i<2?'✓':''),v)))
 }
 sheet.append(p);return sheet;
}
function WindowTile({id,index=0,hotkey,focused=false,onPress}){
 const item=docs[id],keyName=hotkey||item.hot;
 const n=toggle(action(item.name,[div('ps-thumb',ContentPreview({id}),span('ps-hint',Keycap({text:keyName})),index?Sequence({index}):null),div('ps-tile-info',ic(item.icon,'sm'),span('ps-clip',item.name))],onPress,'ps-tile'),index>0);
 n.dataset.id=id;n.dataset.focused=String(focused);attr(n,{'aria-keyshortcuts':keyName,title:item.name+(index?' · 第 '+index+' 位':' · 未选择'),'aria-label':item.name+'，'+keyName+(index?'，第 '+index+' 位':'，未选择')});return n
}
function DisplayPicker({active=0,onChange}={}){
 return seg([['主屏','screen'],['副屏','screen']],active,onChange,'目标屏幕');
}
function Divider({ratio=61,onChange}={}){
 const n=attr(h('input','ps-divider'),{type:'range',min:25,max:75,value:ratio,'aria-label':'左侧窗口占比'});
 n.oninput=()=>onChange?.(+n.value);
 return n;
}
function Frame({id=0,index=1,active=false,control}={}){
 const item=docs[id],title=attr(span('ps-clip',item.short,span('ps-suffix',item.name.slice(item.short.length))),{title:item.name});
 const n=div('ps-frame',div('ps-window-title',index?Sequence({index}):null,title,control),ContentPreview({id}));n.dataset.active=String(active);
 return n;
}
function OrderList({ids,onMove,onRemove}){
 const n=div('ps-order');
 if(!ids.length)n.append(txt('请先选择窗口。','ps-muted'));
 ids.forEach((id,i)=>{
  const item=docs[id];
  const prev=ib('up','上移 '+item.name,()=>onMove?.(i,-1)),next=ib('down','下移 '+item.name,()=>onMove?.(i,1));
  prev.disabled=i===0;next.disabled=i===ids.length-1;
  n.append(div('ps-order-row',Sequence({index:i+1}),span('ps-clip',item.name),div('ps-line',prev,next,ib('x','取消选择 '+item.name,()=>onRemove?.(id)))))
 });return n
}
const layouts=['auto','split','main','grid'];
const layoutNames=['自动','等分','主辅','网格'];
function LayoutSelector({value=0,onChange}={}){
 const n=seg(layoutNames.map((x,i)=>[x,layouts[i]]),value,onChange,'布局');
 n.classList.add('ps-layout-choose');
 [...n.children].forEach((el,i)=>attr(el,{title:'Alt+'+i,'aria-keyshortcuts':'Alt+'+i}));
 return n
}
function resolveLayout(choice,count){
 if(count===1)return 'split';
 if(choice===0)return count===3?'main':count<=2?'split':'grid';
 if(choice===1&&count>3)return 'grid';
 return layouts[choice]
}
function layoutGrid(root,mode,count,ratio){
 root.dataset.layout=mode;
 if(!count)return;
 let columns=count<=1?1:mode==='grid'?Math.ceil(Math.sqrt(count)):mode==='rows'?1:mode==='main'||mode==='aux'?2:count;
 const stacked=count>1&&['main','aux'].includes(mode);
 root.style.gridTemplateColumns=stacked?(mode==='main'?ratio+'fr '+(100-ratio)+'fr':(100-ratio)+'fr '+ratio+'fr'):'repeat('+columns+',minmax(0,1fr))';
 root.style.gridTemplateRows='repeat('+Math.max(1,stacked?count-1:Math.ceil(count/columns))+',minmax(0,1fr))';
 if(stacked){const first=root.firstElementChild;first.style.gridColumn=mode==='main'?'1':'2';first.style.gridRow='1 / '+count}
}
function Arrangement({ids,mode='main',ratio=61,linked=false,onChange}){
 const root=div('ps-arranged');
 attr(root,{role:'group','aria-label':linked?'活组预览':'排布预览'});
 let order=[...ids];
 const build=()=>{
  const windows=order.map((id,i)=>Frame({id,index:i+1}));
  const grid=div('ps-frame-grid',windows);
  layoutGrid(grid,mode,windows.length,ratio);
  const state=Status({text:linked?'已联动':'独立窗口'});
  const splitBar=Divider({ratio,onChange:r=>{ratio=r;renderChanges()}});
  const strip=div('ps-arrange-actions');
  const renderChanges=()=>{
   layoutGrid(grid,mode,windows.length,ratio);
   strip.replaceChildren(state,windows.length>=2&&mode==='main'?splitBar:span(''),GroupToolbar({linked,ratio,onSwap:()=>{if(order.length>1){[order[0],order[1]]=[order[1],order[0]];build()}},onLink:v=>{linked=v;state.lastChild.textContent=v?'已联动':'独立窗口';attr(root,{'aria-label':v?'活组预览':'排布预览'})},onUndo:()=>onChange?.('undo')}));
  };
  if(windows.length>1)renderChanges();else strip.append(btn('撤销排布',()=>onChange?.('undo'),'subtle','undo'));
  root.replaceChildren(grid,strip)
 };
 build();return root
}

function Miniature({count=2,layout='main',linked=true,ratio=61}={}){
 const n=div('ps-miniature ps-fog');
 n.setAttribute('aria-label',(linked&&count>1?'预览联动':'独立排布')+' · '+count+' 窗');
 const cell=i=>div('ps-mini-cell',String(i));
 const chain=(a,axis='x')=>{
  if(a.length===1)return a[0];
  const g=JoinedSurface({parts:a,axis,joins:a.slice(1).map(()=>linked?'tight':'apart'),compact:true});
  g.classList.add('ps-mini-chain');return g
 };
 let content;
 if(count===1)content=cell(1);
 else if(layout==='main'){
  content=chain([cell(1),chain(Array.from({length:count-1},(_,i)=>cell(i+2)),'y')]);
  content.firstElementChild.style.flexGrow=ratio;content.lastElementChild.style.flexGrow=100-ratio;
 }else if(layout==='grid'&&count>2){
  const w=Math.ceil(count/2);content=chain([chain(Array.from({length:w},(_,i)=>cell(i+1))),chain(Array.from({length:count-w},(_,i)=>cell(i+w+1)))],'y')
 }else content=chain(Array.from({length:count},(_,i)=>cell(i+1)));
 n.append(content);return n
}


const shortcutsCatalog=[
 {id:'screen',title:'本屏选窗',detail:'只列出当前显示器上的窗口，确认后排布',keys:'Ctrl+Shift+2',icon:'screen'},
 {id:'summon',title:'打开窗口总览',detail:'打开总览并选中当前窗口',keys:'Ctrl+Alt+Space',icon:'grid'},
 {id:'all',title:'排布当前屏幕',detail:'直接排布当前屏幕上的窗口',keys:'Ctrl+Shift+1',icon:'split'},
 {id:'recent',title:'最近两窗并排',detail:'并排最近使用的两个窗口',keys:'Ctrl+Alt+2',icon:'swap'},
 {id:'undo',title:'撤销上次排布',detail:'恢复上次排布前的位置和大小',keys:'Ctrl+Alt+Z',icon:'undo'}
];
const shortcutDefaults=shortcutsCatalog.map(x=>x.keys);
function keyMap(values=shortcutDefaults){
 const slots=values.length===3?[values[0],undefined,values[1],values[2],undefined]:values;
 return shortcutDefaults.map((v,i)=>slots[i]??v)
}
const modifierDefaults=['Ctrl','Shift'];
const modifierNames=['Ctrl','Alt','Shift','Win'];
function heldModifiers(e){return modifierNames.filter((_,i)=>[e.ctrlKey,e.altKey,e.shiftKey,e.metaKey][i])}
function eventShortcut(e){
 const key=e.code.replace(/^(Digit|Key)/,'');
 return heldModifiers(e).concat(key).join('+')
}
function Overview({initial=[0],group=false,onApply,shortcuts=shortcutDefaults}={}){
 const bindings=keyMap(shortcuts);
 const actionFor=e=>shortcutsCatalog[bindings.indexOf(eventShortcut(e))]?.id;
 const edits=[];
 function remember(id){
  edits.push({order:[...ids],id});
 }
 function undoSelection(){
  const edit=edits.pop();if(!edit)return;
  ids=edit.order;cursor=matched().findIndex(x=>x.id===edit.id);dirty=true;
  drawGrid();drawResult();live.textContent='已撤销选择，当前选中 '+ids.length+' 个窗口'
 }
 const root=attr(div('ps-overview'),{tabindex:-1,'aria-label':'选窗排布'});
 let ids=[...initial],mode=0,joined=group,scope=0,screen=0,filter='',cursor=-1,applied=false,defaultState,dirty=false;
 const matched=()=>docs.filter(x=>(!scope||x.id<4)&&(!filter||(x.name+' '+x.app+' '+x.title).toLowerCase().includes(filter.toLowerCase())));
 const state=()=>({ids:[...ids],mode,joined,scope,screen});
 const live=attr(span('ps-sr'),{'aria-live':'polite'});
 const head=div('ps-ov-head'),work=div('ps-ov-work'),foot=div('ps-ov-foot'),grid=div('ps-window-grid'),right=div('ps-compose');
 const query=SearchBox({hint:'搜索窗口　Ctrl F',onChange:v=>{filter=v;cursor=-1;drawGrid()}});
 const input=query.querySelector('input');
 const scopeButton=seg(['全部','本屏'],scope,i=>scopeTo(i),'窗口范围');
 const monitors=DisplayPicker({active:screen,onChange:i=>{screen=i;dirty=true;drawResult()}});
 const summary=h('h2','','选窗排布');
 head.append(summary,scopeButton,query,monitors);
 work.append(grid,right);
 root.append(head,work,foot,live);
 function scopeTo(i){
  edits.length=0;scope=i;scopeButton.select(scope,false);cursor=-1;
  if(i)ids=ids.filter(id=>id<4);
  drawGrid();drawResult();
 }
 function reset(){
  edits.length=0;ids=[...initial];mode=0;joined=group;scope=0;screen=0;dirty=false;cursor=-1;filter='';input.value='';
  scopeButton.select(0,false);monitors.select(0,false);query.querySelector('button').hidden=true;
  drawGrid();drawResult()
 }
 function activate(id){
  if(id==null)return;remember(id);cursor=-1;dirty=true;
  if(ids.includes(id))ids=ids.filter(x=>x!==id);else ids.push(id);
  drawGrid();drawResult();live.textContent='已选 '+ids.length+' 个窗口';
 }
 function drawGrid(){
  const list=matched();grid.replaceChildren();
  if(!list.length){grid.append(EmptyState({title:'没有匹配的窗口',detail:'换个关键词，或按 Esc 清空搜索'}));return}
  list.forEach((x,i)=>grid.append(WindowTile({id:x.id,hotkey:docs[i].hot,index:ids.indexOf(x.id)+1,focused:cursor===i,onPress:()=>activate(x.id)})))
 }
 function move(i,dy){
  const to=i+dy;if(i<0||to<0||to>=ids.length)return;
  remember(ids[i]);[ids[i],ids[to]]=[ids[to],ids[i]];dirty=true;
  drawGrid();drawResult()
 }
 function apply(){
  if(!ids.length)return;
  defaultState=state();applied=true;
  const k=resolveLayout(mode,ids.length);
  const board=Arrangement({ids,mode:k,linked:joined&&ids.length>1,onChange:undo});
  const msg=Status({text:(screen?'副屏':'主屏')+' · 已排布 '+ids.length+' 个窗口',tone:'ok'});
  const exit=btn('返回选窗',undo,'subtle','left','Esc');
  head.replaceChildren(h('h2','','排布结果'),msg,exit);work.replaceChildren(board);root.dataset.applied='yes';
  foot.replaceChildren(label('交互示例仅调整此页内的窗口。'),btn('撤销排布',undo,'plain','undo','Ctrl+Z'));
  if(onApply)onApply(defaultState);
 }
 function undo(){
  if(!applied)return;applied=false;root.dataset.applied='no';
  ids=[...defaultState.ids];head.replaceChildren(summary,scopeButton,query,monitors);work.replaceChildren(grid,right);drawGrid();drawResult()
 }
 function drawResult(){
  const count=ids.length;
  const layout=LayoutSelector({value:mode,onChange:i=>{dirty=true;mode=i;drawResult()}});
  const heading=div('ps-apart',h('strong','','排布预览'),label((screen?'副屏':'主屏')+' · '+count+' 窗'));
  const pre=count?Miniature({layout:resolveLayout(mode,count),count,linked:joined}):txt('点选窗口或按左上角字母键。','ps-muted');
  const a=div('ps-stack ps-compose-top',heading,div('ps-preview-slot',pre),layout);
  const link=Switch({text:'排布后联动',checked:joined,onChange:v=>{joined=v;dirty=true;drawResult()}});
  const note=count<2?(count?'单窗排布':'等待选择'):joined?'可一起移动和调整':'窗口可独立移动';
  const b=div('ps-stack ps-compose-bottom',div('ps-apart',span('',count<2?'多窗时联动':'排布后联动'),link),OrderList({ids,onMove:move,onRemove:activate}));
  const grouping=JoinedSurface({parts:[a,b],joins:['child'],title:'布局与排布顺序'});
  grouping.classList.add('ps-rail');
  right.replaceChildren(grouping);
  const applyButton=btn('确认排布',apply,'primary',null,'Enter');applyButton.disabled=count===0;
  foot.replaceChildren(div('ps-footkeys',span('',key('W'),' 字母选窗'),span('',key('Alt+2'),' 主辅'),span('',key('Alt+G'),' 联动'),span('',key('Esc'),' 取消')),div('ps-final',label(note),applyButton));
 }
 function handle(e){
  if(e.isComposing||e.repeat||e.defaultPrevented||e.getModifierState?.('AltGraph'))return;
  const code=e.code,k=e.key.toLowerCase(),alt=e.altKey&&!e.shiftKey&&!e.ctrlKey&&!e.metaKey,plain=!e.altKey&&!e.shiftKey&&!e.ctrlKey&&!e.metaKey;
  const stop=()=>{e.preventDefault();e.stopPropagation();if(doc.activeElement!==input&&!applied&&k!=='enter')root.focus({preventScroll:true})};
  if(applied){
   if((plain&&k==='escape')||eventShortcut(e)==='Ctrl+Z'||actionFor(e)==='undo'){stop();undo()}
   return
  }
  if(e.ctrlKey&&!e.shiftKey&&!e.altKey&&!e.metaKey&&k==='f'){stop();input.focus();input.select();return}
  if(doc.activeElement===input){
   if(k==='escape'){stop();if(input.value){input.value='';input.dispatchEvent(new Event('input'))}else input.blur()}
   if(k==='enter'&&matched().length){stop();activate(matched()[0].id);if(!e.shiftKey)input.blur()}
   return
  }
  if(eventShortcut(e)==='Ctrl+Z'){stop();undoSelection();return}
  const action=actionFor(e);
  if(action){
   stop();if(action==='undo')return;
   reset();
   if(action==='summon')return;
   if(action==='recent'){ids=[0,1];apply();return}
   scopeTo(1);if(action==='all'){ids=matched().map(x=>x.id);apply()}return
  }
  if(e.ctrlKey&&!e.altKey&&!e.shiftKey&&!e.metaKey&&k==='enter'&&!filter&&!dirty&&!scope){stop();ids=[0,1];apply();return}
  if(plain&&k==='escape'){stop();if(filter){input.value='';input.dispatchEvent(new Event('input'))}else reset();return}
  if(plain&&k==='enter'&&!(e.target instanceof HTMLButtonElement)){stop();apply();return}
  if(plain&&/^Key[QWEASD]$/.test(code)){stop();const i='QWEASD'.indexOf(code.slice(3));activate(matched()[i]?.id);return}
  if(plain&&k.startsWith('arrow')&&matched().length){
   stop();const c=getComputedStyle(grid).gridTemplateColumns.split(' ').length;
   const v={arrowright:1,arrowleft:-1,arrowdown:c,arrowup:-c}[k]||0;
   cursor=Math.min(matched().length-1,Math.max(0,cursor<0?0:cursor+v));drawGrid();return
  }
  if(plain&&code==='Space'&&cursor>=0){stop();activate(matched()[cursor]?.id);return}
  if(alt){
   if(['0','1','2','3'].includes(k)){stop();mode=+k}
   else if(k==='s'){stop();if(ids.length<2)return;remember(ids[0]);ids.push(ids.shift());drawGrid()}
   else if(k==='g'){stop();joined=!joined}
   else if(k==='l'){stop();scopeTo(1-scope);return}
   else if(k==='m'){stop();screen=1-screen;monitors.select(screen,false)}
   else if(k==='arrowup'||k==='arrowdown'){stop();let idx=cursor>=0?ids.indexOf(matched()[cursor]?.id):ids.length-1;if(idx>=0)move(idx,k==='arrowup'?-1:1);return}
   else return;
   dirty=true;drawResult()
  }
 }
 root.handle=handle;root.getState=state;root.apply=apply;root.undo=undo;root.reset=reset;root.activate=activate;root.query=input;drawGrid();drawResult();return root;
}


function DropOverlay({onDrop,modifiers=modifierDefaults}={}){
 const modifierText=modifiers.join(' + ');
 function matches(e){
  const held=heldModifiers(e);
  return !e.getModifierState?.('AltGraph')&&modifiers.length>0&&held.length===modifiers.length&&modifiers.every(m=>held.includes(m))
 }
 const root=div('ps-drop'), header=div('ps-drop-head'), reserve=div('ps-reserve'), area=div('ps-drop-area ps-fog'),note=attr(div('ps-notice'),{'aria-live':'polite'}), bottom=div('ps-drop-bottom');
 let other=1,next=3,main=0,undo=[],drag=null,ready=false,aim=false,ratio=61,linked=true,mode=1,candidate,secondary,primary,pair,controls,preview;
 const tabs=seg([['等分','split'],['主辅','main']],mode,i=>{change(i);setMessage()});
 function place(){
  pair.firstElementChild.style.flex='0 0 calc('+ratio+'% - var(--joint-row) * '+(ratio/100)+')';pair.lastElementChild.style.flex='1 1 0%';
 }
 function setMessage(text){
  const a=docs[next].short,b=docs[other].short;
  let m=text||(aim?'松开替换'+b+'，预算表保持原位。':ready?'移到右侧窗口，松开鼠标完成替换。':'按住 '+modifierText+'，拖动'+a+'到右侧。');
  note.replaceChildren(text?ic('check'):ic(aim?'swap':'hand'),span('',m))
 }
 function mark(v){
  if(aim===v)return;aim=v;
  root.dataset.aim=String(aim);pair.setLinked(linked&&!aim);
  secondary.classList.toggle('ps-aim',aim);
  preview.hidden=!aim;setMessage()
 }
 function restore(){
  if(!undo.length){setMessage('当前没有可撤销的替换。');return}
  [other,next]=undo.pop();draw();setMessage('已撤销，'+docs[other].short+'回到右侧。')
 }
 function cancel(){
  if(!ready&&!drag)return;
  const ptr=drag?.id;drag=null;ready=false;mark(false);
  if(ptr!=null&&candidate.hasPointerCapture(ptr))candidate.releasePointerCapture(ptr);
  root.dataset.drag='no';setMessage('已取消，窗口位置不变。')
 }
 function commit(){
  undo.push([other,next]);if(undo.length>10)undo.shift();
  drag=null;ready=false;aim=false;
  [other,next]=[next,other];draw();
  setMessage(docs[other].short+'已换入，'+docs[next].short+'已回到原位。');
  if(onDrop)onDrop(other)
 }
 function dragStart(e){
  if(e.button!==0||drag)return;
  if(e.pointerType==='mouse'&&!matches(e)){
   setMessage('请只按住 '+modifierText+'。也可以直接点“替换右侧”。');return
  }
  e.preventDefault();drag={id:e.pointerId,type:e.pointerType};ready=true;candidate.setPointerCapture(e.pointerId);root.dataset.drag='yes';setMessage()
 }
 function hit(e){
  const b=secondary.getBoundingClientRect();
  return e.clientX>=b.left&&e.clientX<=b.right&&e.clientY>=b.top&&e.clientY<=b.bottom;
 }
 function move(e){
  if(!drag||e.pointerId!==drag.id)return;
  if(drag.type==='mouse'&&!matches(e)){cancel();return}
  mark(hit(e))
 }
 function draw(){
  root.dataset.drag='no';root.dataset.aim='false';
  candidate=div('ps-draggable',div('ps-apart ps-dragcaption',h('strong','',docs[next].name),ic('grip')),ContentPreview({id:next}));
  attr(candidate,{'aria-label':'拖动 '+docs[next].name});
  candidate.onpointerdown=dragStart;candidate.onpointermove=move;
  candidate.onpointerup=e=>{
   if(!drag||e.pointerId!==drag.id)return;
   move(e);if(drag&&aim)commit();else cancel();
  };
  candidate.onpointercancel=cancel;candidate.onlostpointercapture=e=>{if(drag&&e.pointerId===drag.id)cancel()};
  const top=div('ps-stack ps-source-top',txt('待换入','ps-muted'),candidate);
  const apply=btn('替换右侧',commit,'primary','swap','Enter');
  const foot=div('ps-stack ps-source-bottom',h('strong','','原窗口去向'),txt(docs[other].short+'会回到排布前的位置。','ps-muted'),apply);
  reserve.replaceChildren(JoinedSurface({parts:[top,foot],joins:['child'],title:'候选窗口与替换结果'}));
  primary=Frame({id:main,control:Status({text:'固定'})});
  preview=div('ps-drop-indicator',ic('swap','lg'),h('strong','','换入'+docs[next].short),txt('松开鼠标确认','ps-muted'));
  preview.hidden=true;
  secondary=Frame({id:other,index:2});secondary.append(preview);
  pair=JoinedSurface({parts:[primary,secondary],axis:'x',joins:[linked?'pair':'apart'],title:'当前排布'});
  pair.classList.add('ps-drop-pair');place();
  controls=div('ps-drop-tools',GroupToolbar({ratio,linked,onLink:v=>{linked=v;pair.setLinked(v);setMessage(v?'两窗将一起移动。':'两窗可以单独移动。')},onSwap:commit,onUndo:restore,swapLabel:'替换右侧窗口',undoDisabled:!undo.length}));
  const slot=btn('撤销',restore,'plain','undo','Ctrl+Z');slot.disabled=!undo.length;
  const reset=btn('取消',cancel,'plain',null,'Esc');
  bottom.replaceChildren(note,div('ps-line',slot,reset));
  header.replaceChildren(h('h2','','原位换窗'),tabs,span('ps-drop-keys',key('1'),' 等分　',key('2'),' 主辅　',key('Esc'),' 取消'));
  area.replaceChildren(pair,controls);
  root.replaceChildren(header,div('ps-drop-content',reserve,area),bottom);
  setMessage()
 }
 const change=i=>{mode=i;ratio=i?61:50;tabs.select(mode,false);place();
  const r=controls.querySelector('.ps-ratio');if(r)r.textContent=ratio+' ∶ '+(100-ratio);
 };
 root.handle=e=>{
  if(e.defaultPrevented||e.repeat)return;
  if(e.key==='Escape'){e.preventDefault();cancel();return}
  if(drag&&drag.type==='mouse'&&!matches(e)){cancel();return}
  if(eventShortcut(e)==='Enter'&&!drag&&!(e.target instanceof HTMLButtonElement)){e.preventDefault();commit();return}
  if(eventShortcut(e)==='Ctrl+Z'){e.preventDefault();cancel();restore();return}
  if(!e.metaKey&&(drag||!heldModifiers(e).length)&&['Digit1','Digit2'].includes(e.code)){e.preventDefault();change(e.code==='Digit1'?0:1)}
 };
 root.release=e=>{if(drag&&drag.type==='mouse'&&!matches(e))cancel()};
 root.addEventListener('wheel',e=>{if(drag&&Math.abs(e.deltaY)>0){e.preventDefault();change(1-mode)}},{passive:false});
 root.cancel=cancel;root.getState=()=>({other,next,ready,aim,ratio,linked});root.commit=commit;root.restore=restore;draw();return root
}
function KeyEditor({label:title,keys,onSave,occupied=[]}){
 let value=keys,active=false;
 const box=div('ps-key-edit');
 const status=attr(span('ps-edit-note'),{'aria-live':'polite'});
 const n=action('更改'+title,key(keys),()=>record(),'ps-key-button');
 function show(s=''){active=false;n.replaceChildren(key(value),ic('edit','sm'));n.dataset.active='false';status.textContent=s}
 function record(){active=true;n.dataset.active='true';n.replaceChildren('请按下组合键');status.textContent='Esc 取消';n.focus()}
 n.addEventListener('blur',()=>{if(active)show()});
 n.addEventListener('keydown',e=>{
  if(!active||e.key==='Tab'||e.isComposing||e.getModifierState?.('AltGraph'))return;
  e.preventDefault();e.stopPropagation();
  if(e.key==='Escape'){show();return}
  const modifiers=heldModifiers(e);
  if(['Shift','Control','Meta','Alt','AltGraph'].includes(e.key))return;
  if(!modifiers.length){status.textContent='请加上修饰键';return}
  if(!/^(Space|Digit[0-9]|Key[A-Z]|F([1-9]|1[0-9]|2[0-4]))$/.test(e.code)){status.textContent='请用字母、数字、空格或功能键';return}
  const candidate=eventShortcut(e);
  if(['Ctrl+F','Ctrl+Z','Alt+0','Alt+1','Alt+2','Alt+3','Alt+M','Alt+G','Alt+S','Alt+L','Alt+R'].includes(candidate)){status.textContent='选窗操作已占用';return}
  if(occupied.includes(candidate)&&candidate!==value){status.textContent='组合键已占用';return}
  if(onSave&&onSave(candidate)===false){status.textContent='组合键已占用';return}
  value=candidate;show('仅本次预览');
 });
 box.append(n,status);show();return box
}
function Settings({onChange,initial}={}){
 let keys=keyMap(initial?.keys),mods=[...(initial?.mods||modifierDefaults)],enabled=shortcutsCatalog.map((_,i)=>initial?.enabled?.[i]??true);
 const state=()=>({keys:[...keys],mods:[...mods],enabled:[...enabled]});
 const emit=()=>onChange?.(state());
 const root=div('ps-settings');
 const list=div('ps-stack ps-key-list');
 function rows(){
  const row=({title,detail,id},i)=>{
   const save=v=>{
    if(keys.some((x,j)=>x===v&&j!==i))return false;
    keys[i]=v;emit();return true
   };
   const editor=KeyEditor({label:title,keys:keys[i],onSave:save});
   const toggle=Switch({text:'启用'+title,checked:enabled[i],onChange:v=>{enabled[i]=v;entry.dataset.enabled=v;emit()}});
   const entry=SettingRow({title,description:detail,control:div('ps-line ps-binding',editor,toggle)});
   entry.dataset.enabled=enabled[i];entry.dataset.action=id;
   return entry
  };
  list.replaceChildren(...shortcutsCatalog.map(row))
 }
 const modsList=div('ps-mods');const feedback=attr(txt('多按或少按修饰键时，按普通拖动处理。','ps-muted'),{role:'status'});
 function buttons(){
  const names=modifierNames;
  modsList.replaceChildren(...names.map(m=>{
   const n=btn(m,()=>{
    const set=new Set(mods);set.has(m)?set.delete(m):set.add(m);
    if(!set.size){feedback.textContent='至少保留一个修饰键。';return}
    mods=names.filter(x=>set.has(x));buttons();emit();
    feedback.textContent=mods.includes('Win')?'包含 Win 时，系统数字快捷键保持原有行为。':'仅按住 '+mods.join(' + ')+' 时显示投放区域。'
   },'plain');
   return toggle(n,mods.includes(m))
  }))
 }
 function reset(){
  keys=[...shortcutDefaults];enabled.fill(true);mods=[...modifierDefaults];rows();buttons();
  feedback.textContent='已恢复本页的示例设置。';emit()
 }
 rows();buttons();
 const a=div('ps-stack ps-settings-a',div('ps-apart',h('h3','','键盘选窗'),ic('keyboard')),list);
 const b=div('ps-stack ps-settings-b',h('h3','','拖动排布'),modsList,feedback);
 const left=div('ps-set-aside',h('h2','','快捷键'),txt('键位用于选窗和换窗演练，刷新页面后恢复。','ps-muted'),btn('恢复示例键位',reset,'subtle','undo'));
 const side=JoinedSurface({parts:[a,b],title:'选窗与拖动',joins:['child']});side.classList.add('ps-settings-main');
 root.append(left,side);root.getState=state;return root
}
function TrayMenu({onSelect}={}){
 const n=div('ps-tray',div('ps-apart',Brand(),Status({text:'就绪',tone:'ok'})));
 shortcutsCatalog.forEach(({title,keys,icon})=>n.append(btn(title,()=>onSelect?.(title),'plain',icon,keys)));
 n.append(btn('快捷键设置',()=>onSelect?.('快捷键设置'),'plain','keyboard'));
 return n
}


function StageBar({state='off',count=2,onAction}={}){
 const active=state==='live',pending=state==='clear',paused=state==='paused',off=state==='off';
 const main=off?'打开输出':paused?'继续输出':pending?'更换来源':'暂停输出';
 const go=btn(main,()=>onAction?.(off||paused?'live':'paused'),'primary',active?'pause':'play');go.disabled=pending||count===0;
 const stop=btn('停止',()=>onAction?.('off'),'danger','stop');stop.disabled=off;
 const tag=Status({text:pending?'已清黑':active?'正在输出':paused?'已暂停':'未输出',tone:active?'ok':off?'normal':'warning'});
 const a=div('ps-compact-actions',tag,label(count+' 个来源')),b=div('ps-compact-actions',go,stop);
 const bar=JoinedSurface({parts:[a,b],axis:'x',compact:true,joins:['tight'],title:'演示控制'});bar.classList.add('ps-stage-bar');return bar
}
function OutputView({ids,state}){
 const n=attr(div('ps-output'),{role:'img','aria-label':state==='live'?'输出 '+ids.length+' 个授权窗口':'黑色空帧'});
 if(state==='live'&&ids.length){
  n.append(...ids.map(id=>ContentPreview({id})));layoutGrid(n,ids.length===3?'main':'split',ids.length,58)
 }
 return n
}
function Presentation({initialState='live'}={}){
 const n=div('ps-presentation'),body=div('ps-presentation-body'),toolbar=div('ps-stage-control'),meta=attr(div('ps-stage-meta'),{role:'status'});
 let ids=[0,1],state=initialState,timer,version=0;
 const sources=div('ps-stage-sources'),out=div('ps-screen-boundary');
 function refresh(){
  toolbar.replaceChildren(StageBar({state,count:ids.length,onAction:mode}));
  out.replaceChildren(OutputView({state,ids}));
  const note=state==='clear'?'旧画面已清空，正在切换来源。':state==='live'?'请在会议软件中只选“PaneSet 演示输出”窗口。':state==='paused'?'当前输出为黑色，继续后只展示已选窗口。':'输出窗口已关闭。';
  meta.replaceChildren(ic('screen'),span('',note));
  n.dataset.state=state
 }
 function mode(s){version++;clearTimeout(timer);state=s;refresh()}
 function replace(id){
  const prev=state;
  const changed=ids.includes(id)?ids.filter(i=>i!==id):[...ids,id];
  mode(prev==='live'||prev==='clear'?'clear':prev);
  ids=changed;const idNow=version;drawList();refresh();
  if(!ids.length){mode(prev==='off'?'off':'paused');return}
  if(state==='clear'){
   timer=setTimeout(()=>{if(version===idNow){state='live';refresh()}},num(n,'time-link'))
  }
 }
 function drawList(){
  const list=div('ps-stack ps-sources',...[0,1,4].map(id=>{
   const active=ids.includes(id);
   const b=toggle(action(docs[id].name,[ic(docs[id].icon),span('ps-clip',docs[id].name),active?ic('check'):ic('plus')],()=>replace(id),'ps-source'),active);
   return b
  }));
  const a=div('ps-stack',div('ps-apart',h('h3','','允许输出'),label(ids.length+' 窗')),list);
  const b=div('ps-stack',div('ps-line',ic('lock'),h('strong','','其他窗口不加入')),txt('弹窗和通知留在本机。更换来源时，输出先清黑。','ps-muted'));
  sources.replaceChildren(JoinedSurface({parts:[a,b],joins:['child'],title:'输出范围'}))
 }
 n.append(div('ps-apart ps-stage-header',h('h2','','演示输出'),toolbar),body,Message({text:'直接共享整个桌面仍可能显示弹窗标题。此处仅预览授权窗口的输出方式。',tone:'warning'}));
 body.append(sources,div('ps-live-screen',div('ps-apart ps-output-title',h('strong','','PaneSet 演示输出'),label('16 ∶ 9')),out,meta));
 drawList();refresh();n.mode=mode;n.change=replace;n.getState=()=>({state,ids:[...ids]});n.dispose=()=>clearTimeout(timer);
 return n
}
function ReferenceStrip({text='年度预算',price='48,600',time='14:32',onClear}={}){
 const p=div('ps-remote-value',span('','¥ '+price),ib('close','取消固定',onClear));
 return div('ps-reference-strip',div('ps-apart',div('ps-line',ic('pin','sm'),text),label(time+' 固定')),p)
}
function Remote({}={}){
 let current=1,pinned=true,online=true,input='read',notes={},clock='14:32',status='';
 const n=div('ps-remote'),device=div('ps-device'),desk=div('ps-host');
 const mode=()=>!online?'已断开':input==='requested'?'等待授权':input==='input'?'允许输入':'仅查看';
 function draw(){
  const item=docs[current];
  const deskTag=Status({text:mode(),tone:!online||input==='requested'?'warning':input==='input'?'ok':'normal'});
  const phoneTag=Status({text:mode(),tone:online&&input==='input'?'ok':'normal'});
  const disconnect=btn(online?'断开连接':'重新连接',()=>{online=!online;input='read';pinned=false;status=online?'已恢复查看，需要重新固定参考。':'连接已断开，画面已清空。';draw()},online?'plain':'primary',online?'unlink':'link');
  const approve=btn('允许本次输入',()=>{if(online&&input==='requested'){input='input';status='仅允许给当前报价添加备注。';draw()}},'primary','check');
  const deny=btn('拒绝',()=>{input='read';status='电脑端拒绝了本次请求。';draw()},'plain');
  const revoke=btn('收回输入权限',()=>{input='read';status='输入权限已收回。';draw()},'subtle','lock');
  const hostDetail=!online?'手机画面已清空。':input==='requested'?'手机申请在“'+item.name+'”添加备注。':input==='input'?'已允许手机编辑当前报价的备注。':'手机只能查看已授权的窗口。';
  const message=div('ps-stack ps-host-access',div('ps-apart',h('strong','','本机权限'),deskTag),txt(hostDetail,'ps-muted'),div('ps-line',input==='requested'?[approve,deny]:input==='input'?revoke:null,disconnect));
  const allowList=div('ps-host-list',...[0,1,3].map(id=>{
   const d=docs[id],chosen=online&&id===current;
   const hint=!online?'已断开':chosen?'正在查看':id===0?(pinned?'参考值已固定':'可固定参考值'):'可查看';
   const entry=div('ps-host-source',div('ps-line',ic(d.icon),span('ps-clip',d.name)),Status({text:hint,tone:chosen?'ok':'normal'}));
   return attr(entry,{'data-current':String(chosen),'data-id':String(id)})
  }));
  const choice=div('ps-stack ps-host-program',div('ps-apart',h('h3','',online?'授权窗口':'最近的授权范围'),label('电脑端')),allowList,online&&notes[current]?txt('备注 · '+notes[current],'ps-muted'):null);
  desk.replaceChildren(h('h2','','逐窗查看'),txt('手机保留一处参考值，把可用空间留给当前内容。','ps-muted'),JoinedSurface({parts:[choice,message],joins:['child'],title:'电脑端授权'}));
  const nav=div('ps-apart ps-phone-head',div('ps-line',Brand({kind:'mark'}),h('strong','','PaneSet')),phoneTag);
  if(!online){
   device.replaceChildren(nav,div('ps-idle',ic('unlink','lg'),h('h3','','连接已断开'),txt('重新连接后回到仅查看。','ps-muted'),btn('重新连接',()=>{online=true;input='read';status='仅查看';draw()},'primary','link')));
   return
  }
  const select=seg(['乙方报价','丙方报价'],current===1?0:1,i=>{
   if(current===(i===0?1:3))return;
   current=i===0?1:3;input='read';status='已切换查看窗口。';draw()
  },'当前报价');
  const top=pinned?ReferenceStrip({time:clock,onClear:()=>{pinned=false;status='';draw()}}):btn('固定预算金额',()=>{pinned=true;clock='14:32';status='已固定预算金额，示例时间 14:32。';draw()},'subtle','pin');
  const price=div('ps-quote-value',label(item.name),span('','¥ '+item.amount));
  const diff=pinned?txt('低于预算 ¥ '+(current===1?'2,400':'1,100'),'ps-muted'):null;
  const part=div('ps-stack ps-remote-doc',price,diff,ContentPreview({id:current}));
  const stack=JoinedSurface({parts:[top,part],joins:[pinned?'child':'apart'],title:'参考与当前内容'});
  stack.classList.add('ps-remote-stack');
  const field=attr(h('input','ps-note-field'),{type:'text',placeholder:'添加核对备注','aria-label':'添加核对备注',maxlength:42});field.value=notes[current]||'';
  const save=btn('保存',()=>{notes[current]=field.value.slice(0,42);input='read';status='本次预览已保存备注，恢复仅查看。';draw()},'primary');
  const req=btn(input==='requested'?'取消申请':'请求输入',()=>{input=input==='requested'?'read':'requested';status=input==='requested'?'请在电脑端确认。':'已取消申请。';draw()},'primary',input==='requested'?'close':'keyboard');
  const notice=attr(txt(status||'输入需由电脑端单独授权。','ps-muted'),{role:'status'});
  const edit=div('ps-phone-edit',notice,input==='input'?div('ps-line',field,save):req);
  device.replaceChildren(nav,select,stack,edit);
 }
 n.append(desk,device);draw();
 n.getState=()=>({online,input,current,pinned});return n;
}
