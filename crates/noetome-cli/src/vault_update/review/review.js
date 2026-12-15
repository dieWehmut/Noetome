'use strict';
const el = id => document.getElementById(id);
const make = (tag, text, cls) => {
  const node = document.createElement(tag);
  if (text !== undefined) node.textContent = text;
  if (cls) node.className = cls;
  return node;
};
const button = (name, action, cls) => {
  const b = make('button', name, cls);
  b.onclick = action;
  return b;
};
const press = (node, value) => node.setAttribute('aria-pressed', String(value));
const data = JSON.parse(el('review-data').textContent);
const files = data.files;
const names = {generated: '上次生成', current: '当前文件', candidate: '新候选'};
const choices = new Map();
const manual = files.filter(file => file.manual);
const byPath = new Map(manual.map(file => [file.path, file]));
const pageSize = 20;
const first = manual[0] || files[0];
let selected = first;
let filter = manual.length ? 'manual' : 'all';
let view = manual.length ? 'edits' : 'changes';
let filtered = [], page = 1, hunk = 0, endings = false;
let noticeTimer;

function notice(message, error=false) {
  clearTimeout(noticeTimer);
  el('notice').textContent = message;
  el('notice').hidden = false;
  el('notice').classList.toggle('error',error);
  noticeTimer = setTimeout(() => { el('notice').hidden=true; }, error ? 8500 : 4800);
}
el('notice').onclick = () => { el('notice').hidden=true; };

function setup() {
  const kind = data.kind==='rollback' ? '回滚' : '更新';
  el('scope').textContent = '本次'+kind;
  el('planCaption').textContent = kind+'计划 · '+files.length+' 项变更 · '+data.dependencies.length+' 项只读依赖';
  el('reason').textContent = data.summary;
  for (const [label, text] of [['候选编号',data.case_id], ['计划时间',data.created_at],
      ['绑定范围',data.affected_count+' 个文件，含 '+manual.length+' 项需逐项决定的改动'], ['计划 SHA-256',data.plan_sha256]]) {
    el('planInfo').append(make('dt',label),make('dd',text,'user'));
  }
  el('dep').hidden = !data.dependencies.length && !data.other_impacts.length;
  el('depCaption').textContent = '查看只读依赖和其他影响';
  el('dep').ontoggle = () => {
    if (!el('dep').open || el('dependencies').childElementCount) return;
    for (const path of data.dependencies) el('dependencies').append(make('li',path,'user'));
    for (const impact of data.other_impacts) {
      el('dependencies').append(make('li',impact.path+' · '+impact.detail,'user'));
    }
  };
  for (const id of ['tracker','filters','save','resume','saveTip']) el(id).hidden = !manual.length;
  el('search').oninput = () => refilter();
  for (const b of el('filters').children) b.onclick = () => {
    filter=b.dataset.filter;
    refilter();
  };
  el('reset').onclick = () => {el('search').value='';filter='all';refilter();};
  el('toggle').onclick = () => toggle(!document.querySelector('.side').classList.contains('open'));
  el('back').onclick = () => flip(page-1);
  el('forward').onclick = () => flip(page+1);
  el('page').onchange = () => flip(el('page').valueAsNumber);
  el('page').onkeydown = event => {if(event.key==='Enter') event.target.blur();};
  el('prev').onclick = () => move(-1);
  el('next').onclick = () => move(1);
  for(const b of el('views').children) b.onclick = () => {view=b.dataset.view;hunk=0;draw();};
  el('wrap').onclick = () => {endings=!endings;draw();};
  el('nextPending').onclick = nextPending;
  el('keep').onclick = () => decide('keep');
  el('replace').onclick = () => decide('replace');
  el('clear').onclick = () => decide(null);
  el('save').onclick = save;
  el('cancel').onclick = () => el('confirm').close();
  el('resume').onclick = () => el('input').click();
  el('input').onchange = restore;
  refilter(first);
}
function toggle(open) {
  document.querySelector('.side').classList.toggle('open',open);
  el('toggle').setAttribute('aria-expanded',String(open));
  el('toggle').textContent = open ? '收起列表' : '浏览文件';
}
function move(direction) {
  const at=filtered.indexOf(selected);
  if (filtered[at+direction]) select(filtered[at+direction],true);
}
function flip(value) {
  page=Number.isInteger(value) ? Math.min(Math.max(value,1),pageCount()) : page;
  const target=filtered[(page-1)*pageSize];
  if (target) select(target,false); else list();
}
function pageCount(){return Math.max(1,Math.ceil(filtered.length/pageSize));}
function refilter(prefer) {
  const query=el('search').value.trim().toLowerCase();
  filtered=files.filter(f => (filter==='all' || (f.manual && (filter==='manual' || !choices.has(f.path))))
    && f.path.toLowerCase().includes(query));
  select(filtered.includes(prefer) ? prefer : filtered[0],false);
}
function select(file,focus) {
  selected=file;
  page=file ? Math.floor(filtered.indexOf(file)/pageSize)+1 : 1;
  hunk=0;
  view=file && file.manual ? 'edits' : 'changes';
  el('item').hidden=!file;
  el('empty').hidden=!!file;
  list();
  if (file) {
    details(file);
    draw();
    if (focus) {
      toggle(false);
      el('title').focus({preventScroll:true});
      window.scrollTo({top:0});
    }
  }
}

function list() {
  const left=manual.length-choices.size;
  el('total').textContent = files.length+' 项'+(manual.length?' · '+left+' 项未选':'');
  el('progressText').textContent = '已决定 '+choices.size+' / '+manual.length;
  el('remaining').textContent = left ? left+' 项未选' : '已选完';
  el('progress').max=Math.max(1,manual.length);
  el('progress').value=choices.size;
  el('save').textContent = left ? '保存进度' : '保存意见';
  el('save').disabled = choices.size===0;
  for(const b of el('filters').children) press(b,b.dataset.filter===filter);
  const ul=el('list');
  ul.replaceChildren();
  for (const file of filtered.slice((page-1)*pageSize,page*pageSize)) {
    const li=make('li'), b=button(undefined,()=>select(file,true));
    const bits=file.path.split('/'), short=bits.pop();
    const decision=choices.get(file.path);
    const label=decision==='keep'?'已选保留':decision==='replace'?'已选按计划执行':
      file.manual?'需决定':file.action==='delete'?'移除':'写入';
    b.append(make('bdi',short,'user'),make('span',label+(bits.length?' · '+bits.join('/'):''),
      'user small '+(decision?'done':file.manual?'attention':'')));
    b.setAttribute('aria-current',String(selected===file));
    b.title=file.path;
    li.append(b);ul.append(li);
  }
  el('page').value=page;el('page').max=pageCount();el('pages').textContent=pageCount();
  el('page').disabled=pageCount()<=1;
  el('back').disabled=page<=1;el('forward').disabled=page>=pageCount();
  el('results').textContent = '符合 '+filtered.length+' 项';
  const at=filtered.indexOf(selected);
  el('prev').disabled=at<1;el('next').disabled=at<0 || at+1>=filtered.length;
  el('position').textContent=(at+1)+' / '+filtered.length;
  const active = ul.querySelector('[aria-current=true]');
  if (active) {
    const row = active.getBoundingClientRect(), pane = ul.getBoundingClientRect();
    if (row.bottom>pane.bottom) ul.scrollTop+=row.bottom-pane.bottom;
    if (row.top<pane.top) ul.scrollTop-=pane.top-row.top;
  }
}

function details(f) {
  const remove=f.action==='delete';
  const missing=f.current.sha256===null;
  el('title').textContent=f.path.split('/').pop();
  el('path').textContent=f.path;
  el('path').hidden=!f.path.includes('/');
  el('action').textContent=remove?'移除旧路径':missing?(f.manual?'重新写入':'新增'):'更新';
  el('action').classList.toggle('remove',remove);
  el('origin').textContent=f.generation?'上次版本 #'+f.generation:'初次接管基准';
  el('badge').textContent=f.manual?'需逐项决定':'';
  el('impacts').replaceChildren(...f.impacts.map(item=>make('span',item.detail,'user')));
  el('warning').hidden=!f.manual;
  el('choices').hidden=!f.manual;
  if (f.manual) {
    el('warning').textContent=missing?'上次生成的文件已不在原位置。按计划执行会在此处重新创建它。':
      remove?'上次生成后原文件发生过改动。按计划执行会移除这个路径，请同时检查新位置的内容。':
      '当前文件可能含有你的批注。请先看已有改动，再核对本次更新。替换会覆盖整份文件。';
    el('keep').textContent=missing?'保持缺失':'保留当前';
    el('replace').textContent=remove?'同意移除旧文件':missing?'同意重新写入':'按候选替换';
    showDecision();
  }
  el('digests').open=false;
  const sums=el('hashes');
  sums.replaceChildren();
  for (const [key,name] of Object.entries(names)) {
    const version=f[key];
    sums.append(make('div',name+(version.sha256?' · '+version.bytes.toLocaleString('zh-CN')+' 字节':'')),
      make('code',version.sha256||'文件不存在','digest'));
  }
}
