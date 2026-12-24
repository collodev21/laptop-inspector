//! Interactive hands-on tests: keyboard grid (QWERTY / AZERTY), touchpad zone,
//! full-screen display colour test, and stereo Left/Right speaker audio chime.
use crate::util::hidden_cmd;
use crate::widgets::*;
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Key, Rect, Rounding, Sense, Stroke};
use std::collections::HashSet;

#[derive(Default)]
pub struct KbState {
    pub pressed: HashSet<Key>,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub azerty: bool,
}

#[derive(Default)]
pub struct TouchState {
    pub left: bool,
    pub right: bool,
    pub middle: bool,
    pub double: bool,
    pub scroll: bool,
    pub zoom: bool,
    pub moved: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Key(Key),
    Ctrl,
    Shift,
    Alt,
    Na,
}

struct KeyDef {
    label: &'static str,
    k: Kind,
    w: f32,
}

fn kd(label: &'static str, k: Key, w: f32) -> KeyDef {
    KeyDef { label, k: Kind::Key(k), w }
}

fn layout(azerty: bool) -> Vec<Vec<KeyDef>> {
    use Key::*;
    let row2 = if azerty {
        vec![
            kd("Tab", Tab, 1.5), kd("A", Q, 1.0), kd("Z", W, 1.0), kd("E", E, 1.0), kd("R", R, 1.0), kd("T", T, 1.0),
            kd("Y", Y, 1.0), kd("U", U, 1.0), kd("I", I, 1.0), kd("O", O, 1.0), kd("P", P, 1.0),
            kd("^", OpenBracket, 1.0), kd("$", CloseBracket, 1.0), kd("*", Backslash, 1.5),
        ]
    } else {
        vec![
            kd("Tab", Tab, 1.5), kd("Q", Q, 1.0), kd("W", W, 1.0), kd("E", E, 1.0), kd("R", R, 1.0), kd("T", T, 1.0),
            kd("Y", Y, 1.0), kd("U", U, 1.0), kd("I", I, 1.0), kd("O", O, 1.0), kd("P", P, 1.0),
            kd("[", OpenBracket, 1.0), kd("]", CloseBracket, 1.0), kd("\\", Backslash, 1.5),
        ]
    };
    let row3 = if azerty {
        vec![
            KeyDef { label: "Caps", k: Kind::Na, w: 1.8 },
            kd("Q", A, 1.0), kd("S", S, 1.0), kd("D", D, 1.0), kd("F", F, 1.0), kd("G", G, 1.0), kd("H", H, 1.0),
            kd("J", J, 1.0), kd("K", K, 1.0), kd("L", L, 1.0), kd("M", Semicolon, 1.0), kd("%", Quote, 1.0),
            kd("Enter", Enter, 2.2),
        ]
    } else {
        vec![
            KeyDef { label: "Caps", k: Kind::Na, w: 1.8 },
            kd("A", A, 1.0), kd("S", S, 1.0), kd("D", D, 1.0), kd("F", F, 1.0), kd("G", G, 1.0), kd("H", H, 1.0),
            kd("J", J, 1.0), kd("K", K, 1.0), kd("L", L, 1.0), kd(";", Semicolon, 1.0), kd("'", Quote, 1.0),
            kd("Enter", Enter, 2.2),
        ]
    };
    let row4 = if azerty {
        vec![
            KeyDef { label: "Shift", k: Kind::Shift, w: 2.3 },
            kd("W", Z, 1.0), kd("X", X, 1.0), kd("C", C, 1.0), kd("V", V, 1.0), kd("B", B, 1.0), kd("N", N, 1.0),
            kd(",", M, 1.0), kd(";", Comma, 1.0), kd(":", Period, 1.0), kd("!", Slash, 1.0),
            KeyDef { label: "Shift", k: Kind::Shift, w: 2.7 },
        ]
    } else {
        vec![
            KeyDef { label: "Shift", k: Kind::Shift, w: 2.3 },
            kd("Z", Z, 1.0), kd("X", X, 1.0), kd("C", C, 1.0), kd("V", V, 1.0), kd("B", B, 1.0), kd("N", N, 1.0),
            kd("M", M, 1.0), kd(",", Comma, 1.0), kd(".", Period, 1.0), kd("/", Slash, 1.0),
            KeyDef { label: "Shift", k: Kind::Shift, w: 2.7 },
        ]
    };
    vec![
        vec![
            kd("Esc", Escape, 1.3),
            kd("F1", F1, 1.0), kd("F2", F2, 1.0), kd("F3", F3, 1.0), kd("F4", F4, 1.0),
            kd("F5", F5, 1.0), kd("F6", F6, 1.0), kd("F7", F7, 1.0), kd("F8", F8, 1.0),
            kd("F9", F9, 1.0), kd("F10", F10, 1.0), kd("F11", F11, 1.0), kd("F12", F12, 1.0),
            kd("Del", Delete, 1.3),
        ],
        vec![
            kd(if azerty { "²" } else { "`" }, Backtick, 1.0),
            kd("1", Num1, 1.0), kd("2", Num2, 1.0), kd("3", Num3, 1.0), kd("4", Num4, 1.0),
            kd("5", Num5, 1.0), kd("6", Num6, 1.0), kd("7", Num7, 1.0), kd("8", Num8, 1.0), kd("9", Num9, 1.0),
            kd("0", Num0, 1.0), kd("-", Minus, 1.0), kd("=", Equals, 1.0), kd("Backspace", Backspace, 2.0),
        ],
        row2,
        row3,
        row4,
        vec![
            KeyDef { label: "Ctrl", k: Kind::Ctrl, w: 1.4 },
            KeyDef { label: "Fn", k: Kind::Na, w: 1.0 },
            KeyDef { label: "Win", k: Kind::Na, w: 1.0 },
            KeyDef { label: "Alt", k: Kind::Alt, w: 1.4 },
            kd("Space", Space, 6.0),
            KeyDef { label: "Alt", k: Kind::Alt, w: 1.2 },
            KeyDef { label: "Ctrl", k: Kind::Ctrl, w: 1.2 },
            kd("◀", ArrowLeft, 1.0), kd("▲", ArrowUp, 1.0), kd("▼", ArrowDown, 1.0), kd("▶", ArrowRight, 1.0),
        ],
    ]
}

pub fn feed_keyboard(ctx: &egui::Context, st: &mut KbState) {
    ctx.input(|i| {
        for e in &i.events {
            if let egui::Event::Key { key, physical_key, pressed: true, .. } = e {
                if let Some(pk) = physical_key {
                    st.pressed.insert(*pk);
                } else {
                    st.pressed.insert(*key);
                }
            }
        }
        st.ctrl |= i.modifiers.ctrl;
        st.shift |= i.modifiers.shift;
        st.alt |= i.modifiers.alt;
    });
}

pub fn draw_keyboard(ui: &mut egui::Ui, st: &KbState) -> (usize, usize) {
    let rows = layout(st.azerty);
    let unit = ((ui.available_width() - 20.0) / 15.2).clamp(34.0, 58.0);
    let (mut done, mut total) = (0, 0);
    for row in &rows {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
            for k in row {
                let w = k.w * unit + (k.w - 1.0).max(0.0) * 4.0;
                let (rect, _) = ui.allocate_exact_size(vec2(w, unit * 0.82), Sense::hover());
                let (pressed, countable) = match k.k {
                    Kind::Key(key) => (st.pressed.contains(&key), true),
                    Kind::Ctrl => (st.ctrl, true),
                    Kind::Shift => (st.shift, true),
                    Kind::Alt => (st.alt, true),
                    Kind::Na => (false, false),
                };
                if countable {
                    total += 1;
                    if pressed {
                        done += 1;
                    }
                }
                let p = pal();
                let fill = if pressed { p.good } else if countable { p.card2 } else { p.chart_bg };
                let txt = if pressed { Color32::from_rgb(6, 20, 14) } else if countable { p.text } else { p.muted };
                ui.painter().rect(rect, Rounding::same(6.0), fill, Stroke::new(1.0_f32, p.line));
                ui.painter().text(rect.center(), Align2::CENTER_CENTER, k.label, FontId::proportional(12.5), txt);
            }
        });
    }
    (done, total)
}

pub fn draw_touchpad(ui: &mut egui::Ui, st: &mut TouchState) {
    let p = pal();
    let size = vec2(ui.available_width().min(560.0), 220.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
    ui.painter().rect(rect, Rounding::same(14.0), p.chart_bg, Stroke::new(2.0_f32, p.accent));
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        "Use the touchpad here:\nmove · left / right / middle click · double-click · two-finger scroll · pinch-zoom",
        FontId::proportional(14.0),
        p.muted,
    );
    if resp.hovered() {
        ui.input(|i| {
            if i.pointer.delta().length() > 0.5 {
                st.moved = true;
            }
            if i.smooth_scroll_delta.length() > 0.1 {
                st.scroll = true;
            }
            if (i.zoom_delta() - 1.0).abs() > 0.001 {
                st.zoom = true;
            }
            if i.pointer.button_clicked(egui::PointerButton::Middle) {
                st.middle = true;
            }
        });
    }
    if resp.clicked_by(egui::PointerButton::Primary) {
        st.left = true;
    }
    if resp.secondary_clicked() {
        st.right = true;
    }
    if resp.double_clicked() {
        st.double = true;
    }
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        for (name, ok) in [
            ("Move", st.moved),
            ("Left click", st.left),
            ("Right click", st.right),
            ("Middle click", st.middle),
            ("Double click", st.double),
            ("Scroll", st.scroll),
            ("Pinch zoom", st.zoom),
        ] {
            pill(ui, &format!("{} {}", if ok { "✓" } else { "○" }, name), if ok { p.good } else { p.muted });
        }
    });
}

/// Generates and plays a stereo test WAV: Left channel tone -> Right channel tone -> Both chord.
pub fn play_stereo_test(mode: &'static str) {
    std::thread::spawn(move || {
        let sr = 44100u32;
        let secs = if mode == "sweep" { 2.0_f32 } else { 1.8_f32 };
        let frames = (sr as f32 * secs) as usize;
        let data_bytes = (frames * 4) as u32; // 16-bit stereo
        let mut wav = Vec::with_capacity(44 + data_bytes as usize);
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
        wav.extend_from_slice(&2u16.to_le_bytes()); // stereo
        wav.extend_from_slice(&sr.to_le_bytes());
        wav.extend_from_slice(&(sr * 4).to_le_bytes());
        wav.extend_from_slice(&4u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&data_bytes.to_le_bytes());
        let mut phase = 0.0_f64;
        for i in 0..frames {
            let t = i as f32 / sr as f32;
            let (freq, gl, gr) = match mode {
                "left" => (440.0, 1.0, 0.0),
                "right" => (554.37, 0.0, 1.0),
                "sweep" => (120.0 * (40.0_f32).powf(t / secs), 0.85, 0.85),
                _ => {
                    if t < 0.55 {
                        (440.0, 1.0, 0.0)
                    } else if t < 0.65 {
                        (0.0, 0.0, 0.0)
                    } else if t < 1.20 {
                        (554.37, 0.0, 1.0)
                    } else if t < 1.30 {
                        (0.0, 0.0, 0.0)
                    } else {
                        (659.25, 0.75, 0.75)
                    }
                }
            };
            // smooth envelope
            let seg = t % 0.65;
            let env = if mode == "sweep" {
                (t / 0.05).min(1.0).min((secs - t) / 0.08).max(0.0)
            } else {
                (seg / 0.02).min(1.0).min((0.55 - seg).max(0.0) / 0.04).clamp(0.0, 1.0)
            };
            phase += std::f64::consts::TAU * freq as f64 / sr as f64;
            let s = if freq > 0.0 { phase.sin() * 16000.0 * env as f64 } else { 0.0 };
            let l = (s * gl as f64).clamp(-32767.0, 32767.0) as i16;
            let r = (s * gr as f64).clamp(-32767.0, 32767.0) as i16;
            wav.extend_from_slice(&l.to_le_bytes());
            wav.extend_from_slice(&r.to_le_bytes());
        }
        let path = std::env::temp_dir().join(format!("li_audio_{}_{}.wav", mode, std::process::id()));
        if std::fs::write(&path, &wav).is_ok() {
            let escaped = path.display().to_string().replace('\'', "''");
            let _ = hidden_cmd("powershell.exe")
                .args(["-NoProfile", "-NonInteractive", "-Command"])
                .arg(format!("(New-Object System.Media.SoundPlayer '{escaped}').PlaySync()"))
                .output();
            let _ = std::fs::remove_file(&path);
        }
    });
}

pub const DISPLAY_STEPS: usize = 11;

/// Full-screen colour test. Returns false when finished (Esc).
pub fn display_test(ctx: &egui::Context, step: &mut usize, started: std::time::Instant) -> bool {
    let (esc, next, prev) = ctx.input(|i| {
        (
            i.key_pressed(Key::Escape),
            i.key_pressed(Key::Space) || i.key_pressed(Key::ArrowRight) || i.key_pressed(Key::Enter) || i.pointer.primary_clicked(),
            i.key_pressed(Key::ArrowLeft) || i.pointer.secondary_clicked(),
        )
    });
    if esc {
        return false;
    }
    if next {
        *step = (*step + 1) % DISPLAY_STEPS;
    }
    if prev {
        *step = (*step + DISPLAY_STEPS - 1) % DISPLAY_STEPS;
    }
    let names = ["Black", "White", "Red", "Green", "Blue", "Grey 50%", "Cyan", "Magenta", "Yellow", "Gradient", "Pixel lines"];
    let solid = [
        Color32::BLACK,
        Color32::WHITE,
        Color32::from_rgb(255, 0, 0),
        Color32::from_rgb(0, 255, 0),
        Color32::from_rgb(0, 0, 255),
        Color32::from_gray(128),
        Color32::from_rgb(0, 255, 255),
        Color32::from_rgb(255, 0, 255),
        Color32::from_rgb(255, 255, 0),
    ];
    let bg = if *step < solid.len() { solid[*step] } else { Color32::BLACK };
    egui::CentralPanel::default().frame(egui::Frame::none().fill(bg)).show(ctx, |ui| {
        let rect = ui.max_rect();
        let p = ui.painter();
        if *step == 9 {
            let n = 256;
            for i in 0..n {
                let x0 = rect.left() + rect.width() * i as f32 / n as f32;
                let x1 = rect.left() + rect.width() * (i + 1) as f32 / n as f32 + 1.0;
                p.rect_filled(Rect::from_min_max(pos2(x0, rect.top()), pos2(x1, rect.bottom())), 0.0, Color32::from_gray(i as u8));
            }
        } else if *step == 10 {
            let mut y = rect.top();
            let mut white = true;
            while y < rect.bottom() {
                p.rect_filled(Rect::from_min_max(pos2(rect.left(), y), pos2(rect.right(), y + 1.0)), 0.0, if white { Color32::WHITE } else { Color32::BLACK });
                white = !white;
                y += 1.0;
            }
        }
        if started.elapsed().as_secs_f32() < 6.0 {
            let txt = format!("{}  ({}/{})   click / Space = next  ·  right-click / ← = previous  ·  Esc = exit", names[*step], *step + 1, DISPLAY_STEPS);
            let tc = if matches!(*step, 1 | 6 | 8 | 5) { Color32::BLACK } else { Color32::WHITE };
            p.text(pos2(rect.center().x, rect.bottom() - 32.0), Align2::CENTER_CENTER, txt, FontId::proportional(17.0), tc);
        }
    });
    true
}
