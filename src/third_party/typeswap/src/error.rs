//! 统一错误类型。

use std::fmt;

#[derive(Debug, Clone)]
pub enum EngineError {
    /// 正则编译失败（原始方言串 + 引擎给的原因）
    Regex { pattern: String, detail: String },
    /// 引用了不存在的替换表
    TableIndex(usize),
    /// 被引用的替换表是空的
    EmptyTable(usize),
    /// \T 嵌套过深（多半是两张表互相引用）
    TooDeep,
    /// 模板语法问题
    Template(String),
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EngineError::Regex { pattern, detail } => {
                write!(f, "正則表達式「{}」無法編譯：{}", pattern, detail)
            }
            EngineError::TableIndex(n) => write!(f, "引用了不存在的替換表：第 {} 張", n),
            EngineError::EmptyTable(n) => write!(f, "第 {} 張替換表是空的", n),
            EngineError::TooDeep => write!(f, "替換表嵌套過深，請檢查是否互相引用"),
            EngineError::Template(s) => write!(f, "替換串語法錯誤：{}", s),
        }
    }
}

impl From<fancy_regex::Error> for EngineError {
    fn from(e: fancy_regex::Error) -> Self {
        EngineError::Template(format!("正則運行出錯：{e}"))
    }
}

impl std::error::Error for EngineError {}
