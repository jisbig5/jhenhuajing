# TypeSwap（Rust + eframe 0.37）

TextPro 6.5 的復刻版，全程繁體中文介面，綠色單檔編譯。

> **2026-12-03 精简定案**：字形簿只留三块——繁簡轉換（簡繁頁）、批量替換（替換頁自定義替換表＋部件頁批量部件替換）、字形替換（簡繁頁「字形替換」組與字形替換表視窗）。原開始／異體／整理／視圖四頁、字符面板、查找替換窗、文字整理模組（`textops.rs`）已全砍，不留入口與死碼。

## 目錄

| 檔案／目錄 | 內容 |
| --- | --- |
| `src/app.rs` | 主介面：3 頁選項卡（替換／簡繁／部件）、字形替換表、正文編輯與 Ribbon |
| `src/glyph.rs` | 字形表 654 行／718 字形、檢索（全拼／雙拼／注音／部件） |
| `src/opencc.rs` | 資料仍含 22 個轉換配置；介面只顯示簡繁／臺灣／香港三組 |
| `src/opencc_data/` | OpenCC 詞表與字形資料（全部 `include_str!` 編進二進位） |
| `src/table.rs` | 自訂義替換表解析、編碼偵測（UTF-8／GBK／Big5） |
| `src/engine.rs` | 字面模式最長優先單次掃描、正則模式逐條鏈式應用 |
| `src/dialect.rs` | 微軟雙拼與注音鍵位 |
| `assets/` | 開始按鈕、應用圖標、符號兜底字體子集（21 KB，只收圈字母與括號字母） |
| `校准记录.md` | 一至二十三節：每輪改動的幾何坐標、演算法修正、踩坑與驗收數據 |

## 編譯

```bash
cargo build --release                          # Linux
cargo build --release --target x86_64-pc-windows-gnu   # Windows exe
```

Linux 交叉編譯 Windows 需要 `gcc-mingw-w64-x86-64-posix`；報 `os error 2` 就是缺這個 linker，不是源碼問題。

單測：`cargo test --lib`（精簡後 54 passed，隨文字整理模組一起移除 20 個單測）。

## 狀態目錄

執行時設定寫在 `~/.local/share/typeswap/`（Windows 為 `%APPDATA%\typeswap`）：
`ui.json`（字體／字號；舊檔多出的欄位直接忽略）、`tables.json`（50 個替換槽）、`glyph.json`（字形選擇與已刪的列）、`glyph_profiles.json`（字形方案）。
