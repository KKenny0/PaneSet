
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
