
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
