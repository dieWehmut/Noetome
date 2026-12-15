//! 合成样例：只验证 compare_links 的已声明块保护与改名出链。

use super::*;

const SOURCE: &str = "来源.md";
const TARGET: &str = "目标.md";
const TARGET_TEXT: &str = "甲 ^a\n乙 ^b\n丙 ^a-2\n";
const DECLARED: &str = "[[目标#^a|标题]]";

// compare_links 只读取笔记路径和已声明链接，其余字段只填合法形状。
fn author(declared: &str) -> Author {
    Author {
        policy: POLICY.to_owned(),
        description: "合成块链接回归".to_owned(),
        notes: [SOURCE, TARGET]
            .into_iter()
            .map(|path| Member {
                path: path.to_owned(),
                title: path.trim_end_matches(".md").to_owned(),
                baseline: format!("baseline/{path}"),
                sha256: "0".repeat(64),
                byte_length: 0,
            })
            .collect(),
        resources: Vec::new(),
        links: vec![DeclaredLink {
            from: SOURCE.to_owned(),
            raw: declared.to_owned(),
            resolves_to: TARGET.to_owned(),
        }],
        operations: vec!["edit".to_owned(), "rename".to_owned()],
        limits: Limits {
            max_notes: 8,
            max_resources: 0,
            max_operations_per_plan: 8,
        },
    }
}

fn note_files(source: &str) -> BTreeMap<String, Vec<u8>> {
    [(SOURCE, source), (TARGET, TARGET_TEXT)]
        .into_iter()
        .map(|(path, body)| (path.to_owned(), body.as_bytes().to_vec()))
        .collect()
}

fn landing_state(items: &[(&str, Option<&str>)]) -> BTreeMap<String, Option<Vec<u8>>> {
    items
        .iter()
        .map(|(path, body)| {
            (
                (*path).to_owned(),
                (*body).map(|text| text.as_bytes().to_vec()),
            )
        })
        .collect()
}

fn edit(declared: &str, next: &str) -> Result<(), Refusal> {
    edit_declared(declared, &format!("{declared}\n"), next)
}

fn rename(source: &str, target: &str) -> Result<(), Refusal> {
    let current = note_files(&format!("{DECLARED}\n"));
    let landing = landing_state(&[
        (SOURCE, None),
        (TARGET, None),
        ("新来源.md", Some(source)),
        ("新目标.md", Some(target)),
    ]);
    let operations = [
        Operation::Rename {
            from: SOURCE.to_owned(),
            to: "新来源.md".to_owned(),
        },
        Operation::Rename {
            from: TARGET.to_owned(),
            to: "新目标.md".to_owned(),
        },
    ];
    compare_links(&author(DECLARED), &current, &landing, &operations).map(|_| ())
}

#[test]
fn declared_block_survives_a_new_alias_but_not_other_links() {
    assert!(edit(DECLARED, "[[目标#^a|新标题]]\n").is_ok());
    for body in [
        "[[目标#^b|标题]]\n",
        "[[目标]]\n",
        "[标题](目标.md)\n",
        "[标题](目标.md#^a)\n",
        "[标题](#^a)\n",
    ] {
        assert_eq!(
            edit(DECLARED, body).unwrap_err().code,
            LINK_WOULD_BREAK,
            "{body}"
        );
    }
}

#[test]
fn rename_keeps_the_declared_block_and_rejects_new_dangling_links() {
    assert!(rename("[[新目标#^a|标题]]\n", TARGET_TEXT).is_ok());
    assert_eq!(
        rename("[[新目标#^a|标题]] [[缺页#^x]]\n", TARGET_TEXT)
            .unwrap_err()
            .code,
        LINK_WOULD_BREAK
    );
}

#[test]
fn adjacent_block_ids_are_not_confused() {
    assert_eq!(
        edit(DECLARED, "[[目标#^a-2|标题]]\n").unwrap_err().code,
        LINK_WOULD_BREAK
    );
    assert!(edit("[[目标#^a-2|标题]]", "[[目标#^a-2|新标题]]\n").is_ok());
}

fn edit_declared(raw: &str, body: &str, next: &str) -> Result<(), Refusal> {
    let current = note_files(body);
    let landing = landing_state(&[(SOURCE, Some(next)), (TARGET, Some(TARGET_TEXT))]);
    compare_links(
        &author(raw),
        &current,
        &landing,
        &[Operation::Edit {
            path: SOURCE.to_owned(),
        }],
    )
    .map(|_| ())
}

#[test]
fn ordinary_link_declarations_keep_file_level_protection_with_fragments() {
    for (raw, body, moved) in [
        ("目标.md#^a", "[原文](目标.md#^a)\n", "[原文](目标.md#^b)\n"),
        (
            "目标.md#标题",
            "[原文](目标.md#标题)\n",
            "[原文](目标.md#另一个标题)\n",
        ),
    ] {
        assert_eq!(
            edit_declared(raw, body, "正文\n").unwrap_err().code,
            LINK_WOULD_BREAK,
            "{raw}"
        );
        assert!(edit_declared(raw, body, moved).is_ok(), "{raw}");
    }
}

#[test]
fn declarations_follow_embeds_and_table_aliases() {
    for raw in ["![[目标#^a]]", r"[[目标#^a\|标题]]"] {
        assert_eq!(
            edit(raw, "[[目标#^b|另一段]]\n").unwrap_err().code,
            LINK_WOULD_BREAK,
            "{raw}"
        );
        assert!(edit(raw, "[[目标#^a|另一别名]]\n").is_ok(), "{raw}");
    }
}
