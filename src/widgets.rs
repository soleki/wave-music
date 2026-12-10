use egui::{Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2};

pub fn accent(c: [u8; 3]) -> Color32 { Color32::from_rgb(c[0], c[1], c[2]) }

pub fn draw_play_pause(p: &egui::Painter, rect: Rect, playing: bool, color: Color32) {
    let c = rect.center();
    let s = (rect.width() * 0.34).min(16.0);
    if playing {
        let w = s * 0.32;
        let gap = s * 0.28;
        p.rect_filled(Rect::from_center_size(Pos2::new(c.x - gap, c.y), Vec2::new(w, s * 1.7)), 2.0, color);
        p.rect_filled(Rect::from_center_size(Pos2::new(c.x + gap, c.y), Vec2::new(w, s * 1.7)), 2.0, color);
    } else {
        let pts = vec![
            Pos2::new(c.x - s * 0.7, c.y - s * 0.9),
            Pos2::new(c.x - s * 0.7, c.y + s * 0.9),
            Pos2::new(c.x + s * 0.95, c.y),
        ];
        p.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
    }
}

pub fn draw_skip(p: &egui::Painter, rect: Rect, forward: bool, color: Color32) {
    let c = rect.center();
    let s = (rect.width() * 0.34).min(15.0);
    let dir = if forward { 1.0 } else { -1.0 };
    let pts = vec![
        Pos2::new(c.x - dir * s * 0.8, c.y - s * 0.8),
        Pos2::new(c.x - dir * s * 0.8, c.y + s * 0.8),
        Pos2::new(c.x + dir * s * 0.5, c.y),
    ];
    p.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
    let bx = c.x + dir * s * 0.85;
    p.rect_filled(Rect::from_center_size(Pos2::new(bx, c.y), Vec2::new(s * 0.28, s * 1.7)), 1.5, color);
}

/// A clickable painted icon button: paints `draw` and returns true when clicked.
pub fn icon_click<F: FnMut(&egui::Painter, Rect)>(ui: &mut Ui, size: f32, tooltip: &str, mut draw: F) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(size, size), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, 8.0, Color32::from_white_alpha(18));
    }
    draw(ui.painter(), rect);
    if !tooltip.is_empty() { resp.clone().on_hover_text(tooltip); }
    resp.clicked()
}

pub fn text_icon(ui: &mut Ui, label: &str, tooltip: &str, color: Color32, size: f32) -> bool {
    let mut btn = egui::Button::new(egui::RichText::new(label).color(color).size(size))
        .fill(Color32::TRANSPARENT)
        .stroke(Stroke::NONE);
    btn = btn.rounding(egui::Rounding::same(8.0));
    let r = ui.add(btn);
    if !tooltip.is_empty() { r.clone().on_hover_text(tooltip); }
    r.clicked()
}

pub fn section_title(ui: &mut Ui, title: &str, sub: &str, color: Color32, sub_color: Color32) {
    ui.label(egui::RichText::new(title).color(color).size(24.0).strong());
    if !sub.is_empty() {
        ui.label(egui::RichText::new(sub).color(sub_color).size(13.0));
    }
    ui.add_space(6.0);
}

pub fn chip(ui: &mut Ui, label: &str, selected: bool, accent_c: Color32) -> bool {
    let fill = if selected { accent_c } else { Color32::from_white_alpha(16) };
    let txt = if selected { Color32::BLACK } else { Color32::WHITE };
    ui.add(egui::Button::new(egui::RichText::new(label).color(txt).size(13.0))
        .fill(fill).rounding(egui::Rounding::same(16.0)))
        .on_hover_text(label)
        .clicked()
}

pub fn rounded_art(ui: &mut Ui, tex: &egui::TextureHandle, size: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(size, size), Sense::hover());
    let uv = egui::Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    ui.painter().with_clip_rect(rect).image(tex.id(), rect, uv, Color32::WHITE);
    resp
}

/// Hand-drawn icons (the default egui font lacks many unicode symbols, which render as boxes).
pub fn draw_heart(p: &egui::Painter, rect: Rect, color: Color32, filled: bool) {
    let c = rect.center();
    let s = rect.width() * 0.038;
    let mut pts = Vec::with_capacity(40);
    for i in 0..40 {
        let t = i as f32 / 40.0 * std::f32::consts::TAU;
        let x = 16.0 * t.sin().powi(3);
        let y = 13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos();
        pts.push(Pos2::new(c.x + x * s * 0.62, c.y - y * s * 0.62));
    }
    if filled {
        p.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
    } else {
        let sw = Stroke::new(1.8, color);
        for pair in pts.windows(2) {
            p.line_segment([pair[0], pair[1]], sw);
        }
        p.line_segment([*pts.last().unwrap(), pts[0]], sw);
    }
}

pub fn draw_shuffle(p: &egui::Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let w = rect.width() * 0.36;
    let h = rect.height() * 0.22;
    let sw = Stroke::new(2.0, color);
    // top path: left -> curve down -> right (arrow)
    p.add(egui::Shape::line(vec![
        Pos2::new(c.x - w, c.y - h), Pos2::new(c.x - w * 0.2, c.y - h),
        Pos2::new(c.x + w * 0.3, c.y + h), Pos2::new(c.x + w * 0.75, c.y + h),
    ], sw));
    // bottom path: left -> curve up -> right (arrow)
    p.add(egui::Shape::line(vec![
        Pos2::new(c.x - w, c.y + h), Pos2::new(c.x - w * 0.2, c.y + h),
        Pos2::new(c.x + w * 0.3, c.y - h), Pos2::new(c.x + w * 0.75, c.y - h),
    ], sw));
    for dir in [-1.0f32, 1.0] {
        let tip = Pos2::new(c.x + w * 0.95, c.y + dir * h);
        let a1 = Pos2::new(tip.x - 7.0, tip.y);
        let a2 = Pos2::new(tip.x - 3.0, tip.y - dir * 5.0);
        p.line_segment([a1, tip], sw);
        p.line_segment([a2, tip], sw);
    }
}

pub fn draw_repeat(p: &egui::Painter, rect: Rect, color: Color32, one: bool) {
    let c = rect.center();
    let r = rect.width() * 0.3;
    let start = -0.6f32;
    let end = std::f32::consts::TAU - 0.9;
    let mut pts = Vec::new();
    let steps = 24;
    for i in 0..=steps {
        let a = start + (end - start) * i as f32 / steps as f32;
        pts.push(Pos2::new(c.x + a.cos() * r, c.y + a.sin() * r * 0.82));
    }
    for pair in pts.windows(2) {
        p.line_segment([pair[0], pair[1]], Stroke::new(2.0, color));
    }
    // arrowhead at the end of the arc (top right)
    let tip = *pts.last().unwrap();
    let tangent = egui::Vec2::new(-(end).sin(), (end).cos() * 0.82);
    let base = tip - tangent * 8.0;
    let perp = egui::Vec2::new(-tangent.y, tangent.x);
    p.add(egui::Shape::convex_polygon(
        vec![tip + tangent * 3.0, base + perp * 4.5, base - perp * 4.5],
        color,
        Stroke::NONE,
    ));
    if one {
        p.text(c, egui::Align2::CENTER_CENTER, "1", egui::FontId::proportional(rect.width() * 0.34), color);
    }
}

pub fn draw_refresh(p: &egui::Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let r = rect.width() * 0.30;
    let start = -1.2f32;
    let end = start + std::f32::consts::TAU * 0.82;
    let mut pts = Vec::new();
    for i in 0..=20 {
        let a = start + (end - start) * i as f32 / 20.0;
        pts.push(Pos2::new(c.x + a.cos() * r, c.y + a.sin() * r));
    }
    for pair in pts.windows(2) {
        p.line_segment([pair[0], pair[1]], Stroke::new(2.0, color));
    }
    let tip = *pts.last().unwrap();
    let tangent = egui::Vec2::new(-end.sin(), end.cos());
    let base = tip - tangent * 7.0;
    let perp = egui::Vec2::new(-tangent.y, tangent.x);
    p.add(egui::Shape::convex_polygon(
        vec![tip + tangent * 2.5, base + perp * 4.0, base - perp * 4.0],
        color,
        Stroke::NONE,
    ));
}

pub fn draw_mini(p: &egui::Painter, rect: Rect, color: Color32) {
    // picture-in-picture: outer screen with a small filled inset window
    let outer = Rect::from_center_size(
        rect.center(),
        Vec2::new(rect.width() * 0.78, rect.height() * 0.62),
    );
    p.rect_stroke(outer, 3.0, Stroke::new(2.0, color));
    let inner = Rect::from_min_max(
        Pos2::new(outer.right() - rect.width() * 0.34, outer.bottom() - rect.height() * 0.30),
        Pos2::new(outer.right() - 3.0, outer.bottom() - 3.0),
    );
    p.rect_filled(inner, 2.0, color);
}

pub fn draw_cast(p: &egui::Painter, rect: Rect, color: Color32) {
    let outer = Rect::from_center_size(rect.center(), Vec2::new(rect.width() * 0.8, rect.height() * 0.66));
    p.rect_stroke(outer, 3.0, Stroke::new(2.0, color));
    // radiating quarter arcs in the bottom-left corner (rightward -> upward)
    let origin = Pos2::new(outer.left() + 3.5, outer.bottom() - 3.5);
    for r in [4.5f32, 8.0, 11.5] {
        let mut pts = Vec::new();
        for i in 0..=8 {
            let a = -std::f32::consts::FRAC_PI_2 * (i as f32 / 8.0);
            pts.push(Pos2::new(origin.x + a.cos() * r, origin.y + a.sin() * r));
        }
        for pair in pts.windows(2) {
            p.line_segment([pair[0], pair[1]], Stroke::new(1.8, color));
        }
    }
    p.circle_filled(origin, 1.8, color);
}

pub fn draw_mic(p: &egui::Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    // capsule
    let cap = Rect::from_center_size(
        Pos2::new(c.x, c.y - rect.height() * 0.12),
        Vec2::new(rect.width() * 0.30, rect.height() * 0.52),
    );
    p.rect_filled(cap, rect.width() * 0.15, color);
    // cradle arc under the capsule
    let mut pts = Vec::new();
    for i in 0..=12 {
        let a = std::f32::consts::PI * (i as f32 / 12.0);
        pts.push(Pos2::new(c.x + a.cos() * rect.width() * 0.30, c.y - rect.height() * 0.05 + a.sin() * rect.height() * 0.30));
    }
    for pair in pts.windows(2) {
        p.line_segment([pair[0], pair[1]], Stroke::new(2.0, color));
    }
    p.line_segment([Pos2::new(c.x, c.y + rect.height() * 0.26), Pos2::new(c.x, c.y + rect.height() * 0.38)], Stroke::new(2.0, color));
}

pub fn draw_chevron(p: &egui::Painter, rect: Rect, color: Color32, left: bool, up: bool) {
    let c = rect.center();
    let sw = Stroke::new(2.2, color);
    let (dx, dy) = if up {
        (rect.width() * 0.28, rect.height() * 0.20)
    } else {
        (rect.width() * 0.20, rect.height() * 0.28)
    };
    let (tip, a, b) = if up {
        (Pos2::new(c.x, c.y - dy), Pos2::new(c.x - dx, c.y + dy * 0.7), Pos2::new(c.x + dx, c.y + dy * 0.7))
    } else if left {
        (Pos2::new(c.x - dx, c.y), Pos2::new(c.x + dx * 0.7, c.y - dy), Pos2::new(c.x + dx * 0.7, c.y + dy))
    } else {
        (Pos2::new(c.x + dx, c.y), Pos2::new(c.x - dx * 0.7, c.y - dy), Pos2::new(c.x - dx * 0.7, c.y + dy))
    };
    p.line_segment([a, tip], sw);
    p.line_segment([tip, b], sw);
}

pub fn draw_menu(p: &egui::Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let sw = Stroke::new(2.2, color);
    for dy in [-0.28f32, 0.0, 0.28] {
        let y = c.y + dy * rect.height();
        p.line_segment([
            Pos2::new(c.x - rect.width() * 0.34, y),
            Pos2::new(c.x + rect.width() * 0.34, y),
        ], sw);
    }
}

pub fn draw_headphones(p: &egui::Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let mut pts = Vec::new();
    for i in 0..=14 {
        let a = std::f32::consts::PI * (1.0 - i as f32 / 14.0);
        pts.push(Pos2::new(c.x + a.cos() * rect.width() * 0.34, c.y - rect.height() * 0.05 - a.sin() * rect.height() * 0.34));
    }
    for pair in pts.windows(2) {
        p.line_segment([pair[0], pair[1]], Stroke::new(2.2, color));
    }
    for side in [-1.0f32, 1.0] {
        let ear = Rect::from_center_size(
            Pos2::new(c.x + side * rect.width() * 0.34, c.y + rect.height() * 0.08),
            Vec2::new(rect.width() * 0.20, rect.height() * 0.34),
        );
        p.rect_filled(ear, 4.0, color);
    }
}

pub fn draw_thumb_down(p: &egui::Painter, rect: Rect, color: Color32, filled: bool) {
    // simple thumbs-down silhouette (normalized coords, y down)
    let pts_norm: [(f32, f32); 11] = [
        (0.38, 0.08), (0.56, 0.08), (0.54, 0.34), (0.86, 0.34), (0.88, 0.46),
        (0.80, 0.78), (0.70, 0.86), (0.28, 0.86), (0.20, 0.78), (0.20, 0.42), (0.38, 0.34),
    ];
    let pts: Vec<Pos2> = pts_norm.iter().map(|(x, y)| {
        Pos2::new(rect.left() + x * rect.width(), rect.top() + y * rect.height())
    }).collect();
    if filled {
        p.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
    } else {
        let sw = Stroke::new(1.8, color);
        for pair in pts.windows(2) {
            p.line_segment([pair[0], pair[1]], sw);
        }
        p.line_segment([*pts.last().unwrap(), pts[0]], sw);
    }
    // cuff
    let cuff = Rect::from_min_max(
        Pos2::new(rect.left() + rect.width() * 0.18, rect.top() + rect.height() * 0.40),
        Pos2::new(rect.left() + rect.width() * 0.30, rect.top() + rect.height() * 0.86),
    );
    if filled {
        p.rect_filled(cuff, 2.0, color);
    } else {
        p.rect_stroke(cuff, 2.0, Stroke::new(1.8, color));
    }
}

pub fn draw_queue(p: &egui::Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let sw = Stroke::new(2.0, color);
    for (i, dy) in [-0.32f32, 0.0, 0.32].iter().enumerate() {
        let y = c.y + dy * rect.height();
        let x1 = rect.left() + 5.0;
        let x2 = rect.right() - 5.0;
        if i == 0 {
            // little play triangle for the first line
            let pts = vec![
                Pos2::new(x1, y - 4.0),
                Pos2::new(x1, y + 4.0),
                Pos2::new(x1 + 7.0, y),
            ];
            p.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
            p.line_segment([Pos2::new(x1 + 11.0, y), Pos2::new(x2, y)], sw);
        } else {
            p.line_segment([Pos2::new(x1, y), Pos2::new(x2, y)], sw);
        }
    }
}

pub fn draw_download(p: &egui::Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let sw = Stroke::new(2.0, color);
    p.line_segment([Pos2::new(c.x, c.y - rect.height() * 0.32), Pos2::new(c.x, c.y + rect.height() * 0.18)], sw);
    let tip = Pos2::new(c.x, c.y + rect.height() * 0.30);
    p.line_segment([Pos2::new(c.x - 6.0, c.y + rect.height() * 0.10), tip], sw);
    p.line_segment([Pos2::new(c.x + 6.0, c.y + rect.height() * 0.10), tip], sw);
    let y = rect.bottom() - 5.0;
    p.line_segment([Pos2::new(c.x - rect.width() * 0.32, y), Pos2::new(c.x + rect.width() * 0.32, y)], sw);
}

pub fn draw_speaker(p: &egui::Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let pts = vec![
        Pos2::new(c.x - 8.0, c.y - 3.0),
        Pos2::new(c.x - 4.0, c.y - 3.0),
        Pos2::new(c.x + 3.0, c.y - 8.0),
        Pos2::new(c.x + 3.0, c.y + 8.0),
        Pos2::new(c.x - 4.0, c.y + 3.0),
        Pos2::new(c.x - 8.0, c.y + 3.0),
    ];
    p.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
    for r in [6.0f32, 10.0] {
        let mut arc = Vec::new();
        for i in 0..=8 {
            let a = -0.9 + i as f32 / 8.0 * 1.8;
            arc.push(Pos2::new(c.x + 3.0 + a.sin().abs() * 0.0 + (a.cos() * r) * 0.6 + r * 0.55, c.y + a.sin() * r * 0.85));
        }
        for pair in arc.windows(2) {
            p.line_segment([pair[0], pair[1]], Stroke::new(1.8, color));
        }
    }
}

pub fn draw_dots(p: &egui::Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    for dy in [-0.3f32, 0.0, 0.3] {
        p.circle_filled(Pos2::new(c.x, c.y + dy * rect.height()), 2.4, color);
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum NavIcon { Home, Explore, Search, Library, Stats, Settings, Heart, Music }

pub fn draw_nav_icon(p: &egui::Painter, rect: Rect, icon: NavIcon, color: Color32) {
    let c = rect.center();
    let sw = Stroke::new(2.0, color);
    match icon {
        NavIcon::Home => {
            let pts = vec![
                Pos2::new(c.x - rect.width() * 0.34, c.y),
                Pos2::new(c.x, c.y - rect.height() * 0.38),
                Pos2::new(c.x + rect.width() * 0.34, c.y),
            ];
            for pair in pts.windows(2) { p.line_segment([pair[0], pair[1]], sw); }
            let body = Rect::from_min_max(
                Pos2::new(c.x - rect.width() * 0.24, c.y - rect.height() * 0.06),
                Pos2::new(c.x + rect.width() * 0.24, c.y + rect.height() * 0.36),
            );
            p.rect_stroke(body, 2.0, sw);
        }
        NavIcon::Explore => {
            p.circle_stroke(c, rect.width() * 0.38, sw);
            let needle = vec![
                Pos2::new(c.x + rect.width() * 0.18, c.y - rect.height() * 0.18),
                Pos2::new(c.x - rect.width() * 0.05, c.y + rect.height() * 0.05),
                Pos2::new(c.x - rect.width() * 0.18, c.y + rect.height() * 0.18),
                Pos2::new(c.x + rect.width() * 0.05, c.y - rect.height() * 0.05),
            ];
            for pair in needle.windows(2) {
                p.line_segment([pair[0], pair[1]], sw);
            }
            p.line_segment([*needle.last().unwrap(), needle[0]], sw);
        }
        NavIcon::Search => {
            p.circle_stroke(Pos2::new(c.x - 2.0, c.y - 2.0), rect.width() * 0.26, sw);
            p.line_segment([
                Pos2::new(c.x + rect.width() * 0.08, c.y + rect.height() * 0.08),
                Pos2::new(c.x + rect.width() * 0.34, c.y + rect.height() * 0.34),
            ], Stroke::new(2.4, color));
        }
        NavIcon::Library => {
            for i in 0..3 {
                let y = c.y - rect.height() * 0.24 + i as f32 * rect.height() * 0.24;
                p.circle_filled(Pos2::new(c.x - rect.width() * 0.32, y), 2.6, color);
                p.line_segment([
                    Pos2::new(c.x - rect.width() * 0.14, y),
                    Pos2::new(c.x + rect.width() * 0.36, y),
                ], sw);
            }
        }
        NavIcon::Stats => {
            for (i, hfrac) in [0.4f32, 0.7, 1.0, 0.55].iter().enumerate() {
                let bw = rect.width() * 0.16;
                let x = c.x - rect.width() * 0.38 + i as f32 * rect.width() * 0.24;
                let h = rect.height() * 0.72 * hfrac;
                p.rect_filled(
                    Rect::from_min_max(Pos2::new(x, c.y + rect.height() * 0.36 - h), Pos2::new(x + bw, c.y + rect.height() * 0.36)),
                    2.0,
                    color,
                );
            }
        }
        NavIcon::Settings => {
            p.circle_stroke(c, rect.width() * 0.2, sw);
            p.circle_filled(c, 2.6, color);
            for i in 0..8 {
                let a = i as f32 / 8.0 * std::f32::consts::TAU;
                let inner = Pos2::new(c.x + a.cos() * rect.width() * 0.26, c.y + a.sin() * rect.height() * 0.26);
                let outer = Pos2::new(c.x + a.cos() * rect.width() * 0.38, c.y + a.sin() * rect.height() * 0.38);
                p.line_segment([inner, outer], Stroke::new(2.4, color));
            }
        }
        NavIcon::Heart => draw_heart(p, rect, color, true),
        NavIcon::Music => {
            p.text(c, egui::Align2::CENTER_CENTER, "♪", egui::FontId::proportional(rect.width() * 0.85), color);
        }
    }
}

/// Custom seek bar: thin track, accent fill, thumb appears on hover/drag.
/// Returns true when a drag just ended (caller should apply the seek then).
pub fn seek_bar(ui: &mut Ui, pos: &mut f32, dur: f32, accent_c: Color32) -> bool {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 10.0), Sense::click_and_drag());
    let dur = dur.max(0.001);
    let frac = (*pos / dur).clamp(0.0, 1.0);
    let cy = rect.center().y;
    let half = if resp.hovered() || resp.dragged() { 2.5 } else { 1.5 };
    let track = Rect::from_min_max(Pos2::new(rect.left(), cy - half), Pos2::new(rect.right(), cy + half));
    ui.painter().rect_filled(track, half, Color32::from_white_alpha(30));
    let fill_width = rect.width() * frac;
    if fill_width > 1.0 {
        let fill = Rect::from_min_max(track.min, Pos2::new(rect.left() + fill_width, cy + half));
        ui.painter().rect_filled(fill, half, accent_c);
    }
    let thumb_x = rect.left() + fill_width;
    if resp.hovered() || resp.dragged() {
        ui.painter().circle_filled(Pos2::new(thumb_x, cy), 6.0, accent_c);
        ui.painter().circle_stroke(Pos2::new(thumb_x, cy), 6.0, Stroke::new(1.5, Color32::WHITE));
    }
    if resp.clicked() || resp.dragged() {
        if let Some(ppos) = resp.interact_pointer_pos() {
            let f = ((ppos.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
            *pos = f * dur;
            ui.ctx().request_repaint();
        }
    }
    resp.drag_stopped() || resp.clicked()
}

pub fn lerp_rgb(a: [u8; 3], b: [u8; 3], t: f32) -> Color32 {
    Color32::from_rgb(
        (a[0] as f32 + (b[0] as f32 - a[0] as f32) * t) as u8,
        (a[1] as f32 + (b[1] as f32 - a[1] as f32) * t) as u8,
        (a[2] as f32 + (b[2] as f32 - a[2] as f32) * t) as u8,
    )
}

/// Vertical ambient gradient (top -> mid -> bottom) painted in horizontal bands.
pub fn paint_gradient(p: &egui::Painter, rect: Rect, top: Color32, mid: Color32, bottom: Color32) {
    let bands = 28;
    for i in 0..bands {
        let t = i as f32 / (bands - 1) as f32;
        let col = if t < 0.5 {
            lerp_rgb([top.r(), top.g(), top.b()], [mid.r(), mid.g(), mid.b()], t * 2.0)
        } else {
            lerp_rgb([mid.r(), mid.g(), mid.b()], [bottom.r(), bottom.g(), bottom.b()], (t - 0.5) * 2.0)
        };
        let y0 = rect.top() + rect.height() * (i as f32 / bands as f32);
        let y1 = rect.top() + rect.height() * ((i + 1) as f32 / bands as f32) + 1.0;
        p.rect_filled(Rect::from_min_max(Pos2::new(rect.left(), y0), Pos2::new(rect.right(), y1)), 0.0, col);
    }
}

pub fn paint_gradient_alpha(p: &egui::Painter, rect: Rect, top: Color32, mid: Color32, bottom: Color32, a_top: u8, a_mid: u8, a_bot: u8) {
    let bands = 28;
    for i in 0..bands {
        let t = i as f32 / (bands - 1) as f32;
        let (ca, cb, aa, ab) = if t < 0.5 {
            (top, mid, a_top as f32, a_mid as f32)
        } else {
            (mid, bottom, a_mid as f32, a_bot as f32)
        };
        let lt = if t < 0.5 { t * 2.0 } else { (t - 0.5) * 2.0 };
        let col = Color32::from_rgba_unmultiplied(
            (ca.r() as f32 + (cb.r() as f32 - ca.r() as f32) * lt) as u8,
            (ca.g() as f32 + (cb.g() as f32 - ca.g() as f32) * lt) as u8,
            (ca.b() as f32 + (cb.b() as f32 - ca.b() as f32) * lt) as u8,
            (aa + (ab - aa) * lt) as u8,
        );
        let y0 = rect.top() + rect.height() * (i as f32 / bands as f32);
        let y1 = rect.top() + rect.height() * ((i + 1) as f32 / bands as f32) + 1.0;
        p.rect_filled(Rect::from_min_max(Pos2::new(rect.left(), y0), Pos2::new(rect.right(), y1)), 0.0, col);
    }
}

pub fn progress_bar(ui: &mut Ui, frac: f32, accent_c: Color32, width: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 6.0), Sense::hover());
    ui.painter().rect_filled(rect, 3.0, Color32::from_white_alpha(28));
    let mut filled = rect;
    filled.set_width(rect.width() * frac.clamp(0.0, 1.0));
    if filled.width() > 1.0 {
        ui.painter().rect_filled(filled, 3.0, accent_c);
    }
}
