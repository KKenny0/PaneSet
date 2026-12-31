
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
