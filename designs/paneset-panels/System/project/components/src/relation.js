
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
