/* @ds-bundle: {"format":4,"namespace":"PaneSet","components":[{"name":"Brand"},{"name":"Icon"},{"name":"Button"},{"name":"IconButton"},{"name":"Keycap"},{"name":"Shortcut"},{"name":"Segmented"},{"name":"Switch"},{"name":"SearchBox"},{"name":"Slider"},{"name":"KeyEditor"},{"name":"SettingRow"},{"name":"Surface"},{"name":"Joint"},{"name":"JoinedSurface"},{"name":"PullHandle"},{"name":"RelationPair"},{"name":"ReferencePanel"},{"name":"Sequence"},{"name":"ContentPreview"},{"name":"WindowTile"},{"name":"Frame"},{"name":"LayoutPreview"},{"name":"Miniature"},{"name":"DisplayPicker"},{"name":"LayoutSelector"},{"name":"OrderList"},{"name":"Divider"},{"name":"GroupToolbar"},{"name":"Status"},{"name":"Message"},{"name":"UndoToast"},{"name":"EmptyState"},{"name":"TrayMenu"},{"name":"StageBar"},{"name":"OutputView"},{"name":"ReferenceStrip"},{"name":"Overview"},{"name":"Arrangement"},{"name":"DropOverlay"},{"name":"Settings"},{"name":"Presentation"},{"name":"Remote"}]} */

(function(){
'use strict';
const doc=document;
function h(tag,cls,...children){
 const n=doc.createElement(tag);if(cls)n.className=cls;
 for(const child of children.flat(Infinity))if(child!=null&&child!==false)n.append(child);
 return n;
}
const div=(c,...v)=>h('div',c,...v), span=(c,...v)=>h('span',c,...v), txt=(text,c='')=>h('p',c,text), label=(x)=>span('ps-muted',x);
function attr(n,attrs){for(const[k,v]of Object.entries(attrs))if(v!==undefined)n.setAttribute(k,String(v));return n}
function toggle(n,val){return attr(n,{'aria-pressed':val})}
function on(n,act){if(act)n.addEventListener('click',e=>act(e));return n}
function action(title,body,click,cls){
 return attr(on(h('button',cls,body),click),{'aria-label':title,type:'button'});
}
function svg(path,view='0 0 24 24'){
 const n=doc.createElementNS('http://www.w3.org/2000/svg','svg');
 attr(n,{viewBox:view,'aria-hidden':'true',focusable:false});
 if(path)n.append(attr(doc.createElementNS(n.namespaceURI,'path'),{d:path}));
 return n;
}
function val(n,key){return getComputedStyle(n).getPropertyValue('--'+key).trim()}
function num(n,key){return parseFloat(val(n,key))}
function reduced(n){return matchMedia('(prefers-reduced-motion: reduce)').matches||!!n.closest('[data-motion="reduce"]')}
const icons={
 arrow:'M4 12h16m-6-6 6 6-6 6',left:'M19 12H5m6-6-6 6 6 6',right:'M9 6l6 6-6 6',down:'m6 9 6 6 6-6',up:'m6 15 6-6 6 6',
 external:'M9 5H5v14h14v-4M13 5h6v6m0-6L9 15',check:'m4 12 5 5L20 6',plus:'M5 12h14M12 5v14',minus:'M5 12h14',x:'m6 6 12 12M18 6 6 18',
 focus:'M9 4H4v5m11-5h5v5M4 15v5h5m11-5v5h-5M9 9h6v6H9z',
 search:'M18 10a7.5 7.5 0 1 1-15 0 7.5 7.5 0 1 1 15 0ZM15.5 15.5 21 21',
 screen:'M4 4.5h16q1.5 0 1.5 1.5v9q0 1.5-1.5 1.5H4q-1.5 0-1.5-1.5V6q0-1.5 1.5-1.5ZM12 17v3m-4 0h8',
 keyboard:'M4 5h16q2 0 2 2v10q0 2-2 2H4q-2 0-2-2V7q0-2 2-2ZM5.5 9H6m3.5 0h.5m3.5 0h.5m3.5 0h.5M6 12h.5m3 0h.5m3.5 0h.5m3.5 0h.5M9 15.5h6',
 phone:'M8 2h8q2 0 2 2v16q0 2-2 2H8q-2 0-2-2V4q0-2 2-2ZM11 18.5h2',
 split:'M5 4h14q2 0 2 2v12q0 2-2 2H5q-2 0-2-2V6q0-2 2-2ZM12 4v16',main:'M5 4h14q2 0 2 2v12q0 2-2 2H5q-2 0-2-2V6q0-2 2-2ZM14.5 4v16m0-8H21',grid:'M5 4h14q2 0 2 2v12q0 2-2 2H5q-2 0-2-2V6q0-2 2-2ZM12 4v16M3 12h18',
 auto:'M3 4h7v7H3ZM14 13h7v7h-7ZM3 15h7v5H3ZM17 3v6m-3-3h6',
 columns:'M3 5h18v14H3zM9 5v14M15 5v14',rows:'M3 5h18v14H3zM3 12h18',
 aux:'M3 5h18v14H3zM10 5v14M3 12h7',
 link:'m10.5 14 3.8-4M8.2 10.1l-2.1 2.1a4.2 4.2 0 0 0 6 6l2.1-2.1M15.8 13.9l2.1-2.1a4.2 4.2 0 0 0-6-6L9.8 7.9',
 unlink:'M8 10 5 13a4.2 4.2 0 0 0 6 6l2-2m3-3 3-3a4.2 4.2 0 0 0-6-6l-2 2M4 4l16 16',
 pin:'m14 3 7 7-4 1-4 5-.5 4L4 11.5 8 11l5-4ZM9 15l-6 6',
 undo:'M9 5 4 10l5 5M5 10h9a6 6 0 0 1 0 12h-3',swap:'M3 8h17l-4-4m5 12H4l4 4',
 pause:'M8 5v14M16 5v14',play:'M7 4 20 12 7 20Z',stop:'M6 6H18V18H6Z',
 close:'M6 6l12 12M6 18 18 6',sun:'M16 12a4 4 0 1 1-8 0 4 4 0 1 1 8 0ZM12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19M5 19l1.5-1.5m11-11L19 5',
 moon:'M20.5 14A9 9 0 0 1 10 3.5a8.9 8.9 0 1 0 10.5 10.5Z',more:'M5 12h.2m6.7 0h.2m6.7 0h.2',
 eye:'M2 12Q12-3 22 12Q12 27 2 12ZM15 12a3 3 0 1 1-6 0 3 3 0 1 1 6 0Z',
 copy:'M9 10q0-1 1-1h10q1 0 1 1v10q0 1-1 1H10q-1 0-1-1ZM4 15H3V3h12v1',
 document:'M5 3h9l5 5v13H5ZM14 3v6h5M9 13h6M9 17h4',
 table:'M3 4h18v16H3ZM3 9h18M3 14h18M9 9v11',
 lock:'M6 11h12q2 0 2 2v6q0 2-2 2H6q-2 0-2-2v-6q0-2 2-2ZM8 11V7a4 4 0 0 1 8 0v4M12 15v2',
 grip:'M9 5h.2m5.8 0h.2M9 12h.2m5.8 0h.2M9 19h.2m5.8 0h.2',
 hand:'M9 11V4a1.5 1.5 0 0 1 3 0v7-5a1.5 1.5 0 0 1 3 0v5-3a1.5 1.5 0 0 1 3 0v5-2a1.5 1.5 0 0 1 3 0v4q0 6-6 6h-3q-3 0-5-3l-4-5q0-3 3-2l3 3Z',
 clock:'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0ZM12 6v6l4 2',briefcase:'M3 7h18v13H3zM8 7V4h8v3M3 13h18M12 12v3',
 person:'M16 7a4 4 0 1 1-8 0 4 4 0 1 1 8 0ZM4 21a8 7 0 0 1 16 0',
 warning:'M12 3 22 21H2ZM12 9v5m0 3v.2',
 photo:'M4 4h16v16H4ZM4 17l6-6 5 5 2-2 3 3M15 8h1',
 expand:'M5 10V5h5M14 5h5v5m0 4v5h-5m-4 0H5v-5',shrink:'M10 5v5H5m9-5v5h5m0 4h-5v5m-4 0v-5H5',
 info:'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0ZM12 11v5m0-9v.4',
 edit:'M4 16 16 4l4 4L8 20H4ZM13 7l4 4',
};
function Icon({name,size='md'}){
 const n=svg(icons[name]||icons.info);n.setAttribute('class','ps-icon ps-icon-'+size);return n;
}
const ic=(name,size)=>Icon({name,size});
function Brand({kind='lockup'}={}){
 const n=svg(null,kind==='lockup'?'0 0 510 112':'0 0 256 256');
 const draw=(d,t,cl)=>n.append(attr(doc.createElementNS(n.namespaceURI,'path'),{d,transform:t,class:cl,'fill-rule':'evenodd'}));
 n.removeAttribute('aria-hidden');attr(n,{role:'img','aria-label':'PaneSet',class:'ps-logo ps-'+kind});
 draw('M8 121Q8 88 41 88H82C105 88 107 110 128 110C141 110 144 100 144 88V49Q144 16 177 16H215Q248 16 248 49V135Q248 168 215 168H174C151 168 149 146 128 146C115 146 112 156 112 168V207Q112 240 79 240H41Q8 240 8 207Z',kind==='lockup'?'scale(.4375)':'','ps-logo-a');
 if(kind==='lockup')draw('M3 7H32C50 7 60 15 60 31S50 55 32 55H17V78H3ZM17 19V43H31C41 43 46 39 46 31S41 19 31 19Z M62 41C63 30 71 23 86 23S109 29 109 43V78H96V71C92 77 86 79 79 79C68 79 60 73 60 63C60 52 68 47 82 46L95.5 45V42C95.5 36 92 33 85 33C79 33 76 36 75 41ZM95.5 53.5L84 55C77 56 74 58 74 62.5S77 69 82 69C90 69 95.5 64 95.5 57Z M118 24H131V32C134 26 140 23 147 23C160 23 168 30 168 45V78H154V47C154 38 151 34.5 144 34.5S132 39 132 48V78H118Z M227 55H188C189 64 194 69 202 69C208 69 212 67 214 62H227C224 73 215 79 202 79C185 79 174 68 174 51C174 34 185 23 201 23C218 23 228 35 227 55ZM188 46H214C213 38 209 33 201 33C194 33 189 37 188 46Z M231 56H245C246 64 252 68 262 68C271 68 276 65 276 59C276 53 271 51 258 48C241 45 233 40 233 27C233 14 244 5 260 5C278 5 288 14 289 28H275C274 21 269 17 260 17C252 17 247 20 247 26C247 31 252 33 264 36C282 39 290 44 290 58C290 71 279 80 261 80C243 80 232 71 231 56Z M347 55H308C309 64 314 69 322 69C328 69 332 67 334 62H347C344 73 335 79 322 79C305 79 294 68 294 51C294 34 305 23 321 23C338 23 348 35 347 55ZM308 46H334C333 38 329 33 321 33C314 33 309 37 308 46Z M353 24V10H366.5V24H376V35H366.5V60C366.5 66 368.5 67 374 67H376V78C359 80 353 75 353 62V35H347V24Z','translate(131 13)','ps-logo-b');return n
}
function Keycap({text}){return h('kbd','ps-key',text)}
function Shortcut({keys}){
 const ks=Array.isArray(keys)?keys:keys.split('+');
 return attr(span('ps-shortcut',ks.map(text=>Keycap({text}))),{'aria-label':ks.join(' + ')});
}
const key=keys=>Shortcut({keys});
function Button({text,variant='plain',icon,keys,onPress,disabled=false}){
 const n=action(text,[icon?ic(icon):null,span('ps-btxt',text),keys?key(keys):null],onPress,'ps-btn ps-'+variant);
 n.disabled=disabled;return n
}
const btn=(text,onPress,variant='plain',icon,keys)=>Button({text,variant,icon,keys,onPress});
function IconButton({name,title,onPress}){
 const n=action(title,ic(name),onPress,'ps-iconbtn');n.title=title;return n;
}
const ib=(name,title,onPress)=>IconButton({name,title,onPress});
function Segmented({items,active=0,onChange,title='选择'}){
 const n=attr(div('ps-segmented'),{role:'group','aria-label':title});
 n.value=active;
 const choose=(i,notify=true)=>{n.value=i;[...n.children].forEach((b,j)=>toggle(b,i===j));if(notify&&onChange)onChange(i)};
 items.forEach((x,i)=>{const [name,icon]=Array.isArray(x)?x:[x,null];const b=action(name,[icon?ic(icon,'sm'):null,span('',name)],()=>choose(i),'ps-option');n.append(b)});
 n.select=choose;choose(active,false);return n;
}
const seg=(items,active,onChange,title)=>Segmented({items,active,onChange,title});
function Switch({text,checked,onChange}){
 const n=attr(action(text,span('ps-switch-dot'),()=>flip(n.getAttribute('aria-checked')!=='true'),'ps-switch'),{role:'switch','aria-checked':!!checked});
 function flip(v){attr(n,{'aria-checked':v});if(onChange)onChange(v)}
 return n;
}
function Sequence({index}){return attr(span('ps-number',String(index)),{'aria-label':'排布第 '+index+' 位'})}
function Status({text,tone='normal'}){
 return span('ps-status ps-tone-'+tone,span('ps-dot'),text);
}
function SearchBox({value='',hint='搜索窗口',onChange}){
 const f=attr(h('input','ps-search-input'),{'aria-label':hint,placeholder:hint,type:'search',autocomplete:'off',spellcheck:false});f.value=value;
 const c=ib('close','清空搜索',()=>{f.value='';f.focus();change()});
 function change(){c.hidden=!f.value;if(onChange)onChange(f.value)}
 c.hidden=!value;f.addEventListener('input',change);
 return h('label','ps-search',ic('search'),f,c);
}
function Slider({label:title,value,min=0,max=100,step=1,onChange}){
 const num=h('output','ps-slide-val',value+'%');
 const input=attr(h('input','ps-slider'),{type:'range','aria-label':title,min,max,step});input.value=value;
 input.oninput=()=>{num.textContent=input.value+'%';if(onChange)onChange(+input.value)};
 return h('label','ps-slide',span('',title),input,num)
}
function SettingRow({title,description,control}){
 return div('ps-setting',div('ps-set-text',span('ps-set-title',title),description?txt(description,'ps-muted'):null),control)
}
function Message({text,tone='normal'}){
 return attr(div('ps-message ps-tone-'+tone,ic(tone==='ok'?'check':tone==='normal'?'info':'warning'),span('',text)),{role:'status'})
}
function EmptyState({title,detail}){return div('ps-empty',ic('search','lg'),h('strong','',title),txt(detail,'ps-muted'))}
function UndoToast({text,onUndo}){
 const n=attr(div('ps-toast',ic('check'),span('',text),btn('撤销',()=>{n.remove();if(onUndo)onUndo()},'plain','undo')),{role:'status'});
 return n;
}


function joinPath(width,gap,p,k,ledge,exp,limit,bleed){
 if(p>=limit||gap<1)return '';
 const l=Math.max(1,Math.min(ledge,width*.225)),r=width-l;
 const d=Math.min(width/2-l,gap/2+Math.max(0,width/2-l-gap/2)*Math.pow(Math.max(0,p)/limit,exp));
 const mid=gap*.5,a=l+d,b=r-d;
 return 'M'+l+' '+(-bleed)+'H'+r+'V0 C'+(r-d*k)+' 0 '+b+' '+mid*(1-k)+' '+b+' '+mid+' S'+(r-d*k)+' '+gap+' '+r+' '+gap+'v'+bleed+'H'+l+'V'+gap+' C'+(l+d*k)+' '+gap+' '+a+' '+mid*(1+k)+' '+a+' '+mid+' S'+(l+d*k)+' 0 '+l+' 0Z';
}
function Joint({kind='pair',axis='y',progress=0}={}){
 const wrap=div('ps-joint');wrap.dataset.kind=kind;wrap.dataset.axis=axis;
 const s=svg(null);attr(s,{class:'ps-curve',preserveAspectRatio:'none'});
 const path=doc.createElementNS(s.namespaceURI,'path');s.append(path);wrap.append(s);
 let current=progress,paintedWidth=0;
 function paint(v){
  current=Math.min(1,Math.max(0,v));
  if(!wrap.isConnected)return;
  const token=k=>num(wrap,'joint-'+k);
  const y=wrap.dataset.axis==='y',style=getComputedStyle(wrap);
  const width=parseFloat(y?style.width:style.height);
  if(!Number.isFinite(width)||width<2)return;
  paintedWidth=width;
  const g=wrap.dataset.kind;
  let base=g==='pair'?(y?token('pair'):token('row')):token(g);
  if(g==='pair'&&width<240)base=token('narrow');
  if(g==='pair'&&width<65)base=token('tight');
  if(!Number.isFinite(base))base=token('child');
  const extra=(g==='child'||g==='tight')?token('child'):token('travel');
  const gap=base+(token('detached')-base)*current+Math.sin(current*Math.PI)*extra*.48;
  const r=Math.max(token('min'),Math.min(width*token('root')/100,token('max')));
  const ledge=Math.max(r,Math.min(width*.25,parseFloat(getComputedStyle(wrap.previousElementSibling||wrap).borderTopLeftRadius)||0));
  const d=joinPath(width,gap,current,token('arc'),ledge,token('power'),token('break'),token('overlap'));
  wrap.style.setProperty('--joint-space',gap+'px');
  if(wrap.parentElement?.joints?.[0]===wrap)wrap.parentElement.style.setProperty('--rest-offset',base-gap+'px');
  wrap.dataset.separated=d?'no':'yes';s.setAttribute('viewBox',y?'0 0 '+width+' '+gap:'0 0 '+gap+' '+width);
  path.setAttribute('d',d);path.setAttribute('transform',y?'matrix(1 0 0 1 0 0)':'matrix(0 1 1 0 0 0)');
 }
 let raf=0;
 wrap.setProgress=v=>{cancelAnimationFrame(raf);paint(v)};
 wrap.animateTo=(v,slow=false)=>{
  cancelAnimationFrame(raf);const from=current,now=performance.now(),ms=reduced(wrap)?0:num(wrap,slow?'time-slow':'time-link')*Math.abs(from-v);
  if(ms<1||!wrap.isConnected){paint(v);return}
  const c=val(wrap,'ease-link').match(/[\d.]+/g).map(Number);
  const ease=(s,a,b)=>3*a*s*(1-s)*(1-s)+3*b*s*s*(1-s)+s*s*s;
  function turn(t){
   if(!wrap.isConnected)return;
   const p=Math.max(0,Math.min(1,(t-now)/ms));let low=0,high=1;
   for(let i=0;i<10;i++){let mid=(low+high)/2;if(ease(mid,c[0],c[2])<p)low=mid;else high=mid}
   paint(p===1?v:from+(v-from)*ease((low+high)/2,c[1],c[3]));
   if(p<1)raf=requestAnimationFrame(turn);
  }
  raf=requestAnimationFrame(turn)
 };
 wrap.refresh=()=>paint(current);
 function fit(){pending=0;paint(current)}
 let pending=requestAnimationFrame(fit);
 new ResizeObserver(([entry])=>{
  const width=wrap.dataset.axis==='x'?entry.contentRect.height:entry.contentRect.width;
  if(!pending&&width!==paintedWidth)pending=requestAnimationFrame(fit)
 }).observe(wrap);
 return wrap;
}
function Surface({content,compact=false}){
 return div('ps-surface'+(compact?' ps-compact':''),content);
}
function JoinedSurface({parts,axis='y',joins=[],compact=false,title='关联内容'}){
 const n=attr(div('ps-spine'),{'aria-label':title,role:'group'});n.dataset.axis=axis;
 n.joints=[];
 parts.forEach((x,i)=>{
  if(i){const j=joins[i-1]||'child';const edge=Joint({axis,kind:j==='apart'?'pair':j,progress:j==='apart'?1:0});n.joints.push(edge);n.append(edge)}
  const p=x instanceof HTMLElement&&x.classList.contains('ps-surface')?x:Surface({content:x,compact});
  n.append(p);
 });
 n.setAxis=x=>{n.dataset.axis=x;n.joints.forEach(j=>{j.dataset.axis=x;j.refresh()})};
 n.setLinked=(linked,slow=false)=>{n.dataset.connected=String(linked);n.joints[0]?.animateTo(linked?0:1,slow)};
 return n
}
function PullHandle({joint,linked,onChange,axis='y',label:title='联动窗口'}){
 let state=!!linked, pointer=null,base=0,progress=+(!linked);
 const n=action(title,span('ps-grip'),null,'ps-pull');n.dataset.axis=axis;
 function sync(v){state=!!v;progress=+(!state);toggle(n,state);n.title=state?'按下或拖开，解除联动':'按下或拖回，重新联动'}
 function release(v){sync(v);joint.animateTo(progress);if(onChange)onChange(v)}
 n.onclick=e=>{if(e.detail===0)release(!state)};
 n.onpointerdown=e=>{
  if(e.button!==0||pointer!==null)return;
  pointer=e.pointerId;base=axis==='x'?e.clientX:e.clientY;n.setPointerCapture(pointer);n.dataset.drag='yes';
 };
 n.onpointermove=e=>{
  if(e.pointerId!==pointer)return;
  const dx=(axis==='x'?e.clientX:e.clientY)-base;
  progress=Math.min(1,Math.max(0,Number(!state)+dx/num(n,'joint-travel')));
  joint.setProgress(reduced(n)?Number(progress>=num(n,'joint-break')):progress);
 };
 n.onpointerup=e=>{
  if(e.pointerId!==pointer)return;
  pointer=null;n.dataset.drag='no';
  const dis=Math.abs((axis==='x'?e.clientX:e.clientY)-base);
  release(dis<=4?!state:(state?progress<num(n,'joint-break'):progress<1-num(n,'joint-break')));
 };
 n.onlostpointercapture=n.onpointercancel=()=>{if(pointer!==null){pointer=null;n.dataset.drag='no';sync(state);joint.animateTo(progress)}};
 n.sync=sync;sync(linked);return n
}
function RelationPair({state='linked',axis='x',names=['年度预算','乙方报价'],onChange}={}){
 const make=(name,i)=>div('ps-relation-unit',div('ps-apart',ic(i?'document':'table'),Sequence({index:i+1})),div('ps-clip',name));
 const n=JoinedSurface({axis,parts:names.map(make),joins:['pair'],compact:true,title:'窗口关系'});
 n.classList.add('ps-relation');
 function apply(st,anim=true,slow=false){
  n.dataset.mode=st;n.dataset.connected=String(st==='linked');
  n.querySelectorAll('.ps-number').forEach(el=>{el.hidden=st==='apart'});
  if(anim)n.setLinked(st==='linked',slow);else n.joints[0].setProgress(st==='linked'?0:1);
  if(anim&&onChange)onChange(st);
 }
 n.setState=apply;apply(state,false);return n;
}
function LayoutPreview({layout='main',count=3,ratio=61,showOrder=true,selected=0,labels=[]}={}){
 const n=attr(div('ps-layout'),{role:'img','aria-label':'布局预览，共 '+count+' 个窗口'});
 const r=ratio+'%';n.dataset.layout=layout;
 const stack=['main','aux'].includes(layout);
 const cols=layout==='grid'?Math.ceil(Math.sqrt(count)):layout==='rows'?1:stack?2:count;
 n.style.gridTemplateColumns=count<=1?'1fr':stack?(layout==='main'?ratio+'fr '+(100-ratio)+'fr':(100-ratio)+'fr '+ratio+'fr'):'repeat('+cols+',minmax(0,1fr))';
 n.style.gridTemplateRows='repeat('+Math.max(1,stack?count-1:Math.ceil(count/cols))+',minmax(0,1fr))';
 for(let i=1;i<=count;i++){
  let s=div('ps-layout-cell'+(i===selected?' ps-current':''),showOrder?i:'',labels[i-1]?span('ps-clip',labels[i-1]):null);
  if(stack&&i===1&&count>1){s.style.gridColumn=layout==='main'?'1':'2';s.style.gridRow='1 / '+count}
  n.append(s)
 }
 return n;
}
function GroupToolbar({linked=true,ratio=61,onLink,onSwap,onUndo,swapLabel='交换位置',undoDisabled=false}={}){
 const a=toggle(ib(linked?'link':'unlink',linked?'解除联动':'连接窗口',()=>{
  linked=!linked;toggle(a,linked);a.replaceChildren(ic(linked?'link':'unlink'));a.title=linked?'解除联动':'连接窗口';a.setAttribute('aria-label',a.title);if(onLink)onLink(linked)
 }),linked);
 const a1=div('ps-compact-actions',a,span('ps-ratio',ratio+' ∶ '+(100-ratio)));
 const back=ib('undo','撤销',onUndo);back.disabled=undoDisabled;
 const a2=div('ps-compact-actions',ib('swap',swapLabel,onSwap),back);
 const g=JoinedSurface({parts:[a1,a2],compact:true,axis:'x',joins:['tight'],title:'活组工具条'});g.classList.add('ps-bar');return g
}


function ReferencePanel({linked=true,onChange}={}){
 const current=h('strong','ps-doc','年度预算.xlsx');
 const info=txt('采购明细 · 第 2 季度','ps-muted');
 const status=Status({text:'固定在左侧'});
 const bottom=txt('切换报价时，预算表保持原位。','ps-muted');
 const a=div('ps-stack ps-pane-primary',div('ps-stack ps-tight',current,info),div('ps-stack ps-explain',status,bottom));
 const second=h('strong','ps-doc','乙方报价.pdf'),details=txt('第 4 页 · 设备单价','ps-muted');
 const headline=h('h2','',linked?'并排对照':'单独调整');
 const b=div('ps-stack ps-pane-aux',div('ps-stack ps-tight',second,details),headline);
 const title=h('strong','ps-doc','替换右侧窗口');
 const sub=txt('换入另一份报价，原报价窗口会回到之前的位置。','ps-muted');
 const replace=btn('换一份报价',change,'plain','swap');
 const detach=btn(linked?'解除联动':'重新连接',()=>set(!linked,true),'plain',linked?'unlink':'link');
 const c=div('ps-stack ps-pane-foot',title,sub,div('ps-actions',replace,detach));
 const n=JoinedSurface({parts:[a,b,c],joins:[linked?'pair':'apart','child'],title:'固定预算表，切换报价'});
 n.classList.add('ps-reference');n.dataset.connected=String(linked);
 const pull=PullHandle({joint:n.joints[0],linked,onChange:v=>set(v,true,false)});
 n.joints[0].append(pull);
 let alt=false;
 function change(){
  alt=!alt;
  second.textContent=alt?'丙方报价.pdf':'乙方报价.pdf';
  details.textContent=alt?'第 3 页 · 交付清单':'第 4 页 · 设备单价';
  sub.textContent=(alt?'乙方':'丙方')+'报价已回到原位，预算表位置不变。';
  if(!reduced(n))b.animate([{opacity:.25,transform:'translateY(5px)'},{opacity:1,transform:'translateY(0)'}],{duration:num(n,'time-shift'),easing:val(n,'ease-out')});
  if(onChange)onChange(linked,alt,true)
 }
 function set(v,notify=false,anim=true,slow=false){
  linked=v;headline.textContent=v?'并排对照':'单独调整';
  const t=v?'解除联动':'重新连接';
  detach.querySelector('span').textContent=t;detach.setAttribute('aria-label',t);detach.querySelector('svg').replaceWith(ic(v?'unlink':'link'));
  pull.sync(v);
  n.dataset.connected=String(v);
  if(anim)n.setLinked(v,slow);
  if(notify&&onChange)onChange(v,alt,false)
 }
 n.setRelation=set;n.swap=change;return n;
}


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

function wrapThumb(content){const x=div('ps-demo-thumb',content);return x}
function joinedSample(k){
 const m={pair:'联动',child:'从属',apart:'独立'};return JoinedSurface({parts:[m[k],k==='child'?'说明':'窗口'],compact:true,joins:[k]})
}
function handleSample(){
 const n=JoinedSurface({parts:['窗口一','窗口二'],joins:['pair']});
 n.style.minWidth='min(100%,224px)';
 n.joints[0].append(PullHandle({joint:n.joints[0],linked:true}));return n
}
function orderSample(){
 const a=div('ps-demo-order');let ids=[0,1,2];
 const draw=()=>a.replaceChildren(OrderList({ids,onMove:(i,di)=>{[ids[i],ids[i+di]]=[ids[i+di],ids[i]];draw()},onRemove:id=>{ids=ids.filter(x=>x!==id);draw()}}));
 draw();return a
}
function divideSample(){
 const number=label('61 ∶ 39');return div('ps-line',Divider({onChange:v=>number.textContent=v+' ∶ '+(100-v)}),number)
}
function toolbarSample(){
 const note=label('预算 · 报价');
 return div('ps-stack',GroupToolbar({onSwap:()=>note.textContent=note.textContent==='报价 · 预算'?'预算 · 报价':'报价 · 预算',onUndo:()=>note.textContent='预算 · 报价',onLink:v=>note.textContent=v?'已联动':'已分开'}),note)
}
function traySample(){
 const note=label('预览操作');return div('ps-stack',TrayMenu({onSelect:name=>note.textContent=name}),note)
}
function stageSample(){
 const box=div('ps-stack');const set=state=>box.replaceChildren(StageBar({state,onAction:set}));set('live');return box
}
function stripSample(){
 const a=div('ps-sheet ps-demo-order');const set=()=>a.replaceChildren(ReferenceStrip({onClear:()=>a.replaceChildren(btn('重新固定',set,'subtle','pin'))}));set();return a
}

const previews={Brand:()=>[Brand({}),Brand({kind:'mark'})],Icon:()=>[...['screen','keyboard','link','unlink','pin','swap','undo','lock','phone'].map(x=>ic(x))],Button:()=>[btn('取消',null,'subtle'),btn('确认排布',null,'primary',null,'Enter'),btn('停止输出',null,'danger')],IconButton:()=>[ib('undo','撤销'),ib('swap','交换位置'),ib('link','联动')],Keycap:()=>[...'QWEASD'.split('').map(text=>Keycap({text}))],Shortcut:()=>[key('Ctrl+Shift+2'),key('Alt+G'),key('Esc')],Segmented:()=>[seg(['全部','本屏'],1),seg(['独立','已选','联动'],2)],Switch:()=>[span('ps-line','排布后联动',Switch({text:'排布后联动',checked:true}))],SearchBox:()=>[SearchBox({hint:'按名称搜索窗口'})],Slider:()=>[Slider({label:'背景透明度',value:18,min:0,max:40})],KeyEditor:()=>[KeyEditor({label:'本屏选窗',keys:'Ctrl+Shift+2',occupied:['Ctrl+Shift+1']})],SettingRow:()=>[SettingRow({title:'排布后联动',description:'可以一起移动和调整窗口。',control:Switch({text:'排布后联动',checked:true})})],Surface:()=>[Surface({content:[h('strong','','年度预算.xlsx'),label('采购明细 · 第 2 季度')]})],Joint:()=>[...['child','pair','apart'].map(k=>joinedSample(k))],JoinedSurface:()=>[JoinedSurface({parts:['年度预算.xlsx','乙方报价.pdf','切换报价，保留预算表。'],joins:['pair','child'],compact:true})],PullHandle:()=>[handleSample()],RelationPair:()=>[RelationPair({state:'linked'})],ReferencePanel:()=>[ReferencePanel({})],Sequence:()=>[...[1,2,3,4].map(index=>Sequence({index}))],ContentPreview:()=>[wrapThumb(ContentPreview({id:1}))],WindowTile:()=>[wrapThumb(WindowTile({id:0,index:1})),wrapThumb(WindowTile({id:1}))],Frame:()=>[wrapThumb(Frame({id:3,index:2}))],LayoutPreview:()=>[wrapThumb(LayoutPreview({count:3,selected:2})),wrapThumb(LayoutPreview({layout:'grid',count:4,selected:4}))],Miniature:()=>[wrapThumb(Miniature({count:3,linked:true})),wrapThumb(Miniature({count:3,linked:false}))],DisplayPicker:()=>[DisplayPicker({})],LayoutSelector:()=>[LayoutSelector({value:2})],OrderList:()=>[orderSample()],Divider:()=>[divideSample()],GroupToolbar:()=>[toolbarSample()],Status:()=>[Status({text:'仅查看'}),Status({text:'已授权',tone:'ok'}),Status({text:'已暂停',tone:'warning'})],Message:()=>[Message({text:'请只共享 PaneSet 演示输出窗口。',tone:'warning'})],UndoToast:()=>[UndoToast({text:'已排布 3 个窗口'})],EmptyState:()=>[EmptyState({title:'未找到窗口',detail:'换个关键词，或按 Esc 清空搜索。'})],TrayMenu:()=>[traySample()],StageBar:()=>[stageSample()],OutputView:()=>[wrapThumb(OutputView({ids:[0,1],state:'live'})),wrapThumb(OutputView({ids:[],state:'paused'}))],ReferenceStrip:()=>[stripSample()],Overview:()=>[Overview({})],Arrangement:()=>[Arrangement({ids:[0,1,2],linked:true})],DropOverlay:()=>[DropOverlay({})],Settings:()=>[Settings({})],Presentation:()=>[Presentation({})],Remote:()=>[Remote({})]};

function sample(name) {
 const n=div('ps ps-samples',previews[name]());
 const target=n.firstElementChild;
 if(target?.handle){
  n.tabIndex=0;n.addEventListener('keydown',target.handle);if(target.release)n.addEventListener('keyup',target.release)
 }
 return n
}

window.PaneSet={Brand,Icon,Button,IconButton,Keycap,Shortcut,Segmented,Switch,SearchBox,Slider,KeyEditor,SettingRow,Surface,Joint,JoinedSurface,PullHandle,RelationPair,ReferencePanel,Sequence,ContentPreview,WindowTile,Frame,LayoutPreview,Miniature,DisplayPicker,LayoutSelector,OrderList,Divider,GroupToolbar,Status,Message,UndoToast,EmptyState,TrayMenu,StageBar,OutputView,ReferenceStrip,Overview,Arrangement,DropOverlay,Settings,Presentation,Remote,sample,library:[
  {
    "name": "Brand",
    "title": "标志与字标",
    "group": "标志与基础控件",
    "height": 126,
    "desc": "宽度足够时使用横排组合。紧凑栏只用错位双窗图形，应用图标另用专用方形资源。",
    "props": "kind?: 'lockup' | 'mark'",
    "width": 0
  },
  {
    "name": "Icon",
    "title": "线性图标",
    "group": "标志与基础控件",
    "height": 100,
    "desc": "工具图标使用统一线宽与端点。只显示图形的操作要提供可读名称。",
    "props": "name: string; size?: 'sm' | 'md' | 'lg'",
    "width": 0
  },
  {
    "name": "Button",
    "title": "操作按钮",
    "group": "标志与基础控件",
    "height": 104,
    "desc": "同一任务只突出一个确认动作。危险操作显示文字，颜色用于辅助判断。",
    "props": "text: string; variant?: 'plain' | 'subtle' | 'primary' | 'danger' | 'text'; icon?: string; keys?: string; disabled?: boolean; onPress?: (e: MouseEvent) => void",
    "width": 0
  },
  {
    "name": "IconButton",
    "title": "图标按钮",
    "group": "标志与基础控件",
    "height": 96,
    "desc": "用于工具条的可逆操作。保留键盘焦点和可读名称。",
    "props": "name: string; title: string; onPress?: (e: MouseEvent) => void",
    "width": 0
  },
  {
    "name": "Keycap",
    "title": "键帽",
    "group": "标志与基础控件",
    "height": 98,
    "desc": "左上角字母用于选窗。在录入输入法文字时暂停字母选窗。",
    "props": "text: string",
    "width": 0
  },
  {
    "name": "Shortcut",
    "title": "组合键",
    "group": "标志与基础控件",
    "height": 98,
    "desc": "从设置读取实际组合。Ctrl + Shift + 2 为本次个人示例。",
    "props": "keys: string | string[]",
    "width": 0
  },
  {
    "name": "Segmented",
    "title": "互斥选项",
    "group": "标志与基础控件",
    "height": 100,
    "desc": "同一维度只选择一项。多个互不影响的修饰键使用独立开关。",
    "props": "items: Array<string | [string,string]>; active?: number; title?: string; onChange?: (index:number)=>void",
    "width": 0
  },
  {
    "name": "Switch",
    "title": "开关",
    "group": "标志与基础控件",
    "height": 100,
    "desc": "状态以位置和选中属性共同表达。切换联动不会改变选窗顺序。",
    "props": "text: string; checked: boolean; onChange?: (checked:boolean)=>void",
    "width": 0
  },
  {
    "name": "SearchBox",
    "title": "窗口搜索",
    "group": "标志与基础控件",
    "height": 112,
    "desc": "输入只筛选候选项。清空文本后恢复列表，不改变选中顺序。",
    "props": "value?: string; hint?: string; onChange?: (value:string)=>void",
    "width": 0
  },
  {
    "name": "Slider",
    "title": "数值调整",
    "group": "标志与基础控件",
    "height": 100,
    "desc": "用于透明度和窗口比例。数值常驻，减弱动画不影响滑动。",
    "props": "label: string; value: number; min?: number; max?: number; step?: number; onChange?: (value:number)=>void",
    "width": 0
  },
  {
    "name": "KeyEditor",
    "title": "录制组合键",
    "group": "标志与基础控件",
    "height": 108,
    "desc": "更改当前动作的按键。先检查冲突，Esc 退出且保留原值。",
    "props": "label: string; keys: string; occupied?: string[]; onSave?: (candidate:string)=>boolean | void",
    "width": 0
  },
  {
    "name": "SettingRow",
    "title": "设置项",
    "group": "标志与基础控件",
    "height": 128,
    "desc": "说明和开关共享一条阅读轴。只有从属内容才进入下一段。",
    "props": "title: string; description?: string; control: HTMLElement",
    "width": 0
  },
  {
    "name": "Surface",
    "title": "独立底面",
    "group": "轮廓与关系",
    "height": 145,
    "desc": "一个独立对象只有一层实色底。内部文字靠间距分层，避免叠加同类容器。",
    "props": "content: Node | string | (Node | string)[]; compact?: boolean",
    "width": 0
  },
  {
    "name": "Joint",
    "title": "连接处",
    "group": "轮廓与关系",
    "height": 226,
    "desc": "两侧使用切线连续的凹弧。开口随拖动从圆弧变为半椭圆，达到断开阈值后露出背景。",
    "props": "kind?: 'child'|'tight'|'pair'; axis?: 'x'|'y'; progress?: number",
    "width": 0
  },
  {
    "name": "JoinedSurface",
    "title": "连续底面",
    "group": "轮廓与关系",
    "height": 224,
    "desc": "按关系逐段组合。主项与说明使用浅开口。独立对象需要完整空隙。",
    "props": "parts: Array<Node | string | (Node | string)[]>; axis?: 'x'|'y'; joins?: Array<'child'|'pair'|'tight'|'apart'>; compact?: boolean; title?: string",
    "width": 0
  },
  {
    "name": "PullHandle",
    "title": "拆分与连接",
    "group": "轮廓与关系",
    "height": 214,
    "desc": "视觉开口与可操作范围分开设定。按下中缝或使用 Enter 均可切换。",
    "props": "joint: HTMLElement & {setProgress(v:number): void; animateTo(v:number): void}; linked: boolean; axis?: 'x'|'y'; label?: string; onChange?: (active:boolean)=>void",
    "width": 0
  },
  {
    "name": "RelationPair",
    "title": "双窗关系",
    "group": "轮廓与关系",
    "height": 160,
    "desc": "独立保留两条边，已选加序号，联动后通过连续轮廓表示共同移动。",
    "props": "state?: 'apart'|'selected'|'linked'; axis?: 'x'|'y'; names?: [string,string]; onChange?: (state:string)=>void",
    "width": 0
  },
  {
    "name": "ReferencePanel",
    "title": "固定参考与替换",
    "group": "轮廓与关系",
    "height": 664,
    "desc": "保留主项位置。只更新替换目标和结果说明，允许解除联动和重新连接。",
    "props": "linked?: boolean; onChange?: (linked:boolean,alternate:boolean,swap:boolean)=>void",
    "width": 0
  },
  {
    "name": "Sequence",
    "title": "排布序号",
    "group": "窗口与排布",
    "height": 104,
    "desc": "窗口右上角的数字表示最终排布次序。数字和选窗键分开显示。",
    "props": "index: number",
    "width": 0
  },
  {
    "name": "ContentPreview",
    "title": "示例窗口内容",
    "group": "窗口与排布",
    "height": 196,
    "desc": "独立演示使用六个合成文档。接入客户端时，实时缩略图的内容与主题保持独立。",
    "props": "id?: number",
    "width": 0
  },
  {
    "name": "WindowTile",
    "title": "候选窗口",
    "group": "窗口与排布",
    "height": 220,
    "desc": "窗口内容保留原始对比。焦点、已选和序号各有独立标记。",
    "props": "id: number; index?: number; hotkey?: string; focused?: boolean; onPress?: (e:MouseEvent)=>void",
    "width": 0
  },
  {
    "name": "Frame",
    "title": "排布窗口",
    "group": "窗口与排布",
    "height": 240,
    "desc": "标题与缩略内容同一窗口，右侧仅放与该窗口直接相关的操作。",
    "props": "id?: number; index?: number; active?: boolean; control?: HTMLElement",
    "width": 0
  },
  {
    "name": "LayoutPreview",
    "title": "落点分区",
    "group": "窗口与排布",
    "height": 170,
    "desc": "只表达目标位置与比例，突出当前投放区。未联动的分区保持间隔。",
    "props": "layout?: 'main'|'aux'|'grid'|'split'|'rows'|'columns'; count?: number; ratio?: number; showOrder?: boolean; selected?: number; labels?: string[]",
    "width": 0
  },
  {
    "name": "Miniature",
    "title": "成组预览",
    "group": "窗口与排布",
    "height": 176,
    "desc": "将同一个连接规则压缩到布局缩略图中。单窗不生成连接。",
    "props": "count?: number; layout?: 'main'|'grid'|'split'; linked?: boolean; ratio?: number",
    "width": 0
  },
  {
    "name": "DisplayPicker",
    "title": "目标屏幕",
    "group": "窗口与排布",
    "height": 104,
    "desc": "目标屏幕决定落点，窗口范围决定候选列表。两者各有控件。",
    "props": "active?: number; onChange?: (index:number)=>void",
    "width": 0
  },
  {
    "name": "LayoutSelector",
    "title": "布局选择",
    "group": "窗口与排布",
    "height": 110,
    "desc": "常用四项使用 Alt 加数字。布局顺序在键盘和指针操作时一致。",
    "props": "value?: number; onChange?: (index:number)=>void",
    "width": 0
  },
  {
    "name": "OrderList",
    "title": "已选顺序",
    "group": "窗口与排布",
    "height": 172,
    "desc": "上下调整顺序时窗口身份保持不变。取消选择只移除此窗口。",
    "props": "ids: number[]; onMove?: (index:number,direction:number)=>void; onRemove?: (id:number)=>void",
    "width": 0
  },
  {
    "name": "Divider",
    "title": "中缝比例",
    "group": "窗口与排布",
    "height": 104,
    "desc": "调整主窗比例。显示实际比例，键盘方向键可微调。",
    "props": "ratio?: number; onChange?: (ratio:number)=>void",
    "width": 0
  },
  {
    "name": "GroupToolbar",
    "title": "活组工具条",
    "group": "窗口与排布",
    "height": 104,
    "desc": "工具条把联动和比例放在一侧，交换和撤销放在另一侧。鼠标操作保留紧凑高度。",
    "props": "linked?: boolean; ratio?: number; onLink?: (value:boolean)=>void; onSwap?: ()=>void; onUndo?: ()=>void; swapLabel?: string; undoDisabled?: boolean",
    "width": 0
  },
  {
    "name": "Status",
    "title": "文字状态",
    "group": "状态与权限",
    "height": 92,
    "desc": "圆点与状态文字一起使用。权限不能只靠颜色表达。",
    "props": "text: string; tone?: 'normal'|'ok'|'warning'|'alert'",
    "width": 0
  },
  {
    "name": "Message",
    "title": "提示与警告",
    "group": "状态与权限",
    "height": 120,
    "desc": "在动作附近说明后果。整屏共享风险在演示页持续可见。",
    "props": "text: string; tone?: 'normal'|'ok'|'warning'|'alert'",
    "width": 0
  },
  {
    "name": "UndoToast",
    "title": "撤销提示",
    "group": "状态与权限",
    "height": 110,
    "desc": "显示结果和立即撤销入口。操作后焦点返回之前的任务。",
    "props": "text: string; onUndo?: ()=>void",
    "width": 0
  },
  {
    "name": "EmptyState",
    "title": "空状态",
    "group": "状态与权限",
    "height": 150,
    "desc": "说明为什么没有候选项，并给出恢复路径。",
    "props": "title: string; detail: string",
    "width": 0
  },
  {
    "name": "TrayMenu",
    "title": "托盘菜单",
    "group": "状态与权限",
    "height": 280,
    "desc": "展示当前键位。例图沿用个人快捷键，不写入本机设置。",
    "props": "onSelect?: (name:string)=>void",
    "width": 0
  },
  {
    "name": "StageBar",
    "title": "演示控制条",
    "group": "状态与权限",
    "height": 116,
    "desc": "输出状态、来源数量和停止操作持续可见。更换来源时立即清黑。",
    "props": "state?: 'off'|'clear'|'live'|'paused'; count?: number; onAction?: (state:string)=>void",
    "width": 0
  },
  {
    "name": "OutputView",
    "title": "独立输出",
    "group": "状态与权限",
    "height": 168,
    "desc": "只排入已授权的窗口内容。停止、暂停、未授权状态为纯黑画面。",
    "props": "ids: number[]; state: 'off'|'clear'|'live'|'paused'",
    "width": 0
  },
  {
    "name": "ReferenceStrip",
    "title": "固定参考",
    "group": "状态与权限",
    "height": 142,
    "desc": "展示来源、金额和固定时间。参考值是快照，取消固定后立即移除。",
    "props": "text?: string; price?: string; time?: string; onClear?: ()=>void",
    "width": 0
  },
  {
    "name": "Overview",
    "title": "键盘选窗",
    "group": "场景",
    "height": 658,
    "desc": "W、E 加选，Alt + 2 切换主辅，Alt + G 联动，Alt + S 轮换位置。Enter 排布，Ctrl + Z 撤销。",
    "props": "initial?: number[]; group?: boolean; shortcuts?: [string,string,string,string,string]; onApply?: (state:object)=>void",
    "width": 1260
  },
  {
    "name": "Arrangement",
    "title": "排布结果",
    "group": "场景",
    "height": 588,
    "desc": "确认后用实际窗口内容核对位置。选择交换或撤销，保留其他窗口。",
    "props": "ids: number[]; mode?: 'main'|'grid'|'split'; ratio?: number; linked?: boolean; onChange?: (event:string)=>void",
    "width": 1100
  },
  {
    "name": "DropOverlay",
    "title": "原位换窗",
    "group": "场景",
    "height": 660,
    "desc": "按住 Ctrl + Shift 拖入报价，松开即替换。键盘可按 Enter，Ctrl + Z 撤销。",
    "props": "modifiers?: Array<\"Ctrl\"|\"Alt\"|\"Shift\"|\"Win\">; onDrop?: (id:number)=>void",
    "width": 1180
  },
  {
    "name": "Settings",
    "title": "快捷键设置",
    "group": "场景",
    "height": 564,
    "desc": "快捷键和拖动修饰键共用一组底面。修改只保留在内存中。",
    "props": "initial?: {keys:string[],mods:string[],enabled?:boolean[]}; onChange?: (values:{keys:string[];mods:string[],enabled:boolean[]})=>void",
    "width": 960
  },
  {
    "name": "Presentation",
    "title": "演示输出",
    "group": "场景",
    "height": 666,
    "desc": "切换来源时先清黑，随后重新组合。仅演示本地画面状态。",
    "props": "initialState?: 'live'|'paused'|'off'",
    "width": 1100
  },
  {
    "name": "Remote",
    "title": "手机查看",
    "group": "场景",
    "height": 698,
    "desc": "固定预算作为参考，逐个查看报价。输入需单独授权，切换或断线后回到只读。",
    "props": "",
    "width": 958
  }
],tools:{h,div,span,txt,label,attr,toggle,on,action,val,num,reduced,ic,key,btn,ib,seg,docs,icons,svg}};
})();
