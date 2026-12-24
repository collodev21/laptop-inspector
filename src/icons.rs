//! Crisp monochrome vector icons drawn directly via egui::Painter.
//! Avoids missing-glyph tofu squares when rendering modern Unicode emojis on Windows.
use eframe::egui::{self, pos2, vec2, Color32, Pos2, Rect, Rounding, Sense, Shape, Stroke, Ui};
use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(dead_code)]
pub enum Icon {
    Overview,
    System,
    Storage,
    Battery,
    Bench,
    Stress,
    Hands,
    Software,
    Report,
    Check,
    Warn,
    Error,
    Info,
    Bolt,
    Fan,
    Cpu,
    Memory,
    Gpu,
    Display,
    Shield,
    Wifi,
    Os,
    Wrench,
    Download,
    Refresh,
    Play,
    Stop,
    Copy,
    Search,
    Activity,
    Study,
    Creative,
    Gaming,
    Folder,
    Bulb,
    Keyboard,
    Mouse,
    Speaker,
    Mic,
    Camera,
    Sliders,
    Sun,
    Moon,
    Sparkle,
}

pub fn draw_inline(ui: &mut Ui, icon: Icon, size: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    paint(ui.painter(), rect, icon, color);
}

pub fn paint(p: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height());
    let u = s / 24.0;
    let sw = (1.8 * u).max(1.2);
    let st = Stroke::new(sw, color);
    let pt = |x: f32, y: f32| pos2(rect.left() + (rect.width() - s) * 0.5 + x * u, rect.top() + (rect.height() - s) * 0.5 + y * u);
    let r = |x0: f32, y0: f32, x1: f32, y1: f32| Rect::from_min_max(pt(x0, y0), pt(x1, y1));

    match icon {
        Icon::Overview => {
            p.rect_stroke(r(3.0, 3.0, 10.5, 10.5), Rounding::same(2.0 * u), st);
            p.rect_stroke(r(13.5, 3.0, 21.0, 8.5), Rounding::same(2.0 * u), st);
            p.rect_stroke(r(13.5, 11.5, 21.0, 21.0), Rounding::same(2.0 * u), st);
            p.rect_stroke(r(3.0, 13.5, 10.5, 21.0), Rounding::same(2.0 * u), st);
        }
        Icon::System | Icon::Display => {
            p.rect_stroke(r(2.5, 4.0, 21.5, 16.5), Rounding::same(2.2 * u), st);
            p.line_segment([pt(8.5, 20.0), pt(15.5, 20.0)], st);
            p.line_segment([pt(12.0, 16.5), pt(12.0, 20.0)], st);
        }
        Icon::Storage => {
            p.rect_stroke(r(3.5, 4.0, 20.5, 20.0), Rounding::same(2.5 * u), st);
            p.line_segment([pt(3.5, 14.5), pt(20.5, 14.5)], st);
            p.circle_filled(pt(16.8, 17.3), 1.3 * u, color);
            p.line_segment([pt(7.0, 17.3), pt(11.5, 17.3)], st);
        }
        Icon::Battery => {
            p.rect_stroke(r(2.5, 6.5, 19.0, 17.5), Rounding::same(2.2 * u), st);
            p.rect_filled(r(20.2, 9.8, 22.0, 14.2), Rounding::same(1.0 * u), color);
            p.rect_filled(r(5.0, 9.0, 13.0, 15.0), Rounding::same(1.2 * u), color);
        }
        Icon::Bench | Icon::Activity => {
            p.line_segment([pt(3.0, 19.5), pt(21.0, 19.5)], st);
            p.add(Shape::line(
                vec![pt(3.5, 14.5), pt(7.5, 14.5), pt(10.0, 7.0), pt(13.5, 16.0), pt(16.5, 10.5), pt(20.5, 10.5)],
                st,
            ));
        }
        Icon::Stress => {
            // Thermometer
            p.rect_stroke(r(9.5, 2.5, 14.5, 14.0), Rounding::same(2.5 * u), st);
            p.circle_stroke(pt(12.0, 17.0), 4.2 * u, st);
            p.circle_filled(pt(12.0, 17.0), 2.1 * u, color);
            p.line_segment([pt(12.0, 8.5), pt(12.0, 15.0)], Stroke::new(sw * 1.15, color));
        }
        Icon::Hands => {
            // Clipboard / checklist
            p.rect_stroke(r(4.5, 5.0, 19.5, 21.0), Rounding::same(2.2 * u), st);
            p.rect_filled(r(8.5, 2.8, 15.5, 6.2), Rounding::same(1.4 * u), color);
            p.add(Shape::line(vec![pt(7.5, 12.0), pt(9.5, 14.0), pt(12.5, 10.5)], st));
            p.line_segment([pt(14.5, 12.0), pt(17.0, 12.0)], st);
            p.line_segment([pt(7.5, 17.0), pt(16.5, 17.0)], st);
        }
        Icon::Software => {
            // Box / package
            p.add(Shape::closed_line(
                vec![pt(12.0, 2.5), pt(20.5, 7.0), pt(20.5, 17.0), pt(12.0, 21.5), pt(3.5, 17.0), pt(3.5, 7.0)],
                st,
            ));
            p.add(Shape::line(vec![pt(3.5, 7.0), pt(12.0, 11.5), pt(20.5, 7.0)], st));
            p.line_segment([pt(12.0, 11.5), pt(12.0, 21.5)], st);
        }
        Icon::Report => {
            p.add(Shape::closed_line(
                vec![pt(5.0, 2.5), pt(14.5, 2.5), pt(19.5, 7.5), pt(19.5, 21.5), pt(5.0, 21.5)],
                st,
            ));
            p.add(Shape::line(vec![pt(14.5, 2.5), pt(14.5, 7.5), pt(19.5, 7.5)], st));
            p.line_segment([pt(8.0, 12.0), pt(16.0, 12.0)], st);
            p.line_segment([pt(8.0, 16.0), pt(14.0, 16.0)], st);
        }
        Icon::Check => {
            p.circle_stroke(c, 9.0 * u, st);
            p.add(Shape::line(vec![pt(7.8, 12.4), pt(10.8, 15.4), pt(16.5, 9.2)], st));
        }
        Icon::Warn => {
            p.add(Shape::closed_line(vec![pt(12.0, 3.0), pt(21.5, 19.8), pt(2.5, 19.8)], st));
            p.line_segment([pt(12.0, 9.5), pt(12.0, 14.5)], st);
            p.circle_filled(pt(12.0, 17.3), 1.15 * u, color);
        }
        Icon::Error => {
            p.circle_stroke(c, 9.0 * u, st);
            p.line_segment([pt(8.5, 8.5), pt(15.5, 15.5)], st);
            p.line_segment([pt(15.5, 8.5), pt(8.5, 15.5)], st);
        }
        Icon::Info => {
            p.circle_stroke(c, 9.0 * u, st);
            p.circle_filled(pt(12.0, 7.8), 1.2 * u, color);
            p.line_segment([pt(12.0, 11.0), pt(12.0, 16.8)], st);
        }
        Icon::Bolt => {
            p.add(Shape::convex_polygon(
                vec![pt(13.5, 2.5), pt(5.0, 13.5), pt(11.3, 13.5), pt(10.2, 21.5), pt(19.0, 10.2), pt(12.7, 10.2)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Fan => {
            p.circle_filled(c, 2.0 * u, color);
            for i in 0..4 {
                let a = (i as f32 * 0.25 + 0.08) * TAU;
                let a2 = a + 0.14 * TAU;
                let r_out = 9.0 * u;
                let pts = vec![
                    c,
                    c + vec2(a.cos(), a.sin()) * (r_out * 0.72),
                    c + vec2(((a + a2) * 0.5).cos(), ((a + a2) * 0.5).sin()) * r_out,
                    c + vec2(a2.cos(), a2.sin()) * (r_out * 0.55),
                ];
                p.add(Shape::convex_polygon(pts, color, Stroke::NONE));
            }
        }
        Icon::Cpu => {
            p.rect_stroke(r(6.5, 6.5, 17.5, 17.5), Rounding::same(2.0 * u), st);
            p.rect_stroke(r(9.8, 9.8, 14.2, 14.2), Rounding::same(1.0 * u), st);
            for d in [9.0_f32, 12.0, 15.0] {
                p.line_segment([pt(d, 3.0), pt(d, 6.5)], st);
                p.line_segment([pt(d, 17.5), pt(d, 21.0)], st);
                p.line_segment([pt(3.0, d), pt(6.5, d)], st);
                p.line_segment([pt(17.5, d), pt(21.0, d)], st);
            }
        }
        Icon::Memory => {
            p.rect_stroke(r(2.5, 7.0, 21.5, 15.5), Rounding::same(1.8 * u), st);
            for x in [6.0_f32, 10.0, 14.0, 18.0] {
                p.rect_filled(r(x - 1.2, 9.3, x + 1.2, 13.0), Rounding::same(0.5 * u), color);
            }
            for x in [5.5_f32, 9.0, 15.0, 18.5] {
                p.line_segment([pt(x, 15.5), pt(x, 18.5)], st);
            }
        }
        Icon::Gpu | Icon::Gaming => {
            p.rect_stroke(r(2.5, 6.5, 21.5, 17.5), Rounding::same(4.5 * u), st);
            p.line_segment([pt(7.5, 10.0), pt(7.5, 14.0)], st);
            p.line_segment([pt(5.5, 12.0), pt(9.5, 12.0)], st);
            p.circle_filled(pt(16.0, 10.7), 1.2 * u, color);
            p.circle_filled(pt(18.0, 13.2), 1.2 * u, color);
        }
        Icon::Shield => {
            p.add(Shape::closed_line(
                vec![pt(12.0, 2.5), pt(20.0, 5.8), pt(19.0, 13.5), pt(12.0, 21.2), pt(5.0, 13.5), pt(4.0, 5.8)],
                st,
            ));
            p.add(Shape::line(vec![pt(8.8, 12.0), pt(11.1, 14.3), pt(15.5, 9.4)], st));
        }
        Icon::Wifi => {
            p.circle_filled(pt(12.0, 18.5), 1.5 * u, color);
            for rad in [5.5_f32, 9.5, 13.5] {
                let n = 16;
                let pts: Vec<Pos2> = (0..=n)
                    .map(|i| {
                        let a = (-135.0 + 90.0 * i as f32 / n as f32).to_radians();
                        pt(12.0, 18.5) + vec2(a.cos(), a.sin()) * (rad * u)
                    })
                    .collect();
                p.add(Shape::line(pts, st));
            }
        }
        Icon::Os => {
            p.rect_stroke(r(3.5, 3.5, 11.0, 11.0), Rounding::same(1.0 * u), st);
            p.rect_stroke(r(13.0, 3.5, 20.5, 11.0), Rounding::same(1.0 * u), st);
            p.rect_stroke(r(3.5, 13.0, 11.0, 20.5), Rounding::same(1.0 * u), st);
            p.rect_stroke(r(13.0, 13.0, 20.5, 20.5), Rounding::same(1.0 * u), st);
        }
        Icon::Wrench | Icon::Sliders => {
            p.line_segment([pt(4.0, 7.0), pt(20.0, 7.0)], st);
            p.line_segment([pt(4.0, 12.0), pt(20.0, 12.0)], st);
            p.line_segment([pt(4.0, 17.0), pt(20.0, 17.0)], st);
            p.circle_filled(pt(9.0, 7.0), 2.3 * u, color);
            p.circle_filled(pt(15.5, 12.0), 2.3 * u, color);
            p.circle_filled(pt(10.5, 17.0), 2.3 * u, color);
        }
        Icon::Download => {
            p.line_segment([pt(12.0, 3.5), pt(12.0, 15.5)], st);
            p.add(Shape::line(vec![pt(7.2, 11.0), pt(12.0, 15.8), pt(16.8, 11.0)], st));
            p.add(Shape::line(vec![pt(4.0, 16.5), pt(4.0, 20.0), pt(20.0, 20.0), pt(20.0, 16.5)], st));
        }
        Icon::Refresh => {
            let n = 18;
            let pts: Vec<Pos2> = (0..=n)
                .map(|i| {
                    let a = (-50.0 + 275.0 * i as f32 / n as f32).to_radians();
                    c + vec2(a.cos(), a.sin()) * (8.0 * u)
                })
                .collect();
            p.add(Shape::line(pts, st));
            p.add(Shape::line(vec![pt(14.5, 3.5), pt(17.8, 7.0), pt(13.8, 8.2)], st));
        }
        Icon::Play => {
            p.add(Shape::convex_polygon(vec![pt(7.0, 4.5), pt(19.5, 12.0), pt(7.0, 19.5)], color, Stroke::NONE));
        }
        Icon::Stop => {
            p.rect_filled(r(5.5, 5.5, 18.5, 18.5), Rounding::same(2.0 * u), color);
        }
        Icon::Copy => {
            p.rect_stroke(r(8.5, 8.5, 19.5, 20.5), Rounding::same(2.0 * u), st);
            p.add(Shape::line(vec![pt(15.5, 8.5), pt(15.5, 4.5), pt(4.5, 4.5), pt(4.5, 16.5), pt(8.5, 16.5)], st));
        }
        Icon::Search => {
            p.circle_stroke(pt(10.5, 10.5), 6.2 * u, st);
            p.line_segment([pt(15.2, 15.2), pt(20.5, 20.5)], st);
        }
        Icon::Study => {
            // Open book
            p.add(Shape::closed_line(vec![pt(3.0, 5.5), pt(12.0, 7.5), pt(12.0, 19.5), pt(3.0, 17.5)], st));
            p.add(Shape::closed_line(vec![pt(21.0, 5.5), pt(12.0, 7.5), pt(12.0, 19.5), pt(21.0, 17.5)], st));
        }
        Icon::Creative => {
            // Film / clapper
            p.rect_stroke(r(3.0, 6.0, 21.0, 19.0), Rounding::same(2.0 * u), st);
            p.line_segment([pt(3.0, 10.5), pt(21.0, 10.5)], st);
            p.line_segment([pt(8.0, 6.0), pt(6.5, 10.5)], st);
            p.line_segment([pt(13.0, 6.0), pt(11.5, 10.5)], st);
            p.line_segment([pt(18.0, 6.0), pt(16.5, 10.5)], st);
        }
        Icon::Folder => {
            p.add(Shape::closed_line(
                vec![pt(3.0, 5.5), pt(9.5, 5.5), pt(11.5, 8.0), pt(21.0, 8.0), pt(21.0, 19.0), pt(3.0, 19.0)],
                st,
            ));
        }
        Icon::Bulb => {
            p.circle_stroke(pt(12.0, 9.8), 5.6 * u, st);
            p.line_segment([pt(9.2, 16.5), pt(14.8, 16.5)], st);
            p.line_segment([pt(10.0, 19.5), pt(14.0, 19.5)], st);
        }
        Icon::Keyboard => {
            p.rect_stroke(r(2.5, 6.0, 21.5, 18.0), Rounding::same(2.0 * u), st);
            for x in [6.0_f32, 9.5, 13.0, 16.5] {
                p.line_segment([pt(x, 10.0), pt(x + 1.5, 10.0)], st);
            }
            p.line_segment([pt(7.5, 14.5), pt(16.5, 14.5)], st);
        }
        Icon::Mouse => {
            p.rect_stroke(r(6.5, 3.0, 17.5, 21.0), Rounding::same(5.5 * u), st);
            p.line_segment([pt(12.0, 6.8), pt(12.0, 11.0)], st);
        }
        Icon::Speaker => {
            p.add(Shape::closed_line(vec![pt(4.0, 9.5), pt(8.5, 9.5), pt(13.5, 5.0), pt(13.5, 19.0), pt(8.5, 14.5), pt(4.0, 14.5)], st));
            p.add(Shape::line(vec![pt(16.5, 9.0), pt(18.0, 12.0), pt(16.5, 15.0)], st));
            p.add(Shape::line(vec![pt(19.0, 6.5), pt(21.2, 12.0), pt(19.0, 17.5)], st));
        }
        Icon::Mic => {
            p.rect_stroke(r(9.0, 3.0, 15.0, 13.5), Rounding::same(3.0 * u), st);
            p.add(Shape::line(vec![pt(6.0, 11.5), pt(6.5, 14.8), pt(9.0, 16.8), pt(15.0, 16.8), pt(17.5, 14.8), pt(18.0, 11.5)], st));
            p.line_segment([pt(12.0, 16.8), pt(12.0, 20.5)], st);
            p.line_segment([pt(8.5, 20.5), pt(15.5, 20.5)], st);
        }
        Icon::Camera => {
            p.rect_stroke(r(2.5, 7.0, 21.5, 19.0), Rounding::same(2.0 * u), st);
            p.add(Shape::line(vec![pt(8.0, 7.0), pt(9.5, 4.5), pt(14.5, 4.5), pt(16.0, 7.0)], st));
            p.circle_stroke(pt(12.0, 13.0), 3.3 * u, st);
        }
        Icon::Sun => {
            p.circle_stroke(c, 4.3 * u, st);
            for i in 0..8 {
                let a = i as f32 * TAU / 8.0;
                p.line_segment([c + vec2(a.cos(), a.sin()) * (6.8 * u), c + vec2(a.cos(), a.sin()) * (9.5 * u)], st);
            }
        }
        Icon::Moon => {
            let n = 22;
            let pts: Vec<Pos2> = (0..=n)
                .map(|i| {
                    let a = (35.0 + 275.0 * i as f32 / n as f32).to_radians();
                    c + vec2(a.cos(), a.sin()) * (8.2 * u)
                })
                .collect();
            p.add(Shape::line(pts, st));
            let inner: Vec<Pos2> = (0..=14)
                .map(|i| {
                    let a = (310.0 - 220.0 * i as f32 / 14.0).to_radians();
                    pt(15.2, 9.2) + vec2(a.cos(), a.sin()) * (6.2 * u)
                })
                .collect();
            p.add(Shape::line(inner, st));
        }
        Icon::Sparkle => {
            // 4-point AI star + small accent star
            p.add(Shape::convex_polygon(
                vec![pt(11.0, 3.0), pt(13.2, 9.8), pt(20.0, 12.0), pt(13.2, 14.2), pt(11.0, 21.0), pt(8.8, 14.2), pt(2.0, 12.0), pt(8.8, 9.8)],
                color,
                Stroke::NONE,
            ));
            p.add(Shape::convex_polygon(
                vec![pt(19.0, 2.5), pt(19.8, 5.2), pt(22.5, 6.0), pt(19.8, 6.8), pt(19.0, 9.5), pt(18.2, 6.8), pt(15.5, 6.0), pt(18.2, 5.2)],
                color,
                Stroke::NONE,
            ));
        }
    }
}
