//! 旧计划可能已写入部分文件，无法从当前字节还原原先的入链和出链。
//! 这时只有完整绑定的笔记与资源才能覆盖所有可能的直接依赖。

use super::{BTreeSet, PlanPayload, ProjectError, VaultStore, integrity, stale};

pub(super) const DIRECT: &str = "direct-v1";

/// 在 approve 与 publish 落盘前调用；只读计划与作者声明，不访问文件系统或账本。
pub(super) fn require_link_scope(
    store: &VaultStore,
    payload: &PlanPayload,
) -> Result<(), ProjectError> {
    match payload.link_scope.as_deref() {
        Some(DIRECT) => Ok(()),
        Some(other) => Err(integrity(format!(
            "无法识别计划的链接范围标记 {other:?}，已保留现场。"
        ))),
        None => {
            let bound: BTreeSet<&str> = payload
                .stamps
                .iter()
                .map(|slot| slot.path.as_str())
                .collect();
            let missing = store
                .author
                .managed()
                .into_iter()
                .filter(|path| !bound.contains(path.as_str()))
                .count();
            if missing == 0 {
                return Ok(());
            }
            Err(stale(format!(
                "旧计划有 {missing} 个托管文件未绑定，无法确认原链接依赖。若尚未发布，请重新生成计划并审核。若发布中断，请保留现场与原批准，不要另开计划。"
            )))
        }
    }
}
