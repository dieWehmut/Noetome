function showDecision() {
  const choice=choices.get(selected.path);
  press(el('keep'),choice==='keep');
  press(el('replace'),choice==='replace');
  el('clear').disabled=!choice;
  el('nextPending').disabled=manual.length===choices.size;
  el('choiceHint').textContent=choice==='keep'?'保存意见后，请用 vault approve-reviewed 提交。提交保留意见会阻止整份批准，已生成的批准也会失效。':
    choice==='replace'?'已记录按本次计划执行的意见。保存后仍需另行批准和发布。':'尚未选择。页面只记录意见，不会更改文件。';
}
function decide(value) {
  if (!selected || !selected.manual) return;
  if(value) choices.set(selected.path,value);
  else choices.delete(selected.path);
  if(filter==='pending' && value) {
    // 不在按钮下方悄悄换成下一篇，避免连续点击误选。
    filter='manual';
    const query=el('search').value.trim().toLowerCase();
    filtered=manual.filter(f=>f.path.toLowerCase().includes(query));
    page=Math.floor(filtered.indexOf(selected)/pageSize)+1;
    list();showDecision();
    notice('已保留当前文件的显示。可点“下一项未选”继续核对。');
  } else {
    list();showDecision();
  }
}
function nextPending() {
  const at=manual.indexOf(selected);
  const target=manual.slice(at+1).concat(manual.slice(0,at+1)).find(f=>!choices.has(f.path));
  if (!target) return;
  el('search').value='';filter='manual';refilter(target);select(target,true);
}
function documentForSave() {
  const decisions=manual.filter(file=>choices.has(file.path)).map(file=>({
    path:file.path,current_sha256:file.current.sha256,candidate_sha256:file.candidate.sha256,
    decision:choices.get(file.path)
  }));
  const complete=decisions.length===manual.length;
  return {policy:complete?data.policy:data.policy+'-draft',plan_sha256:data.plan_sha256,decisions};
}
function ask(title,body,note,verb,action) {
  el('confirmTitle').textContent=title;
  el('confirmBody').textContent=body;
  el('confirmNote').textContent=note;
  el('download').textContent=verb;
  el('download').onclick=()=>{el('confirm').close();action();};
  el('confirm').showModal();
  el('cancel').focus();
}
function save() {
  const out=documentForSave();
  const left=manual.length-choices.size, keep=out.decisions.filter(d=>d.decision==='keep').length;
  const summary='共 '+manual.length+' 项。已选保留 '+keep+' 项，按计划执行 '+(choices.size-keep)+' 项，余下 '+left+' 项未选。';
  const note=left?'进度文件只能在本计划中继续核对，不能用于批准。':
    keep?'保存文件不会撤销批准。请用 vault approve-reviewed 提交，原计划的批准才会失效。请在开始发布前完成这一步。':
    '意见不包含笔记正文。请核对后使用 vault approve-reviewed。批准后还需单独执行发布。';
  ask(left?'保存核对进度':'保存逐项意见',summary,note,'保存 JSON',()=>{
    const blob=new Blob([JSON.stringify(out,null,2)+'\n'],{type:'application/json'});
    if(blob.size>8*1024*1024) return notice('意见文件超过 8 MiB，请拆分计划后重试。',true);
    const url=URL.createObjectURL(blob);
    const a=make('a');
    a.href=url;
    a.download='Noetome-'+data.plan_sha256.slice(0,12)+(left?'-未完成':'-逐项意见')+'.json';
    document.body.append(a);a.click();a.remove();
    setTimeout(()=>URL.revokeObjectURL(url),30000);
    notice('已请求保存 JSON。请确认下载完成，页面未执行批准或发布。');
  });
}
function validateInput(doc) {
  const exact=(obj,keys)=>obj && typeof obj==='object' && !Array.isArray(obj) &&
    Object.keys(obj).length===keys.length && keys.every(key=>Object.prototype.hasOwnProperty.call(obj,key));
  if(!exact(doc,['policy','plan_sha256','decisions']) || doc.plan_sha256!==data.plan_sha256 ||
      ![data.policy,data.policy+'-draft'].includes(doc.policy) || !Array.isArray(doc.decisions) ||
      doc.decisions.length>manual.length || (doc.policy===data.policy)!==(doc.decisions.length===manual.length))
    throw Error('invalid document');
  const result=new Map();
  for (const choice of doc.decisions) {
    if(!exact(choice,['path','current_sha256','candidate_sha256','decision'])) throw Error('missing fields');
    const file=byPath.get(choice.path);
    if(!file || result.has(choice.path) || choice.current_sha256!==file.current.sha256 ||
        choice.candidate_sha256!==file.candidate.sha256 || !['replace','keep'].includes(choice.decision))
      throw Error('invalid choice');
    result.set(choice.path,choice.decision);
  }
  return result;
}
async function restore() {
  const file=el('input').files[0];
  el('input').value='';
  if(!file) return;
  if(file.size>8*1024*1024) return notice('文件过大，请选择本页保存的 JSON。',true);
  try{
    const raw=new TextDecoder('utf-8',{fatal:true}).decode(await file.arrayBuffer());
    const parsed=JSON.parse(raw);
    const loaded=validateInput(parsed);
    // 只载入本页保存的精确格式，避免同名键、重复字段被浏览器静默覆盖。
    if (JSON.stringify(parsed,null,2)+'\n'!==raw) throw Error('unexpected JSON encoding');
    const keep=[...loaded.values()].filter(value=>value==='keep').length;
    ask('载入本计划的进度？','所选文件中有 '+keep+' 项保留，'+(loaded.size-keep)+' 项按计划执行。',
      '将替换页面中已有的 '+choices.size+' 项选择。载入后请逐项核对意见。','载入进度',()=>{
        choices.clear();for (const [path,value] of loaded) choices.set(path,value);
        el('search').value='';filter='manual';
        refilter(manual.find(f=>!choices.has(f.path)) || manual[0]);
        toggle(false);window.scrollTo({top:0});
        notice('已载入 '+choices.size+' 项选择。没有改写笔记。');
      });
  }catch{
    notice('无法载入。请选择本计划保存的有效进度或意见文件，原选择已保留。',true);
  }
}
