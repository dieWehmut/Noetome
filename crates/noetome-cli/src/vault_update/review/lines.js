const firstLines=100;
function asLines(text) {
  if (text===null || text==='') return [];
  const lines=text.split('\n');
  if(lines[lines.length-1]==='') lines.pop();
  return lines.map((line,i)=>(i<lines.length-1 || text.endsWith('\n'))?line+'\n':line);
}
function lineAt(text,index,type) {
  const row=make('div',undefined,'line '+type);
  const number=make('span',String(index+1),'ln');
  number.setAttribute('aria-hidden','true');
  const body=make('span',undefined,'user');
  const end=text.endsWith('\r\n')?'CRLF':text.endsWith('\n')?'LF':'无换行';
  const value=text.replace(/\r?\n$/,'');
  // 把无法从排版分辨的方向控制符和单独的 CR 显式显示。永远不解释 HTML。
  const visible=endings?value.replace(/[\u0000-\u0008\u000b-\u001f\u007f\u061c\u200b-\u200f\u202a-\u202e\u2066-\u2069\ufeff]/g,
    ch=>'⟨U+'+ch.codePointAt(0).toString(16).toUpperCase().padStart(4,'0')+'⟩'):value;
  const show=full=>{
    body.replaceChildren();
    if(!full && visible.length>4000) {
      const preview=visible.slice(0,4000).replace(/[\ud800-\udbff]$/,'');
      body.append(document.createTextNode(preview+'…'),button('展开本行（共 '+visible.length+' 个字符单元）',()=>show(true),'plain'));
    } else {
      body.textContent=visible;
      if(endings) body.append(make('span','  '+end,'eol'));
    }
  };
  show(false);
  row.append(number,body);
  return row;
}

function pane(key,side,region) {
  const block=make('section',undefined,'pane '+side);
  const version=selected[key];
  const header=make('div',undefined,'pane-head');
  const title=key==='generated' && selected.generation===0 ? '接管时基准' : names[key];
  const body=make('div');
  header.append(make('b',title));
  block.append(header,body);
  if(version.sha256===null) {
    body.append(make('p',key==='candidate'?'按计划移除原路径。':'该版本没有这个文件。','marker'));
    return block;
  }
  if(version.text===null) {
    body.append(make('p','附件或非文本文件，共 '+version.bytes.toLocaleString('zh-CN')+' 字节。下方可核对摘要。','marker'));
    return block;
  }
  const lines=asLines(version.text);
  if(!lines.length){
    body.append(make('p','文件存在，内容为空。','marker'));
    return block;
  }
  const lo=region?region[0]:0, hi=region?region[1]:lines.length;
  const count=hi-lo;
  let cursor=region?Math.max(0,lo-2):0;
  const end=region?Math.min(lines.length,hi+2):lines.length;
  header.append(make('span',!region ? lines.length+' 行' : !count ? '此处无对应行' :
    (count===1?'第 '+(lo+1)+' 行':'第 '+(lo+1)+'–'+hi+' 行')));
  const more=button('显示后续行',()=>append(),'plain');
  const label=make('span',undefined,'marker');
  function append(){
    const finish=Math.min(cursor+firstLines,end);
    for(;cursor<finish;cursor++){
      if(region && count===0 && cursor===lo) body.append(make('div','┄ 空位 ┄','marker'));
      const tag=!region?'':cursor>=lo && cursor<hi?'different':'context';
      body.append(lineAt(lines[cursor],cursor,tag));
    }
    if(region && count===0 && end===lo && cursor===end) body.append(make('div','┄ 空位 ┄','marker'));
    more.hidden=label.hidden=cursor>=end;
    label.textContent='此范围还剩 '+(end-cursor)+' 行';
  }
  append();
  block.append(label,more);
  return block;
}

function draw() {
  if(!selected) return;
  const container=el('viewer');
  container.replaceChildren();
  press(el('wrap'),endings);
  el('wrap').textContent=endings?'隐藏行尾':'显示行尾';
  for(const tab of el('views').children) press(tab,tab.dataset.view===view);
  const panes=make('div',undefined,'panes');
  const range=make('div',undefined,'ranges');
  container.append(range,panes);
  if(view==='full') {
    range.textContent='显示完整的 Markdown 原文。长文每次展开 100 行。';
    panes.classList.add('three');
    for(const key of Object.keys(names)) panes.append(pane(key,'',null));
    return;
  }
  const [a,b]=view==='edits'?['generated','current']:['current','candidate'];
  const diff=selected[view];
  if(diff===null || !diff.length) {
    // 缺失与空文件都没有文本行，只有文件指纹也一致时才能说相同。
    const left=selected[a].sha256, right=selected[b].sha256;
    if(left===right) {
      range.textContent=left===null?'两个版本均无此文件。':'两个版本的内容相同。';
      return;
    }
    range.textContent=diff===null?'包含非文本内容，请核对字节数和摘要。':
      left===null?'新增了空文件。':'空文件已不在原位置。';
    panes.append(pane(a,'minus',null),pane(b,'plus',null));
    return;
  }
  const shift=step=>{hunk+=step;draw();};
  const nav=make('div',undefined,'range-shift');
  const prev=button('‹',()=>shift(-1)), next=button('›',()=>shift(1));
  prev.setAttribute('aria-label','上一处差异');next.setAttribute('aria-label','下一处差异');
  prev.disabled=hunk<=0;next.disabled=hunk>=diff.length-1;
  const menu=make('select');menu.setAttribute('aria-label','选择差异');
  diff.forEach((item,i)=>{
    const option=make('option','第 '+(i+1)+' / '+diff.length+' 处');
    option.value=i;
    menu.append(option);
  });
  menu.value=hunk;menu.onchange=()=>{hunk=Number(menu.value);draw();};
  nav.append(prev,menu,next);range.append(nav);
  const item=diff[hunk];
  range.append(make('span','变化范围 · 原 '+(item.a_end-item.a_start)+' 行，新 '+(item.b_end-item.b_start)+' 行'));
  panes.append(pane(a,'minus',[item.a_start,item.a_end]),pane(b,'plus',[item.b_start,item.b_end]));
}
setup();
