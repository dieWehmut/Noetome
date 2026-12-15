//! 有界 Myers 行差异。保留 CRLF 和尾换行；超出预算时合并显示整个未匹配区间。
use serde::Serialize;

const MAX_EDITS: usize = 256;
const COMPARE_BYTES: usize = 64 * 1024 * 1024;
pub(super) const MAX_LINES: usize = 100_000;

#[derive(Debug, Serialize, PartialEq, Eq)]
pub(super) struct Hunk {
    a_start: usize,
    a_end: usize,
    b_start: usize,
    b_end: usize,
}

pub(super) fn ranges(old: &str, new: &str) -> Vec<Hunk> {
    if old == new {
        return Vec::new();
    }
    let n = old.split_inclusive('\n').count();
    let m = new.split_inclusive('\n').count();
    if n.max(m) > MAX_LINES {
        return vec![Hunk {
            a_start: 0,
            a_end: n,
            b_start: 0,
            b_end: m,
        }];
    }
    let a: Vec<_> = old.split_inclusive('\n').collect();
    let b: Vec<_> = new.split_inclusive('\n').collect();
    let start = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let end = a[start..]
        .iter()
        .rev()
        .zip(b[start..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let (x, y) = (n - end, m - end);
    if x == start || y == start || x.abs_diff(y) > MAX_EDITS {
        return vec![Hunk {
            a_start: start,
            a_end: x,
            b_start: start,
            b_end: y,
        }];
    }
    shortest(&a[start..x], &b[start..y], start).unwrap_or_else(|| {
        vec![Hunk {
            a_start: start,
            a_end: x,
            b_start: start,
            b_end: y,
        }]
    })
}

// 每个对角线最多保留一个最远坐标。只存固定深度的回溯表，不分配行数乘积。
fn shortest(a: &[&str], b: &[&str], offset: usize) -> Option<Vec<Hunk>> {
    let limit = MAX_EDITS.min(a.len() + b.len());
    let center = limit + 1;
    let mut far = vec![0; center * 2 + 1];
    let mut trace = Vec::with_capacity(limit);
    let mut budget = COMPARE_BYTES;
    for d in 0..=limit {
        for k in (center - d..=center + d).step_by(2) {
            let prev = previous(&far, center, d, k);
            let mut x = far[prev] + usize::from(prev < k);
            let mut y = x + center - k;
            while x < a.len() && y < b.len() {
                budget = budget.checked_sub(1 + a[x].len().min(b[y].len()))?;
                if a[x] != b[y] {
                    break;
                }
                x += 1;
                y += 1;
            }
            far[k] = x;
            if x == a.len() && y == b.len() {
                return Some(backtrack(&trace, center, offset, x, y));
            }
        }
        trace.push(far.clone());
    }
    None
}

fn previous(far: &[usize], center: usize, d: usize, k: usize) -> usize {
    if k == center - d || (k != center + d && far[k - 1] < far[k + 1]) {
        k + 1
    } else {
        k - 1
    }
}

fn backtrack(
    trace: &[Vec<usize>],
    center: usize,
    offset: usize,
    mut x: usize,
    mut y: usize,
) -> Vec<Hunk> {
    let mut changes: Vec<Hunk> = Vec::new();
    for (index, far) in trace.iter().enumerate().rev() {
        let prev = previous(far, center, index + 1, center + x - y);
        let px = far[prev];
        let py = px + center - prev;
        let equal = (x - px).min(y - py);
        x -= equal;
        y -= equal;
        if let Some(next) = changes.last_mut()
            && next.a_start == x + offset
            && next.b_start == y + offset
        {
            next.a_start = px + offset;
            next.b_start = py + offset;
        } else {
            changes.push(Hunk {
                a_start: px + offset,
                a_end: x + offset,
                b_start: py + offset,
                b_end: y + offset,
            });
        }
        x = px;
        y = py;
    }
    changes.reverse();
    changes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(old: &str, new: &str) -> usize {
        let a: Vec<_> = old.split_inclusive('\n').collect();
        let b: Vec<_> = new.split_inclusive('\n').collect();
        let mut at = (0, 0);
        let changes = ranges(old, new);
        assert_eq!(changes.is_empty(), old == new);
        for h in &changes {
            assert_eq!(a[at.0..h.a_start], b[at.1..h.b_start]);
            assert_ne!(a[h.a_start..h.a_end], b[h.b_start..h.b_end]);
            at = (h.a_end, h.b_end);
        }
        assert_eq!(a[at.0..], b[at.1..]);
        changes.len()
    }

    #[test]
    fn small_sequences_reconstruct_exactly_both_ways() {
        let mut texts = vec![String::new()];
        for i in 1..=5 {
            for bits in 0..1 << i {
                let text: String = (0..i)
                    .map(|b| {
                        if bits & (1 << b) == 0 {
                            "甲\n"
                        } else {
                            "乙\r\n"
                        }
                    })
                    .collect();
                texts.push(text.trim_end().into());
                texts.push(text);
            }
        }
        for a in &texts {
            for b in &texts {
                check(a, b);
            }
        }
    }
    #[test]
    fn distant_insertions_and_repeated_lines_stay_separate() {
        for repeats in [true, false] {
            let mut old = String::new();
            let mut new = String::new();
            for i in 0..4096 {
                let line = if repeats {
                    "重复\n".into()
                } else {
                    format!("第 {i} 行\n")
                };
                if [42, 2000, 3800].contains(&i) {
                    new.push_str("本行新增\n");
                }
                old.push_str(&line);
                new.push_str(&line);
            }
            assert_eq!(check(&old, &new), 3);
            assert_eq!(check(&new, &old), 3);
        }
    }
    #[test]
    fn newline_only_and_excess_work_never_drop_edits() {
        assert_eq!(check("开头\n末尾", "开头\n末尾\n"), 1);
        assert_eq!(check("甲\r\n乙", "甲\n乙"), 1);
        assert_eq!(check("", "\n"), 1);
        let old = format!("相同\n{}尾\n", "甲\n".repeat(700));
        let new = format!("相同\n{}尾\n", "乙\n".repeat(700));
        assert_eq!(check(&old, &new), 1);
        assert_eq!(ranges(&old, &new)[0].a_start, 1);
        assert_eq!(check(&"\n".repeat(MAX_LINES + 2), "\n"), 1);
    }
}
