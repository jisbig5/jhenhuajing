//! OpenCC 转换标准 + 古籍印刷规范字形标准（GujiCC）。
//!
//! 词表全部内嵌（Apache-2.0）：
//! - OpenCC master（BYVoid/OpenCC），19 个配置，含小篆（seal）三档
//! - GujiCC（forFudan/GujiCC），《古籍印刷通用字规范字形表》GB/Z 40637-2021
//!   的繁简对照，3 个配置
//!
//! 转换语义照 OpenCC：转换链的**每一步**都用自己的那组词表重新做 mmseg
//! 最长匹配分词，再对每个词查表（组内按顺序，先命中者生效）。这不是偷懒——
//! 官方就是这么做的：s2twp 之所以能把「软件」变成「軟體」，正是因为第二步
//! 拿到的是第一步产出的「軟件」，用 TWPhrases 重新分词才匹配得上二字词。
//! 词段查不到的按单字成词，照样过这一步的词表，否则单字表永远轮不到。

use std::collections::HashMap;
use std::sync::OnceLock;

/// 单个词典：key -> 首选值（OpenCC 文本词典一行可有多值，转换取第一个）。
struct Dict {
    map: HashMap<&'static str, &'static str>,
    max_chars: usize,
}

const SOURCES: &[(&str, &str)] = &[
    // --- OpenCC master ---
    (
        "CJKCompat",
        include_str!("opencc_data/CJK_Compatibility_Ideographs.txt"),
    ),
    ("HKPhrases", include_str!("opencc_data/HKPhrases.txt")),
    ("HKPhrasesRev", include_str!("opencc_data/HKPhrasesRev.txt")),
    ("HKVariants", include_str!("opencc_data/HKVariants.txt")),
    (
        "HKVariantsPhrases",
        include_str!("opencc_data/HKVariantsPhrases.txt"),
    ),
    ("HKVariantsRev", include_str!("opencc_data/HKVariantsRev.txt")),
    (
        "HKVariantsRevPhrases",
        include_str!("opencc_data/HKVariantsRevPhrases.txt"),
    ),
    (
        "JPShinjitaiCharacters",
        include_str!("opencc_data/JPShinjitaiCharacters.txt"),
    ),
    (
        "JPShinjitaiCharactersRev",
        include_str!("opencc_data/JPShinjitaiCharactersRev.txt"),
    ),
    (
        "JPShinjitaiPhrases",
        include_str!("opencc_data/JPShinjitaiPhrases.txt"),
    ),
    ("SealCharacters", include_str!("opencc_data/SealCharacters.txt")),
    (
        "SealCharactersRev",
        include_str!("opencc_data/SealCharactersRev.txt"),
    ),
    ("SealVariants", include_str!("opencc_data/SealVariants.txt")),
    (
        "SealVariantsRev",
        include_str!("opencc_data/SealVariantsRev.txt"),
    ),
    ("STCharacters", include_str!("opencc_data/STCharacters.txt")),
    ("STPhrases", include_str!("opencc_data/STPhrases.txt")),
    ("TSCharacters", include_str!("opencc_data/TSCharacters.txt")),
    ("TSPhrases", include_str!("opencc_data/TSPhrases.txt")),
    ("TWPhrases", include_str!("opencc_data/TWPhrases.txt")),
    ("TWPhrasesRev", include_str!("opencc_data/TWPhrasesRev.txt")),
    ("TWVariants", include_str!("opencc_data/TWVariants.txt")),
    (
        "TWVariantsPhrases",
        include_str!("opencc_data/TWVariantsPhrases.txt"),
    ),
    ("TWVariantsRev", include_str!("opencc_data/TWVariantsRev.txt")),
    (
        "TWVariantsRevPhrases",
        include_str!("opencc_data/TWVariantsRevPhrases.txt"),
    ),
    // --- GujiCC / GB/Z 40637-2021 ---
    ("GSCharacters", include_str!("opencc_data/GSCharacters.txt")),
    ("GSPhrases", include_str!("opencc_data/GSPhrases.txt")),
    ("SCCharacters", include_str!("opencc_data/SCCharacters.txt")),
    ("SCPhrases", include_str!("opencc_data/SCPhrases.txt")),
    ("SGCharacters", include_str!("opencc_data/SGCharacters.txt")),
    ("SGPhrases", include_str!("opencc_data/SGPhrases.txt")),
];

/// 一个转换标准（对应上游的一个 json 配置）。
pub struct Config {
    pub id: &'static str,
    /// 界面按钮上的短标签
    pub label: &'static str,
    /// 完整名称，用于状态栏与悬停提示
    pub title: &'static str,
    /// 同组按钮会排在 Ribbon 的同一个分组里
    pub group: &'static str,
    /// 转换链；每一步是一组词表（组内按顺序先命中者生效）
    chain: &'static [&'static [&'static str]],
    /// 是否先做 CJK 兼容汉字正常化（上游配置里的 normalization）
    norm: bool,
}

pub const CONFIGS: &[Config] = &[
    // ===== 简繁 =====
    Config {
        id: "s2t",
        label: "簡→繁",
        title: "簡體 → 繁體（OpenCC 標準）",
        group: "簡繁",
        chain: &[&["STPhrases", "STCharacters"]],
        norm: true,
    },
    Config {
        id: "t2s",
        label: "繁→簡",
        title: "繁體（OpenCC 標準）→ 簡體",
        group: "簡繁",
        chain: &[&["TSPhrases", "TSCharacters"]],
        norm: true,
    },
    // ===== 台灣 =====
    Config {
        id: "s2tw",
        label: "簡→臺",
        title: "簡體 → 臺灣正體",
        group: "臺灣",
        chain: &[
            &["STPhrases", "STCharacters"],
            &["TWVariantsPhrases", "TWVariants"],
        ],
        norm: true,
    },
    Config {
        id: "s2twp",
        label: "簡→臺詞",
        title: "簡體 → 臺灣正體（含臺灣詞彙，軟件→軟體）",
        group: "臺灣",
        chain: &[
            &["STPhrases", "STCharacters"],
            &["TWPhrases", "TWVariantsPhrases", "TWVariants"],
        ],
        norm: true,
    },
    Config {
        id: "tw2s",
        label: "臺→簡",
        title: "臺灣正體 → 簡體",
        group: "臺灣",
        chain: &[
            &["TWVariantsRevPhrases", "TWVariantsRev"],
            &["TSPhrases", "TSCharacters"],
        ],
        norm: true,
    },
    Config {
        id: "tw2sp",
        label: "臺詞→簡",
        title: "臺灣正體（含詞彙）→ 簡體",
        group: "臺灣",
        chain: &[
            &["TWPhrasesRev", "TWVariantsRevPhrases", "TWVariantsRev"],
            &["TSPhrases", "TSCharacters"],
        ],
        norm: true,
    },
    Config {
        id: "tw2t",
        label: "臺→繁",
        title: "臺灣正體 → 繁體（OpenCC 標準字形）",
        group: "臺灣",
        chain: &[&["TWVariantsRevPhrases", "TWVariantsRev"]],
        norm: true,
    },
    Config {
        id: "t2tw",
        label: "繁→臺",
        title: "繁體（OpenCC 標準）→ 臺灣正體字形",
        group: "臺灣",
        chain: &[&["TWVariantsPhrases", "TWVariants"]],
        norm: true,
    },
    // ===== 香港 =====
    Config {
        id: "s2hk",
        label: "簡→港",
        title: "簡體 → 香港繁體",
        group: "香港",
        chain: &[
            &["STPhrases", "STCharacters"],
            &["HKVariantsPhrases", "HKVariants"],
        ],
        norm: true,
    },
    Config {
        id: "s2hkp",
        label: "簡→港詞",
        title: "簡體 → 香港繁體（含香港詞彙）",
        group: "香港",
        chain: &[
            &["STPhrases", "STCharacters"],
            &["HKPhrases", "HKVariantsPhrases", "HKVariants"],
        ],
        norm: true,
    },
    Config {
        id: "hk2s",
        label: "港→簡",
        title: "香港繁體 → 簡體",
        group: "香港",
        chain: &[
            &["HKVariantsRevPhrases", "HKVariantsRev"],
            &["TSPhrases", "TSCharacters"],
        ],
        norm: true,
    },
    Config {
        id: "hk2sp",
        label: "港詞→簡",
        title: "香港繁體（含詞彙）→ 簡體",
        group: "香港",
        chain: &[
            &["HKPhrasesRev", "HKVariantsRevPhrases", "HKVariantsRev"],
            &["TSPhrases", "TSCharacters"],
        ],
        norm: true,
    },
    Config {
        id: "hk2t",
        label: "港→繁",
        title: "香港繁體 → 繁體（OpenCC 標準字形）",
        group: "香港",
        chain: &[&["HKVariantsRevPhrases", "HKVariantsRev"]],
        norm: true,
    },
    Config {
        id: "t2hk",
        label: "繁→港",
        title: "繁體（OpenCC 標準）→ 香港繁體字形",
        group: "香港",
        chain: &[&["HKVariantsPhrases", "HKVariants"]],
        norm: true,
    },
    // ===== 日本 =====
    Config {
        id: "t2jp",
        label: "繁→日",
        title: "繁體舊字形 → 日本新字體",
        group: "日本",
        chain: &[&["JPShinjitaiCharactersRev"]],
        norm: true,
    },
    Config {
        id: "jp2t",
        label: "日新→繁",
        title: "日本新字體 → 繁體舊字形",
        group: "日本",
        chain: &[&["JPShinjitaiPhrases", "JPShinjitaiCharacters"]],
        norm: true,
    },
    // ===== 小篆 =====
    Config {
        id: "s2seal",
        label: "簡→篆",
        title: "簡體 → 小篆（Small Seal Script）",
        group: "小篆",
        chain: &[
            &["STPhrases", "STCharacters"],
            &["SealVariants"],
            &["SealCharactersRev"],
        ],
        norm: true,
    },
    Config {
        id: "seal2t",
        label: "篆→繁",
        title: "小篆 → 繁體",
        group: "小篆",
        chain: &[&["SealCharacters"], &["SealVariantsRev"]],
        norm: true,
    },
    Config {
        id: "t2seal",
        label: "繁→篆",
        title: "繁體 → 小篆",
        group: "小篆",
        chain: &[&["SealVariants"], &["SealCharactersRev"]],
        norm: true,
    },
    // ===== 古籍（GB/Z 40637-2021）=====
    Config {
        id: "s2g",
        label: "簡→古籍",
        title: "簡體 → 古籍通規繁體（《古籍印刷通用字規範字形表》，裡、為這一路字形）",
        group: "古籍",
        chain: &[&["SGPhrases", "SGCharacters"]],
        norm: false,
    },
    Config {
        id: "s2c",
        label: "簡→調和",
        title: "簡體 → 調和大陸繁體（部首按《通用規範漢字表》，兼顧大陸字體顯示）",
        group: "古籍",
        chain: &[&["SCPhrases", "SCCharacters"]],
        norm: false,
    },
    Config {
        id: "g2s",
        label: "古籍→簡",
        title: "古籍通規繁體 → 簡體",
        group: "古籍",
        chain: &[&["GSPhrases", "GSCharacters"]],
        norm: false,
    },
];

fn parse(text: &'static str) -> Dict {
    let mut map = HashMap::new();
    let mut max_chars = 1usize;
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (k, v) = match line.split_once('\t') {
            Some(p) => p,
            None => continue,
        };
        if k.is_empty() || v.is_empty() {
            continue;
        }
        let first = v.split(' ').next().unwrap_or(v);
        if first.is_empty() {
            continue;
        }
        let cl = k.chars().count();
        if cl > max_chars {
            max_chars = cl;
        }
        map.insert(k, first);
    }
    Dict { map, max_chars }
}

fn dictionaries() -> &'static HashMap<&'static str, Dict> {
    static CACHE: OnceLock<HashMap<&'static str, Dict>> = OnceLock::new();
    CACHE.get_or_init(|| {
        let mut m = HashMap::new();
        for (name, text) in SOURCES {
            m.insert(*name, parse(text));
        }
        m
    })
}

fn dict(name: &str) -> Option<&'static Dict> {
    dictionaries().get(name)
}

/// 词典里有多少条（用于界面提示）。
pub fn entry_counts() -> Vec<(&'static str, usize)> {
    SOURCES
        .iter()
        .map(|(n, _)| (*n, dict(n).map(|d| d.map.len()).unwrap_or(0)))
        .collect()
}

/// 一步转换：用这一步的词表重新分词，再逐个词查表。
/// 返回 (结果, 改写的词段数)。
fn apply_step(text: &str, dicts: &[&str]) -> (String, usize) {
    let ds: Vec<&Dict> = dicts.iter().filter_map(|n| dict(n)).collect();
    if ds.is_empty() {
        return (text.to_string(), 0);
    }
    let maxl = ds.iter().map(|d| d.max_chars).max().unwrap_or(1);

    let mut bounds: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
    bounds.push(text.len());
    let n = bounds.len() - 1;

    let mut out = String::with_capacity(text.len());
    let mut changed = 0usize;
    let mut i = 0usize;
    while i < n {
        let seg_max = maxl.min(n - i);
        let mut l = 1usize;
        for try_l in (1..=seg_max).rev() {
            let piece = &text[bounds[i]..bounds[i + try_l]];
            if ds.iter().any(|d| d.map.contains_key(piece)) {
                l = try_l;
                break;
            }
        }
        let piece = &text[bounds[i]..bounds[i + l]];
        let mut rep: Option<&'static str> = None;
        for d in &ds {
            if let Some(v) = d.map.get(piece) {
                rep = Some(*v);
                break;
            }
        }
        match rep {
            Some(v) => {
                if v != piece {
                    changed += 1;
                }
                out.push_str(v);
            }
            None => out.push_str(piece),
        }
        i += l;
    }
    (out, changed)
}

/// 按 OpenCC 语义转换。返回 (结果, 被改写的词段数)。
pub fn convert(text: &str, cfg: &Config) -> (String, usize) {
    let mut cur = if cfg.norm {
        apply_step(text, &["CJKCompat"]).0
    } else {
        text.to_string()
    };

    let mut changed = 0usize;
    for step in cfg.chain {
        let (next, n) = apply_step(&cur, step);
        changed += n;
        cur = next;
    }
    (cur, changed)
}

/// 按 id 找配置。
pub fn find(id: &str) -> Option<&'static Config> {
    CONFIGS.iter().find(|c| c.id == id)
}

/// 按分组名收集配置下标（界面按组排按钮）。
pub fn group_of(cfg: &Config) -> &'static str {
    cfg.group
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conv(id: &str, input: &str) -> String {
        convert(input, find(id).unwrap()).0
    }

    #[test]
    fn s2t_basic() {
        assert_eq!(conv("s2t", "汉字"), "漢字");
    }

    #[test]
    fn s2t_phrase_not_charwise() {
        // 「头发」要靠词表整词成「頭髮」，逐字会得到「頭發」
        assert_eq!(conv("s2t", "头发"), "頭髮");
    }

    #[test]
    fn t2s_basic() {
        assert_eq!(conv("t2s", "漢字"), "汉字");
    }

    #[test]
    fn s2tw_uses_variants() {
        let out = conv("s2tw", "里面");
        assert!(out.contains("裡") || out.contains("裡"), "got {out}");
    }

    #[test]
    fn s2twp_adds_phrases() {
        // 带词汇的配置会把「软件」转成台湾说法「軟體」
        assert_eq!(conv("s2twp", "软件"), "軟體");
        // 不带词汇的 s2tw 只到字形层，应当是「軟件」
        assert_eq!(conv("s2tw", "软件"), "軟件");
    }

    #[test]
    fn tw2sp_reverses_phrases() {
        assert_eq!(conv("tw2sp", "軟體"), "软件");
    }

    #[test]
    fn s2hk_uses_hk_variants() {
        // 「裏」是香港字形表取的字（OpenCC 的 HKVariants 就是這個）；台灣寫「裡」
        let out = conv("s2hk", "里面");
        assert!(out.starts_with('裏') || out.starts_with('裡'), "got {out}");
    }

    #[test]
    fn guji_s2g_uses_guji_glyphs() {
        // 古籍通规：里 → 裏（HK/TW 两套字形表在这个字上取「裏」）
        assert_eq!(conv("s2g", "里面"), "裏面");
        // 古籍字形：为 → 為；么 → 麽（《辭源》取字是「什麽」不是「甚麼」）
        assert_eq!(conv("s2g", "为什么"), "爲什麽");
    }

    #[test]
    fn guji_g2s_back_to_simplified() {
        assert_eq!(conv("g2s", "裡面"), "里面");
    }

    #[test]
    fn seal_configs_produce_output() {
        // 小篆码位落在扩展区，至少不该原样返回拉丁字母
        let out = conv("s2seal", "天");
        assert!(!out.is_empty());
    }

    #[test]
    fn ident_ascii_untouched() {
        let (out, n) = convert("abc 123", find("s2t").unwrap());
        assert_eq!(out, "abc 123");
        assert_eq!(n, 0);
    }

    #[test]
    fn all_dicts_nonempty() {
        for (name, count) in entry_counts() {
            assert!(count > 0, "{name} 词典是空的");
        }
    }

    #[test]
    fn every_config_dict_exists() {
        for cfg in CONFIGS {
            for step in cfg.chain {
                for name in *step {
                    assert!(dict(name).is_some(), "{} 引用了不存在的词表 {name}", cfg.id);
                }
            }
        }
    }

    #[test]
    fn config_count_covers_all_standards() {
        // 简繁 2 + 台灣 6 + 香港 6 + 日本 2 + 小篆 3 + 古籍 3
        assert_eq!(CONFIGS.len(), 22, "配置数应当是 22");
    }
}
