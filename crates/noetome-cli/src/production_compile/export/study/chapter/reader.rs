//! Verified, read-only chapter sessions shared with the desktop.
//! Never accept an evidence identity or Markdown range from a webview.
use super::*;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Binding {
    schema_version: u32,
    project: PathBuf,
    project_id: String,
    run_id: String,
    revision: u64,
    profile: PathBuf,
    pin: String,
    work: PathBuf,
    vault: PathBuf,
    include_original: bool,
}

fn local(path: &Path) -> ResultOf<PathBuf> {
    #[cfg(windows)]
    if !matches!(path.components().next(),Some(Component::Prefix(p)) if matches!(p.kind(),std::path::Prefix::Disk(_) | std::path::Prefix::VerbatimDisk(_)))
    {
        return Err(integrity("阅读入口只支持本机盘符绝对路径。"));
    }
    if !path.is_absolute() {
        return Err(integrity("阅读入口必须使用绝对路径。"));
    }
    project::check_components(path)
}

impl Binding {
    pub(super) fn new(
        project: &Path,
        summary: &RunSummary,
        project_id: &str,
        profile: &Path,
        work: &Path,
        vault: &Path,
        pin: &str,
        include_original: bool,
    ) -> ResultOf<Self> {
        Ok(Self {
            schema_version: 1,
            project: local(project)?,
            project_id: project_id.into(),
            run_id: summary.run_id.clone(),
            revision: summary.ir_revision,
            profile: local(profile)?,
            pin: pin.into(),
            work: local(work)?,
            vault: local(vault)?,
            include_original,
        })
    }
    pub(super) fn save(&self, path: &Path) -> ResultOf<()> {
        let path = local(path)?;
        crate::extraction_preview::ensure_outside_vault(&path)?;
        if path_exists(&path)?
            || within(&path, &self.project)?
            || within(&path, &self.vault)?
            || path.extension().and_then(|x| x.to_str()) != Some("json")
        {
            return Err(integrity("入口须为项目及阅读库之外不存在的 JSON 文件。"));
        }
        let bytes = encode(self)?;
        if bytes.len() > 65536 {
            return Err(integrity("阅读入口过大。"));
        }
        let mut f = store::guarded(&path, true, false)?;
        f.write_all(&bytes)
            .and_then(|_| f.sync_all())
            .map_err(|e| ProjectError::io(&path, e))?;
        drop(f);
        if read_artifact(&path, 65536)? != bytes {
            return Err(integrity("阅读入口写入后发生变化。"));
        }
        Ok(())
    }
}

fn attach(summary: &RunSummary, files: &mut Files, report: &mut Value) -> ResultOf<()> {
    let src = full_original(summary)?;
    let mut notes = String::from_utf8(
        files
            .remove(SOURCES)
            .ok_or_else(|| integrity("缺少来源索引。"))?,
    )
    .map_err(|_| integrity("来源索引编码错误。"))?;
    notes = notes.replace("本章未附原件。", "本章附有完整原件。");
    notes.push_str(
        "\n## 原课件逐页查阅\n\n下列链接按 PDF 物理页排列，包括未形成独立要点的页面。\n\n",
    );
    for page in 1..=src.physical_pages {
        writeln!(notes, "- [[{BOOK_PDF}#page={page}|第 {page} 页]]").unwrap();
    }
    check_note_size(&notes)?;
    report["files"][SOURCES] = json!(sha256(notes.as_bytes()));
    report["original"] = json!({"path":BOOK_PDF,"sha256":src.source_sha256,"bytes":src.byte_length,"pages":src.physical_pages});
    files.insert(SOURCES, notes.into_bytes());
    let mut index = strict_json(&files[INDEX], "章节索引")?;
    index["report"] = report.clone();
    files.insert(INDEX, encode(&index)?);
    Ok(())
}

pub(super) fn deliver(
    project: &Path,
    summary: &RunSummary,
    mut files: Files,
    mut report: Value,
    out: &Path,
    verify: bool,
    include: bool,
) -> ResultOf<Value> {
    let original = if include {
        attach(summary, &mut files, &mut report)?;
        Some(full_original(summary)?)
    } else {
        None
    };
    if verify {
        verify_files(&project::check_components(out)?, &files, original)?;
    } else {
        publish(project, &summary.run_id, out, &files, original)?;
    }
    report["index_sha256"] = json!(sha256(&files[INDEX]));
    report["operation"] = json!(if verify { "verified" } else { "exported" });
    Ok(report)
}

pub struct ChapterReader {
    project: PathBuf,
    project_id: String,
    summary: RunSummary,
    entry: Option<(PathBuf, String, Binding)>,
    files: Files,
    report: Value,
    index: Value,
    token: String,
}

impl ChapterReader {
    /// The entry contains local paths. It must be explicitly selected or passed
    /// at launch. It is never discovered by scanning an imported document.
    pub fn open(path: &Path) -> ResultOf<Self> {
        let path = local(path)?;
        let raw = read_artifact(&path, 65536)?;
        let binding: Binding = serde_json::from_value(strict_json(&raw, "本地阅读入口")?)
            .map_err(|_| integrity("请选择由 chapter-entry 生成的本地阅读入口。"))?;
        if binding.schema_version != 1 || !is_sha256(&binding.pin) {
            return Err(integrity("阅读入口版本或摘要无效。"));
        }
        for member in [
            &binding.project,
            &binding.vault,
            &binding.profile,
            &binding.work,
        ] {
            local(member)?;
        }
        let profile: Profile = serde_json::from_value(strict_json(
            &read_artifact(&binding.profile, 128 * 1024)?,
            "编排配置",
        )?)
        .map_err(|_| integrity("编排配置无法读取。"))?;
        let project = binding.project.clone();
        let (store, _lease, summary, config, chapter) =
            prepare(&project, &binding.run_id, profile)?;
        if store.project_id() != binding.project_id
            || summary.ir_revision != binding.revision
            || chapter.pin != binding.pin
        {
            return Err(integrity("章节版本与入口不一致，请重新核对。"));
        }
        let retained = retain::read(&project, &binding.run_id, &binding.work, &chapter)?;
        let answers = match chapter.profile.mode {
            Mode::Assisted => author::run(
                &project,
                &store,
                &config,
                &summary,
                &chapter,
                &binding.work,
                0,
            )?,
            Mode::Offline => Vec::new(),
        };
        let (files, report) = organize::compile(&chapter, &answers, retained)?;
        let reader = Self::from_files(
            project,
            store.project_id(),
            summary,
            Some((path, sha256(&raw), binding)),
            files,
            report,
        )?;
        reader.check_files()?;
        Ok(reader)
    }

    /// Local extractive preview for a normal run with no saved writing plan.
    pub fn offline(project: &Path, run: &str, revision: u64) -> ResultOf<Self> {
        let project = local(project)?;
        let profile = Profile {
            schema_version: 1,
            run_id: run.into(),
            ir_revision: revision,
            title: "学习笔记".into(),
            mode: Mode::Offline,
            review_only: Vec::new(),
            retained_plan_sha256: None,
            section_titles: BTreeMap::new(),
        };
        let (store, _lease, summary, _, chapter) = prepare(&project, run, profile)?;
        let (files, report) = organize::compile(&chapter, &[], None)?;
        Self::from_files(project, store.project_id(), summary, None, files, report)
    }
    fn from_files(
        project: PathBuf,
        project_id: &str,
        summary: RunSummary,
        entry: Option<(PathBuf, String, Binding)>,
        files: Files,
        report: Value,
    ) -> ResultOf<Self> {
        let index = strict_json(&files[INDEX], "章节索引")?;
        Ok(Self {
            project,
            project_id: project_id.into(),
            summary,
            entry,
            files,
            report,
            index,
            token: uuid::Uuid::new_v4().to_string(),
        })
    }
    pub fn project(&self) -> &Path {
        &self.project
    }
    pub fn run(&self) -> &RunSummary {
        &self.summary
    }
    pub fn token(&self) -> &str {
        &self.token
    }

    fn check_files(&self) -> ResultOf<()> {
        if let Some((path, hash, b)) = &self.entry {
            if sha256(&read_artifact(path, 65536)?) != *hash {
                return Err(integrity("阅读入口已变更。"));
            }
            let profile: Profile = serde_json::from_value(strict_json(
                &read_artifact(&b.profile, 128 * 1024)?,
                "本地配置",
            )?)
            .map_err(|_| integrity("编排配置已改变。"))?;
            if json!(profile) != self.index["profile"] {
                return Err(integrity("编排配置已改变。"));
            }
            if let Some(pin) = &profile.retained_plan_sha256 {
                if sha256(&read_artifact(
                    &b.work.join("retained-plan.json"),
                    1024 * 1024,
                )?) != *pin
                {
                    return Err(integrity("保留计划已改变。"));
                }
            }
            if b.include_original {
                let mut attached = self.files.clone();
                attach(&self.summary, &mut attached, &mut self.report.clone())?;
                verify_files(&b.vault, &attached, Some(full_original(&self.summary)?))?;
            } else {
                verify_files(&b.vault, &self.files, None)?;
            }
        }
        Ok(())
    }
    pub fn current(&self) -> ResultOf<()> {
        self.check_files()?;
        let store = required(&self.project)?;
        let snapshot = store.read_snapshot()?;
        let id = &self.summary.run_id;
        let now = snapshot.summary(id)?;
        if store.project_id() != self.project_id
            || now.ir_revision != self.summary.ir_revision
            || now.status == "running"
            || snapshot.settled_version(id)? != self.index["input"]["usage_version"]
            || digest(&now.sources)? != digest(&self.summary.sources)?
        {
            return Err(integrity(
                "项目、运行或原件版本已变更，请重新打开学习笔记。",
            ));
        }
        Ok(())
    }

    pub fn view(&self) -> ResultOf<Value> {
        let body =
            std::str::from_utf8(&self.files[BODY]).map_err(|_| integrity("正文编码错误。"))?;
        let mut paragraphs = Vec::new();
        for p in field_array(&self.index, "paragraphs")? {
            let line = page_text_slice(
                body,
                field_u64(p, "start_byte")?,
                field_u64(p, "end_byte")?,
                "正文",
            )?;
            if sha256(line.as_bytes()) != p["sha256"] {
                return Err(integrity("段落映射失效。"));
            }
            paragraphs.push(json!({"heading":p["heading"],"text":line}));
        }
        let data = &self.index["input"];
        let mut issues = Vec::new();
        for (position, key) in field_array(data, "order")?.iter().enumerate() {
            let id = key.as_str().ok_or_else(|| integrity("候选身份缺失。"))?;
            let row = &data["records"][id];
            let dest = &self.index["coverage"][id];
            let reason = if dest["destination"] == "pending" {
                &dest["reason"]
            } else {
                &dest["claim"]["caveat"]
            };
            if reason.is_string() {
                issues.push(json!({"position":position,"reason":reason,"content":row["atom"]["content"],"source":row["decision"]["source_id"],"page":row["decision"]["page_number"]}));
            }
        }
        for page in field_array(data, "no_atoms")? {
            issues.push(
                json!({"reason":"未形成独立要点，请回看原图。","source":page[0],"page":page[1]}),
            );
        }
        let value = json!({"title":self.index["profile"]["title"],"pin":self.report["pin"],"token":self.token,
            "project":self.project,"run":self.summary,"paragraphs":paragraphs,"issues":issues,
            "can_attach":full_original(&self.summary).is_ok(),"saved":self.entry.is_some(),
            "mode":self.report["mode"],"pending":self.report["pending"],"original":self.entry.as_ref().is_some_and(|(_,_,b)|b.include_original)});
        if encode(&value)?.len() > 8 * 1024 * 1024 {
            return Err(integrity("本章超出桌面阅读载荷上限。"));
        }
        Ok(value)
    }

    pub fn sources(&self, paragraph: usize) -> ResultOf<Value> {
        self.current()?;
        let p = field_array(&self.index, "paragraphs")?
            .get(paragraph)
            .ok_or_else(|| integrity("段落不存在。"))?;
        self.links(field_array(p, "atom_ids")?)
    }

    pub fn issue_sources(&self, position: usize) -> ResultOf<Value> {
        self.current()?;
        let item = field_array(&self.index["input"], "order")?
            .get(position)
            .ok_or_else(|| integrity("核对项不在本章。"))?;
        let id = item.as_str().ok_or_else(|| integrity("核对项身份缺失。"))?;
        let dest = &self.index["coverage"][id];
        if (dest["destination"] != "pending" && !dest["claim"]["caveat"].is_string())
            || !self.index["input"]["records"][id]["atom"]["content"].is_string()
        {
            return Err(integrity("此项只保留位置，不能显示引文。"));
        }
        self.links(std::slice::from_ref(item))
    }

    fn links(&self, ids: &[Value]) -> ResultOf<Value> {
        let mut items = Vec::new();
        let data = &self.index["input"];
        for id in ids {
            let id = id.as_str().ok_or_else(|| integrity("主张未绑定。"))?;
            let c = &self.index["coverage"][id]["claim"];
            for link in field_array(&data["records"][id]["atom"], "evidence_links")? {
                let ev = &data["evidence"][field_str(link, "evidence_id")?];
                let phrase = c["phrase"].as_str().unwrap_or_else(|| {
                    data["records"][id]["atom"]["content"]
                        .as_str()
                        .unwrap_or("")
                });
                if !ev["quote"].is_string() {
                    return Err(integrity("此项未提供可见引文。"));
                }
                items.push(json!({"phrase":phrase,"role":link["relation"],"evidence":ev,"note":c["explanation"],"caveat":c["caveat"]}));
            }
        }
        if encode(&items)?.len() > 4 * 1024 * 1024 {
            return Err(integrity("段落引文过多，请在独立来源索引查看。"));
        }
        Ok(Value::Array(items))
    }
    pub fn passage(&self, paragraph: usize, ordinal: usize) -> ResultOf<Value> {
        self.lookup(self.sources(paragraph)?, ordinal)
    }
    pub fn issue_passage(&self, position: usize, ordinal: usize) -> ResultOf<Value> {
        self.lookup(self.issue_sources(position)?, ordinal)
    }
    fn lookup(&self, list: Value, ordinal: usize) -> ResultOf<Value> {
        let expected = list
            .get(ordinal)
            .and_then(|item| item.get("evidence"))
            .ok_or_else(|| integrity("引文不属于此段。"))?;
        let id = field_str(expected, "evidence_id")?;
        let loaded = crate::production_compile::evidence(&self.project, &self.summary.run_id, id)?;
        if loaded["evidence"] != *expected || encode(&loaded)?.len() > 8 * 1024 * 1024 {
            return Err(integrity("原文已变化或超出显示范围。"));
        }
        let source = corpus::verify_source(&self.project, field_str(expected, "source_id")?)?;
        if source.content_sha256.as_deref() != expected["source_sha256"].as_str() {
            return Err(integrity("原件版本不一致。"));
        }
        self.check_files()?;
        Ok(loaded)
    }
    fn refreshed(&self) -> ResultOf<Self> {
        let fresh = if let Some((path, _, _)) = &self.entry {
            Self::open(path)?
        } else {
            Self::offline(
                &self.project,
                &self.summary.run_id,
                self.summary.ir_revision,
            )?
        };
        self.current()?;
        if fresh.report != self.report
            || fresh.files != self.files
            || fresh.project_id != self.project_id
        {
            return Err(integrity("阅读计划已改变，未导出。"));
        }
        Ok(fresh)
    }
    pub fn recheck(&self) -> ResultOf<()> {
        self.refreshed().map(|_| ())
    }
    pub fn export(&self, out: &Path, include: bool) -> ResultOf<Value> {
        let fresh = self.refreshed()?;
        let store = required(&self.project)?;
        let _lease = store.lease(&self.summary.run_id)?;
        self.current()?;
        if let Some((_, _, b)) = &self.entry {
            if within(out, &b.work)? {
                return Err(integrity("学习库不能放入写作回执目录。"));
            }
        }
        deliver(
            &self.project,
            &self.summary,
            fresh.files,
            fresh.report,
            out,
            false,
            include,
        )
    }
}
