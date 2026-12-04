//! TypeSwap —— 自定义替换 / 自定义替换表核心库（Rust 复刻 TextPro 6.5）。
//!
//! 模块分工：
//!   - `table`    替换表模型与行式语法（`源=目标`、`\=`、`\\`、`#`/`%` 注释）
//!   - `dialect`  TextPro 正则方言 → fancy-regex 的翻译（同名不同义的记号必须改写）
//!   - `template` 替换串模板（`\T` 嵌套、`\u`/`\l`/`\U`、`\0`-`\9`、前后删字符）
//!   - `engine`   把表作用到文本（字面模式最长优先单次扫描 / 正则模式链式应用）
//!   - `opencc`   OpenCC 的 22 个转换标准（内嵌官方词表，本地分词 + 转换链）
//!   - `glyph`    内建异体字表清单（字形替换用，勾选即套用）

pub mod app;
pub mod assets;
pub mod dialect;
pub mod engine;
pub mod error;
pub mod glyph;
pub mod opencc;
pub mod table;
pub mod template;

pub use error::EngineError;
pub use table::{ReplaceTable, TableEntry};
