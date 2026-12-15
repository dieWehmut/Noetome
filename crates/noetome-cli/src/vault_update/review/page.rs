//! 固定模板与不可信文本分离。输出大小包括转义、差异区间和所有静态资源。
use super::{Preview, ProjectError, integrity, too_large};
use std::io::{self, Write};

const MAX_PAGE: usize = 48 * 1024 * 1024;
const TEMPLATE: &str = include_str!("index.html");
const STYLE: &str = include_str!("review.css");
const SCRIPT: &str = concat!(
    include_str!("review.js"),
    "\n",
    include_str!("choices.js"),
    "\n",
    include_str!("lines.js")
);

struct Page(Vec<u8>);

impl Page {
    fn append(&mut self, bytes: &[u8]) -> io::Result<()> {
        if bytes.len() > MAX_PAGE - self.0.len() {
            return Err(io::Error::other("preview size"));
        }
        self.0.extend_from_slice(bytes);
        Ok(())
    }
}

/// 不允许数据中的标签、注释或实体改变 HTML 解析状态。JSON 解析后文本逐字恢复。
impl Write for Page {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let mut from = 0;
        for (at, byte) in bytes.iter().enumerate() {
            let safe = match byte {
                b'<' => br"\u003c",
                b'>' => br"\u003e",
                b'&' => br"\u0026",
                _ => continue,
            };
            self.append(&bytes[from..at])?;
            self.append(safe)?;
            from = at + 1;
        }
        self.append(&bytes[from..])?;
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub(super) fn render(data: &Preview<'_>) -> Result<Vec<u8>, ProjectError> {
    // 只替换编译时常量。序列化后的任何字段都不再经过模板。
    let nonce = uuid::Uuid::new_v4().simple().to_string();
    let template = TEMPLATE
        .replace("__NONCE__", &nonce)
        .replace("/*__STYLE__*/", STYLE)
        .replace("/*__SCRIPT__*/", SCRIPT);
    let (start, end) = template
        .split_once("__REVIEW_DATA__")
        .ok_or_else(|| integrity("缺少对照数据位置。"))?;
    let mut page = Page(Vec::new());
    page.append(start.as_bytes()).map_err(|_| too_large())?;
    serde_json::to_writer(&mut page, data).map_err(|_| too_large())?;
    page.append(end.as_bytes()).map_err(|_| too_large())?;
    Ok(page.0)
}
