use super::*;

const CHAPTER: &str = "01-章节.md";
const TOPIC: &str = "03-主题.md";
const INDEX: &str = "来源索引.md";
const PAGES: &str = "按页阅读.md";

// 只用人为构造的跳转和短文本，不依赖教材或本地导出。
const CHAPTER_BASE: &str = "# 第一章\n\n[[按页阅读#^read-34|34]]\n";
const CHAPTER_LINKED: &str = "# 第一章\n\n[[按页阅读#^read-34|34]] [[来源索引#^alt-29|查看原解释]]\n\n[[03-主题#^p-29|返回]]\n";
const CHAPTER_WRONG_FILE: &str = "[[来源索引表#^alt-29|查看原解释]]\n";
const TOPIC_TEXT: &str = "# 主题\n\n解释甲。 ^p-29\n";
const TOPIC_BROKEN: &str = "解释甲。 ^p-29\n\n参见 [[旧版主题#^p-1|旧页]]。\n";
const INDEX_TEXT: &str = "原解释甲。 ^alt-29\n\n原解释乙。 ^alt-30\n";
const INDEX_WITHOUT_EXPLANATION: &str = "原解释乙。 ^alt-30\n";
const INDEX_DUPLICATE: &str = "原解释甲。 ^alt-29\n\n原解释乙。 ^alt-29\n";
const INDEX_EDITED: &str = "原解释甲。 ^alt-29\n\n修改乙。 ^alt-30\n";
const PAGES_TEXT: &str = "# 按页阅读\n\n## 页码 ^read-34\n\n第 34 页。\n";
const PAGES_WITHOUT_BLOCK: &str = "# 按页阅读\n\n## 页码\n\n第 34 页。\n";

fn current() -> BTreeMap<String, Vec<u8>> {
    [
        (CHAPTER, CHAPTER_LINKED),
        (TOPIC, TOPIC_TEXT),
        (INDEX, INDEX_TEXT),
        (PAGES, PAGES_TEXT),
    ]
    .into_iter()
    .map(|(path, text)| (path.to_owned(), text.as_bytes().to_vec()))
    .collect()
}

fn apply(
    current: &BTreeMap<String, Vec<u8>>,
    operations: Vec<Operation>,
    files: &[(&str, &str)],
) -> Result<Analysis, Refusal> {
    let notes = current
        .iter()
        .map(|(path, bytes)| Member {
            path: path.clone(),
            title: path.trim_end_matches(".md").to_owned(),
            baseline: format!("baseline/{path}"),
            sha256: crate::text::sha256(bytes),
            byte_length: bytes.len() as u64,
        })
        .collect();
    let author = Author {
        policy: POLICY.to_owned(),
        description: "合成章节链接回归".to_owned(),
        notes,
        resources: Vec::new(),
        links: Vec::new(),
        operations: vec!["edit".to_owned(), "rename".to_owned()],
        limits: Limits {
            max_notes: 4,
            max_resources: 0,
            max_operations_per_plan: 4,
        },
    };
    let candidate = Candidate {
        case_id: "reading-links".to_owned(),
        summary: "合成章节链接更新".to_owned(),
        operations,
        files: files
            .iter()
            .map(|(path, text)| ((*path).to_owned(), text.as_bytes().to_vec()))
            .collect(),
    };
    analyze(&author, &candidate, current, current)
}

fn edit(current: &BTreeMap<String, Vec<u8>>, files: &[(&str, &str)]) -> Result<Analysis, Refusal> {
    apply(
        current,
        files
            .iter()
            .map(|(path, _)| Operation::Edit {
                path: (*path).to_owned(),
            })
            .collect(),
        files,
    )
}

#[test]
fn valid_edit_records_block_links_with_file_only_resolution() {
    let mut current = current();
    current.insert(CHAPTER.to_owned(), CHAPTER_BASE.as_bytes().to_vec());
    let analysis = edit(&current, &[(CHAPTER, CHAPTER_LINKED)]).unwrap();
    assert_eq!(analysis.final_links.len(), 3);
    for (block, target) in [
        ("#^alt-29", "来源索引.md"),
        ("#^p-29", "03-主题.md"),
        ("#^read-34", "按页阅读.md"),
    ] {
        let link = analysis
            .final_links
            .iter()
            .find(|link| link.resolves_to == target)
            .unwrap_or_else(|| panic!("缺少链接 {target}"));
        assert_eq!(link.from, CHAPTER);
        assert!(link.present);
        assert!(link.raw.contains(block), "raw 应保留块编号：{}", link.raw);
    }
    assert!(
        analysis
            .final_links
            .iter()
            .all(|link| !link.resolves_to.contains('#')),
        "resolves_to 只保存文件路径"
    );
    assert!(
        analysis
            .impacts
            .iter()
            .any(|impact| impact.category == IMPACT_LINK && impact.path == CHAPTER)
    );
}

#[test]
fn deleting_the_original_explanation_block_is_refused() {
    let current = current();
    let refusal = edit(&current, &[(INDEX, INDEX_WITHOUT_EXPLANATION)]).unwrap_err();
    assert_eq!(refusal.code, LINK_WOULD_BREAK);
}

#[test]
fn duplicating_the_explanation_block_id_is_refused() {
    let current = current();
    let refusal = edit(&current, &[(INDEX, INDEX_DUPLICATE)]).unwrap_err();
    assert_eq!(refusal.code, LINK_WOULD_BREAK);
}

#[test]
fn linking_to_a_wrong_file_name_is_refused() {
    let current = current();
    let refusal = edit(&current, &[(CHAPTER, CHAPTER_WRONG_FILE)]).unwrap_err();
    assert_eq!(refusal.code, LINK_WOULD_BREAK);
}

#[test]
fn erasing_the_page_block_breaks_the_retained_link() {
    let current = current();
    let refusal = edit(&current, &[(PAGES, PAGES_WITHOUT_BLOCK)]).unwrap_err();
    assert_eq!(refusal.code, LINK_WOULD_BREAK);
}

#[test]
fn unchanged_broken_link_does_not_block_an_unrelated_edit() {
    let mut current = current();
    current.insert(TOPIC.to_owned(), TOPIC_BROKEN.as_bytes().to_vec());
    let analysis = edit(&current, &[(INDEX, INDEX_EDITED)]).unwrap();
    assert_eq!(analysis.entries.len(), 1);
    assert_eq!(analysis.entries[0].path, INDEX);
    let broken: Vec<&ResolvedLink> = analysis
        .final_links
        .iter()
        .filter(|link| !link.present)
        .collect();
    assert_eq!(broken.len(), 1);
    assert_eq!(broken[0].from, TOPIC);
}

#[test]
fn rename_target_in_case_variant_obsidian_directory_is_refused() {
    let current = current();
    let target = "归档/.Obsidian/新主题.md";
    let refusal = apply(
        &current,
        vec![Operation::Rename {
            from: TOPIC.to_owned(),
            to: target.to_owned(),
        }],
        &[(target, TOPIC_TEXT)],
    )
    .unwrap_err();
    assert_eq!(refusal.code, PATH_OUTSIDE);
}

#[test]
fn moving_a_note_changes_the_source_of_its_old_broken_link() {
    let mut current = current();
    current.insert(CHAPTER.to_owned(), CHAPTER_BASE.as_bytes().to_vec());
    current.insert(TOPIC.to_owned(), TOPIC_BROKEN.as_bytes().to_vec());
    let target = "03-主题-新.md";
    let refusal = apply(
        &current,
        vec![Operation::Rename {
            from: TOPIC.to_owned(),
            to: target.to_owned(),
        }],
        &[(target, TOPIC_BROKEN)],
    )
    .unwrap_err();
    assert_eq!(refusal.code, LINK_WOULD_BREAK);

    let edited = format!("{TOPIC_BROKEN}补记。\n");
    let analysis = edit(&current, &[(TOPIC, &edited)]).unwrap();
    assert!(
        analysis
            .final_links
            .iter()
            .any(|link| !link.present && link.from == TOPIC),
        "原处编辑应保留同一旧坏链"
    );
}
