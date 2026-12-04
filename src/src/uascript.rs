//! v1.200.1 批次 4：`--ui-script=<file>` 取證腳本執行器。
//!
//! 啟動時讀純文本腳本，逐行合成 egui 輸入事件注入 `RawInput`，走真實命中鏈路
//! （點擊經 `Response::clicked()`、鍵盤經 `TextEdit`），不直接調業務函式、不改 cfg 截圖。
//!
//! 指令集：
//! - `move x,y`　移動指標
//! - `down`　按壓主鍵（當前指標）
//! - `up`　鬆開主鍵
//! - `click x,y`　移動→按壓→鬆開（跨幀，走真實點擊）
//! - `drag x,y -> x2,y2`　移動→按壓→拖到→鬆開
//! - `key F4`　按一個鍵（Enter/Escape/Tab/Backspace/Delete/ArrowUp/Down/Left/Right/F1..F12）
//! - `text 中文…`　注入文字輸入
//! - `wait 300`　等待毫秒
//! - `shot name.png`　記一次截影標記（真幀由外層 harness 落盤）
//! - `quit`　結束腳本

use std::path::PathBuf;
use std::io::Write;

#[derive(Clone, Debug)]
enum Atom {
    Move(f32, f32),
    Down,
    Up,
    KeyDown(egui::Key),
    KeyUp(egui::Key),
    Text(String),
    Wait(f64),
    Shot(String),
    Quit,
}

fn log_path() -> PathBuf {
    std::env::temp_dir().join("jhenhuajing").join("uiscript.log")
}

fn parse_key(name: &str) -> Option<egui::Key> {
    Some(match name {
        "Enter" | "Return" => egui::Key::Enter,
        "Escape" | "Esc" => egui::Key::Escape,
        "Tab" => egui::Key::Tab,
        "Backspace" => egui::Key::Backspace,
        "Delete" => egui::Key::Delete,
        "ArrowUp" => egui::Key::ArrowUp,
        "ArrowDown" => egui::Key::ArrowDown,
        "ArrowLeft" => egui::Key::ArrowLeft,
        "ArrowRight" => egui::Key::ArrowRight,
        "Home" => egui::Key::Home,
        "End" => egui::Key::End,
        "F1" => egui::Key::F1,
        "F2" => egui::Key::F2,
        "F3" => egui::Key::F3,
        "F4" => egui::Key::F4,
        "F5" => egui::Key::F5,
        "F6" => egui::Key::F6,
        "F7" => egui::Key::F7,
        "F8" => egui::Key::F8,
        "F9" => egui::Key::F9,
        "F10" => egui::Key::F10,
        "F11" => egui::Key::F11,
        "F12" => egui::Key::F12,
        _ => return None,
    })
}

fn parse_xy(s: &str) -> Option<(f32, f32)> {
    let (a, b) = s.split_once(',')?;
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
}

/// 腳本執行器：每幀由 App update 開頭 `tick` 一次。
pub struct UiScript {
    atoms: Vec<Atom>,
    idx: usize,
    pointer: egui::Pos2,
    wait_until: f64,
    step: u32,
    quit: bool,
    last_shot: Option<String>,
}

impl UiScript {
    /// 讀檔並展開成原子事件；檔案不存在或全空回 `None`。
    pub fn load(path: &std::path::Path) -> Option<Self> {
        let text = std::fs::read_to_string(path).ok()?;
        let mut atoms = Vec::new();
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (head, rest) = line.split_once(' ').unwrap_or((line, ""));
            match head {
                "move" => {
                    if let Some((x, y)) = parse_xy(rest) { atoms.push(Atom::Move(x, y)); }
                }
                "down" => atoms.push(Atom::Down),
                "up" => atoms.push(Atom::Up),
                "click" => {
                    if let Some((x, y)) = parse_xy(rest) {
                        atoms.push(Atom::Move(x, y));
                        atoms.push(Atom::Down);
                        atoms.push(Atom::Up);
                    }
                }
                "drag" => {
                    if let Some((from, to)) = rest.split_once("->") {
                        if let (Some((x, y)), Some((x2, y2))) = (parse_xy(from), parse_xy(to)) {
                            atoms.push(Atom::Move(x, y));
                            atoms.push(Atom::Down);
                            atoms.push(Atom::Move(x2, y2));
                            atoms.push(Atom::Up);
                        }
                    }
                }
                "key" => {
                    if let Some(k) = parse_key(rest.trim()) {
                        atoms.push(Atom::KeyDown(k));
                        atoms.push(Atom::KeyUp(k));
                    }
                }
                "text" => atoms.push(Atom::Text(rest.to_string())),
                "wait" => {
                    if let Ok(ms) = rest.trim().parse::<f64>() {
                        atoms.push(Atom::Wait(ms / 1000.0));
                    }
                }
                "shot" => atoms.push(Atom::Shot(rest.trim().to_string())),
                "quit" => atoms.push(Atom::Quit),
                _ => {}
            }
        }
        if atoms.is_empty() {
            return None;
        }
        let _ = std::fs::create_dir_all(log_path().parent().unwrap());
        Some(Self {
            atoms,
            idx: 0,
            pointer: egui::Pos2::ZERO,
            wait_until: 0.0,
            step: 0,
            quit: false,
            last_shot: None,
        })
    }

    /// 本幀消費一個原子事件；等待期間不推進。回傳是否已結束。
    pub fn tick(&mut self, ctx: &egui::Context, now: f64) -> bool {
        if self.quit || self.idx >= self.atoms.len() {
            return true;
        }
        if now < self.wait_until {
            return false;
        }
        let atom = self.atoms[self.idx].clone();
        self.idx += 1;
        self.step += 1;

        let mods = egui::Modifiers::default();
        match atom {
            Atom::Move(x, y) => {
                self.pointer = egui::pos2(x, y);
                push_event(ctx, egui::Event::PointerMoved(self.pointer));
            }
            Atom::Down => push_event(ctx, egui::Event::PointerButton {
                pos: self.pointer, button: egui::PointerButton::Primary, pressed: true, modifiers: mods,
            }),
            Atom::Up => push_event(ctx, egui::Event::PointerButton {
                pos: self.pointer, button: egui::PointerButton::Primary, pressed: false, modifiers: mods,
            }),
            Atom::KeyDown(k) => push_event(ctx, egui::Event::Key {
                key: k, pressed: true, repeat: false, modifiers: mods, physical_key: Some(k),
            }),
            Atom::KeyUp(k) => push_event(ctx, egui::Event::Key {
                key: k, pressed: false, repeat: false, modifiers: mods, physical_key: Some(k),
            }),
            Atom::Text(ref t) => push_event(ctx, egui::Event::Text(t.clone())),
            Atom::Wait(secs) => self.wait_until = now + secs,
            Atom::Shot(ref name) => self.last_shot = Some(name.clone()),
            Atom::Quit => self.quit = true,
        }

        self.write_log(ctx, &atom);
        ctx.request_repaint();
        self.quit
    }

    fn write_log(&self, ctx: &egui::Context, atom: &Atom) {
        let hover = ctx.input(|i| i.pointer.hover_pos());
        let wants = ctx.wants_pointer_input();
        // 無公開 widget 註冊表，留下 ctx 可得的指標/懸停資訊；點擊無命中不算失敗但必須留痕。
        let line = format!(
            "UISCRIPT step={} atom={:?} pointer=({:.1},{:.1}) hover={:?} wants_pointer={}",
            self.step, atom, self.pointer.x, self.pointer.y,
            hover.map(|p| (p.x.round() as i32, p.y.round() as i32)), wants,
        );
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(log_path()) {
            let _ = writeln!(f, "{}", line);
        }
    }
}

fn push_event(ctx: &egui::Context, ev: egui::Event) {
    ctx.input_mut(|i| i.raw.events.push(ev));
}
