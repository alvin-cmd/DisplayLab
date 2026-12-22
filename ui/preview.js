const $ = id => document.getElementById(id);
const { presets, initial, unplug } = JSON.parse($('data').textContent);
const icons = {
  edit: '<path d="m4 16 13-13 4 4L8 20l-5 1zM14 6l4 4"/>',
  import: '<path d="M12 16V3m-5 5 5-5 5 5M3 15v4a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-4"/>',
  download: '<path d="M12 3v13m-5-5 5 5 5-5M3 16v3a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-3"/>',
  star: '<path fill="currentColor" d="m12 2 3 6.4 7 1-5 4.9 1.2 7L12 18l-6.2 3.3 1.2-7-5-4.9 7-1z"/>',
  chevron: '<path d="m6 9 6 6 6-6"/>',
  reset: '<path d="M3 11a9 9 0 1 1 2.4 7M3 4v7h7"/>',
  link: '<path d="m10 13 4-4m-5 1-4 4a4 4 0 0 0 6 6l4-4m-6-8 4-4a4 4 0 0 1 6 6l-4 4"/>',
  unlink: '<path d="m9 10-4 4a4 4 0 0 0 6 6l4-4m-6-8 4-4a4 4 0 0 1 6 6l-4 4M3 4l18 16"/>',
  move: '<path d="M12 2v20M2 12h20M9 5l3-3 3 3m-6 14 3 3 3-3M5 9l-3 3 3 3m14-6 3 3-3 3"/>',
  drag: [5,12,19].map(y => [8,16].map(x => '<circle cx="'+x+'" cy="'+y+'" r="1" fill="currentColor"/>').join('')).join(''),
  code: '<path d="m6 7-5 5 5 5m12-10 5 5-5 5M14 4l-4 16"/>',
  eye: '<path d="M2 12q10-16 20 0-10 16-20 0Z"/><circle cx="12" cy="12" r="3"/>',
  info: '<circle cx="12" cy="12" r="9"/><path d="M12 11v5m0-9v.3"/>'
};
function icon(name) {
  return '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">'+icons[name]+'</svg>';
}
document.querySelectorAll('[data-icon]').forEach(i => i.innerHTML = icon(i.dataset.icon));

const colors = [
  ['#0b263e','#056592','#15b7b6','#80fff1'],
  ['#101d54','#1943af','#297bff','#7acbff'],
  ['#241447','#453199','#6955ed','#bda7ff'],
  ['#06332d','#146154','#27a581','#95f2cf']
];

function wallpaper(index) {
  const [ink,mid,bright,light] = colors[index % colors.length];
  const id = 'bg'+index;
  const phase = [10,-14,8,-2][index%4];
  let mesh = '';
  for (let i=0; i<36; i++) {
    const t = i/35;
    const d = 'M-10 '+(94+t*32)+' C90 '+(192-145*t+phase)+' 190 '+(-70+236*t+phase)+' 336 '+(43+t*44);
    mesh += '<path d="'+d+'" stroke="'+light+'" stroke-opacity="'+(.09+.46*t)+'" stroke-width=".58" fill="none"/>';
  }
  return `<svg viewBox="0 0 320 180" preserveAspectRatio="none" aria-hidden="true">
    <defs>
      <linearGradient id="${id}" x2="95%" y2="100%"><stop stop-color="${ink}"/><stop offset=".54" stop-color="${mid}"/><stop offset="1" stop-color="${bright}"/></linearGradient>
      <linearGradient id="${id}b" x1="20%" y1="0%" x2="75%" y2="100%"><stop stop-color="${bright}"/><stop offset="1" stop-color="${ink}"/></linearGradient>
      <radialGradient id="${id}c"><stop stop-color="${light}" stop-opacity=".7"/><stop offset="1" stop-color="${bright}" stop-opacity="0"/></radialGradient>
    </defs>
    <rect width="320" height="180" fill="url(#${id})"/>
    <ellipse cx="227" cy="65" rx="150" ry="116" fill="url(#${id}c)"/>
    <path d="M0 158 Q96 ${65+phase} 194 82 T335 14 V190 H0Z" fill="url(#${id}b)" opacity=".8"/>
    ${mesh}
  </svg>`;
}

const canvas = $('canvas');
const probe = $('probe');
const choices = [initial,...presets.filter(l => JSON.stringify(l)!==JSON.stringify(initial))];
let current, target, detached, rect, transform, drag, toast;
const label = id => id[0].toUpperCase()+id.slice(1).replaceAll('-',' ');
const dropped = m => detached && m.id === target;
const primary = m => !m.x && !m.y;

function activate(index, remove) {
  current = choices[index];
  $('layout').selectedIndex = index;
  $('title').textContent = current.name;
  target = remove || current.monitors.at(-1).id;
  detached = Boolean(remove);
  centerProbe();
  render();
}

function centerProbe() {
  const m = current.monitors.find(m=>m.id===target);
  const width = Math.min(1152,Math.round(m.width*.62));
  const height = Math.min(720, Math.round(m.height*.66));
  rect = { x: m.x+Math.round((m.width-width)*.55), y: m.y+Math.round((m.height-height)*.55),width,height };
}

function updateVisibility() {
  let pixels=0;
  for (const m of current.monitors) {
    if (dropped(m)) continue;
    const w=Math.min(rect.x+rect.width,m.x+m.width)-Math.max(rect.x,m.x);
    const h=Math.min(rect.y+rect.height,m.y+m.height)-Math.max(rect.y,m.y);
    pixels+=Math.max(0,w)*Math.max(0,h);
  }
  const percent = Math.round(pixels*10000/(rect.width*rect.height))/100;
  const status = $('visibility');
  status.classList.toggle('warn',percent<100);
  status.innerHTML = '<i>'+icon('eye')+'</i>'+percent+'% visible';
  probe.title = rect.width+' × '+rect.height+' at ('+rect.x+', '+rect.y+')';
}

function position(el,bounds,margin=0) {
  const {s,x,y}=transform;
  Object.assign(el.style,{
    left:x+s*bounds.x+margin+'px', top:y+s*bounds.y+margin+'px',
    width:Math.max(1,s*bounds.width-margin*2)+'px', height:Math.max(1,s*bounds.height-margin*2)+'px'
  });
}

function resize() {
  const monitors=current.monitors;
  const left=Math.min(...monitors.map(m=>m.x));
  const right=Math.max(...monitors.map(m=>m.x+m.width));
  const top=Math.min(...monitors.map(m=>m.y));
  const bottom=Math.max(...monitors.map(m=>m.y+m.height));
  const w=canvas.clientWidth, h=canvas.clientHeight;
  const s=Math.min(w*.92/(right-left),(h-80)/(bottom-top));
  transform={s,x:(w-s*(left+right))/2,y:(h-27-s*(top+bottom))/2};
  Array.from($('screens').children).forEach((el,i)=>position(el,monitors[i],w>650?5:2));
  position(probe,rect);
  updateVisibility();
}

function render() {
  $('connected').setAttribute('aria-pressed',!detached);
  $('unplug').setAttribute('aria-pressed',detached);
  $('unplug').querySelector('span').textContent='Unplug '+target;
  $('screens').replaceChildren();
  $('monitors').replaceChildren();
  current.monitors.forEach((m,i)=>{
    const selected=m.id===target;
    const choose = () => {
      if (target!==m.id) {
        target=m.id;
        centerProbe();
        render();
        $('monitors').children[i].focus({preventScroll:true});
      }
    };
    const screen=document.createElement('div');
    screen.className='screen'+(dropped(m)?' disconnected':selected?' selected':'');
    screen.title=m.id+' · '+m.width+' × '+m.height+' at ('+m.x+', '+m.y+')';
    screen.innerHTML=`<div class="wall">${dropped(m)?'':wallpaper(i)}<div class="badge">${i+1}${primary(m)?'<i>'+icon('star')+'</i>':''}</div></div>`;
    screen.onclick=choose;
    $('screens').append(screen);

    const card=document.createElement('button');
    card.className='monitor';
    card.setAttribute('aria-pressed',selected);
    card.style.setProperty('--color',colors[i%colors.length][3]);
    card.innerHTML=`<span class="number">${i+1}</span><span class="name"></span>
      <span class="spec">${m.width} × ${m.height}<em>·</em>${m.scale}%</span><span class="radio"></span>`;
    const name=card.querySelector('.name');
    name.textContent=label(m.id);
    if (dropped(m)) name.insertAdjacentHTML('beforeend','<span class="flag off">Offline</span>');
    else if (primary(m)) name.insertAdjacentHTML('beforeend','<span class="flag">Primary</span>');
    card.onclick=choose;
    $('monitors').append(card);
  });
  $('notice').lastElementChild.textContent = detached
    ? 'Window position held fixed. Windows may move it during a live test.'
    : 'Preview only. Your desktop stays unchanged.';
  resize();
}

function move(x,y) {
  const t=transform;
  const clamp=(n,min,max)=>Math.round(Math.max(min,Math.min(max,n)));
  rect.x=clamp(x,-t.x/t.s,(canvas.clientWidth-t.x)/t.s-rect.width);
  rect.y=clamp(y,-t.y/t.s,(canvas.clientHeight-38-t.y)/t.s-rect.height);
  position(probe,rect);
  updateVisibility();
}
probe.onpointerdown=e=>{
  probe.setPointerCapture(e.pointerId);
  drag={x:e.clientX,y:e.clientY,start:{...rect}};
};
probe.onpointermove=e=>{
  if (drag) move(drag.start.x+(e.clientX-drag.x)/transform.s,drag.start.y+(e.clientY-drag.y)/transform.s);
};
probe.onlostpointercapture=()=>drag=null;
probe.onkeydown=e=>{
  const delta={ArrowUp:[0,-1],ArrowDown:[0,1],ArrowLeft:[-1,0],ArrowRight:[1,0]}[e.key];
  if (!delta) return;
  e.preventDefault();
  const step = e.shiftKey ? 100 : 10;
  move(rect.x+step*delta[0],rect.y+step*delta[1]);
};

function notify(text) {
  const message=$('message');
  message.textContent=text;
  message.hidden=false;
  clearTimeout(toast);
  toast=setTimeout(()=>message.hidden=true,3200);
}

$('connected').onclick=()=>{detached=false;render()};
$('unplug').onclick=()=>{detached=true;render()};
$('reset').onclick=()=>activate($('layout').selectedIndex,null);
$('layout').onchange=e=>activate(e.target.selectedIndex,null);
$('import').onclick=()=>$('file').click();

function validate(layout) {
  const screens=layout.monitors;
  const ids=new Set();
  const int=(value,min,max)=>Number.isInteger(value)&&value>=min&&value<=max;
  if (typeof layout.name!=='string'||!layout.name.trim()||[...layout.name].length>60||
      !Array.isArray(screens)||!int(screens.length,1,8)) return false;
  for (const m of screens){
    if (typeof m.id!=='string'||!/^[a-zA-Z0-9_-]{1,32}$/.test(m.id)||ids.has(m.id)||
        !int(m.x,-32768,32767)||!int(m.y,-32768,32767)||!int(m.width,320,8192)||
        !int(m.height,320,8192)||!int(m.scale,100,500)) return false;
    ids.add(m.id);
  }
  const reached=new Set(screens.filter(primary));
  if (reached.size!==1) return false;
  for (const a of reached) for (const b of screens) {
    if (a===b) continue;
    const w=Math.min(a.x+a.width,b.x+b.width)-Math.max(a.x,b.x);
    const h=Math.min(a.y+a.height,b.y+b.height)-Math.max(a.y,b.y);
    if (w>0 && h>0) return false;
    if ((w===0 && h>0)||(w>0 && h===0)) reached.add(b);
  }
  return reached.size===screens.length;
}
$('file').onchange=async e=>{
  const file=e.target.files[0];
  e.target.value='';
  if (!file) return;
  try {
    if (file.size>65536) throw Error();
    const layout=JSON.parse(await file.text());
    if (!validate(layout)) throw Error();
    addLayout(layout);
  } catch {
    notify('Select a valid DisplayLab layout JSON file.');
  }
};
$('export').onclick=()=>{
  const link=document.createElement('a');
  link.href=URL.createObjectURL(new Blob([JSON.stringify(current,null,2)+'\n'],{type:'application/json'}));
  link.download='displaylab-layout.json';
  link.click();
  setTimeout(()=>URL.revokeObjectURL(link.href),1000);
};
$('copy').onclick=async()=>{
  const call={name:'preview_layout',arguments:{layout:current,unplug:target,window:rect}};
  const text=JSON.stringify(call,null,2);
  try {
    await navigator.clipboard.writeText(text);
    notify('Copied preview_layout with both visibility measurements.');
  }catch{window.prompt('Copy the MCP tool call',text)}
};
function addLayout(layout) {
  choices.push(layout);
  $('layout').add(new Option(layout.name));
  activate(choices.length-1,null);
}
const fields = ['id','x','y','width','height','scale'];
function readRows() {
  return Array.from($('rows').rows,row => Object.fromEntries(fields.map((key,i)=>{
    const input=row.cells[i].firstChild;
    return [key,i===0 ? input.value : input.valueAsNumber];
  })));
}
function addRow(m) {
  const row=$('rows').insertRow();
  for (const key of fields) {
    const input=document.createElement('input');
    input.required=true;
    input.setAttribute('aria-label',key);
    if (key==='id') input.pattern='[a-zA-Z0-9_\\-]{1,32}';
    else {
      input.type='number';
      const position=key==='x'||key==='y';
      input.min=position?-32768:key==='scale'?100:320;
      input.max=position?32767:key==='scale'?500:8192;
    }
    input.value=m[key];
    row.insertCell().append(input);
  }
  const remove=document.createElement('button');
  remove.type='button';
  remove.innerText='×';
  remove.setAttribute('aria-label','Remove display');
  remove.onclick=()=>{row.remove();$('add').disabled=false};
  row.insertCell().append(remove);
  $('add').disabled=$('rows').rows.length>=8;
}
$('edit').onclick=()=>{
  $('name').value=current.name;
  $('rows').replaceChildren();
  $('issue').textContent='';
  current.monitors.forEach(addRow);
  $('editor').showModal();
};
$('cancel').onclick=()=>$('editor').close();
$('add').onclick=()=>{
  const rows=readRows();
  const east=rows.sort((a,b)=>(b.x+b.width)-(a.x+a.width))[0];
  let n=1;
  while(rows.some(m=>m.id==='display-'+n)) n++;
  addRow({id:'display-'+n,x:east?east.x+east.width:0,y:east?east.y:0,width:1920,height:1080,scale:100});
};
$('form').onsubmit=e=>{
  e.preventDefault();
  const layout={name:$('name').value.trim(),monitors:readRows()};
  if (!validate(layout)) {
    $('issue').textContent='Check for duplicate IDs, gaps or overlaps. Place one display at (0, 0).';
    return;
  }
  $('editor').close();
  addLayout(layout);
};
choices.forEach(layout=>$('layout').add(new Option(layout.name)));
activate(0,unplug);
new ResizeObserver(resize).observe(canvas);
