//! View ▸ Rulers: a horizontal and a vertical ruler along the pages, in centimetres with
//! millimetre ticks, for measuring where things sit on a page and comparing that from page to
//! page.
//!
//! Everything is measured on the page as it is shown, from its top-left corner, in the page's
//! own points (1/72 inch), so the zoom never changes a reading. The zero can be moved by
//! dragging it out of the corner where the rulers meet; it then sits at the same place on every
//! page. Guides pulled out of a ruler are drawn on every page at the same distance from the
//! page's corner, which is how two pages are compared.
//!
//! The rulers are widgets of their own beside the pages: every drag starts on a ruler, so the
//! page tools never see it.

use std::collections::HashMap;

use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, pos2, vec2};
use pdfcraft_engine::DocId;

use crate::house_ui::Tokens;
use crate::{PdfCraftApp, house_ui as widgets};

/// How thick each ruler is.
const THICK: f32 = crate::canvas::rulers::RULER_THICKNESS;
/// How close to a guide's mark on the ruler a press takes hold of that guide.
const GRAB: f32 = 5.0;
/// The most guides one document keeps (a drag past it changes nothing).
const MAX_GUIDES: usize = 64;
/// Points per centimetre: a point is 1/72 inch, an inch is 2.54 cm.
const PT_PER_CM: f32 = 72.0 / 2.54;

/// A line across every page, at one distance from the page's corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guide {
    /// A vertical line (at a distance from the left edge); else horizontal (from the top edge).
    pub vertical: bool,
    /// The distance from the page's left or top edge, in points.
    pub at: f32,
}

/// One document's zero and guides.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DocRulers {
    /// Where the zero is, in points from the shown page's top-left corner.
    pub origin: [f32; 2],
    pub guides: Vec<Guide>,
}

/// What a drag that began on a ruler is doing.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Drag {
    /// The zero, out of the corner.
    Origin,
    /// A new guide out of a ruler: vertical out of the left one, horizontal out of the top one.
    New { vertical: bool },
    /// An existing guide, by its mark on the ruler.
    Move(usize),
}

/// The rulers' state: whether they show, and each open document's zero and guides.
#[derive(Default)]
pub struct Rulers {
    /// View ▸ Rulers.
    pub on: bool,
    /// The "How to use the rulers" window is open.
    pub help: bool,
    /// The help was shown once already (it opens by itself the first time the rulers do).
    pub help_seen: bool,
    docs: HashMap<DocId, DocRulers>,
    drag: Option<Drag>,
}

impl Rulers {
    /// The zero and guides of `doc` (the defaults when it has none yet).
    pub fn of(&self, doc: DocId) -> DocRulers {
        self.docs.get(&doc).cloned().unwrap_or_default()
    }

    fn of_mut(&mut self, doc: DocId) -> &mut DocRulers {
        self.docs.entry(doc).or_default()
    }

    /// Put the zero of `doc` at `x`, `y` centimetres from the shown page's top-left corner.
    /// Refused unless both are finite and within 5 metres of the corner.
    pub fn set_zero_cm(&mut self, doc: DocId, x: f32, y: f32) -> Result<(), String> {
        let ok = |v: f32| v.is_finite() && v.abs() <= 500.0;
        if !(ok(x) && ok(y)) {
            return Err("the zero must be two distances in centimetres, each within 500 of the page's corner".into());
        }
        self.of_mut(doc).origin = [x * PT_PER_CM, y * PT_PER_CM];
        Ok(())
    }

    /// Add a guide to `doc` at `at` centimetres from the zero: vertical, or horizontal.
    pub fn add_guide_cm(&mut self, doc: DocId, vertical: bool, at: f32) -> Result<(), String> {
        if !at.is_finite() || at.abs() > 500.0 {
            return Err("a guide's distance must be in centimetres, within 500 of the zero".into());
        }
        let own = self.of_mut(doc);
        if own.guides.len() >= MAX_GUIDES {
            return Err(format!("a document keeps at most {MAX_GUIDES} guides: remove some first"));
        }
        let zero = if vertical { own.origin[0] } else { own.origin[1] };
        own.guides.push(Guide { vertical, at: zero + at * PT_PER_CM });
        Ok(())
    }

    /// Remove every guide of `doc`.
    pub fn clear_guides(&mut self, doc: DocId) {
        self.of_mut(doc).guides.clear();
    }

    /// Forget documents that are no longer open.
    pub fn keep_only(&mut self, open: &[DocId]) {
        self.docs.retain(|id, _| open.contains(id));
    }
}

/// Centimetres for a length in points.
pub fn cm(points: f32) -> f32 {
    points / PT_PER_CM
}

/// The ticks for a ruler drawn at `px_per_cm`: the millimetres between two ticks (1, 5 or 10)
/// and the centimetres between two numbers, so that ticks stay at least 4 px apart and numbers
/// about 30 px.
pub fn tick_steps(px_per_cm: f32) -> (u32, u32) {
    let px_per_cm = if px_per_cm.is_finite() { px_per_cm.max(0.01) } else { 0.01 };
    let minor = [1u32, 5, 10].into_iter().find(|mm| px_per_cm * (*mm as f32) / 10.0 >= 4.0).unwrap_or(10);
    let label = [1u32, 2, 5, 10, 20, 50, 100].into_iter().find(|n| px_per_cm * (*n as f32) >= 30.0).unwrap_or(100);
    (minor, label)
}

/// `value` centimetres as text with two decimals (a tenth of a millimetre), with the decimal
/// comma where the interface language writes one.
pub fn cm_text(value: f32, comma: bool) -> String {
    // -0,00 reads as a mistake.
    let value = if value.abs() < 0.005 || !value.is_finite() { 0.0 } else { value };
    let text = format!("{value:.2}");
    if comma { text.replace('.', ",") } else { text }
}

/// Whether the interface language writes decimals with a comma.
fn decimal_comma() -> bool {
    let code = crate::i18n::current().code().to_ascii_lowercase();
    !["en", "ja", "ko", "zh", "th", "hi"].iter().any(|p| code.starts_with(p))
}

/// `points` from the zero, rounded to whole millimetres when `snap` is on.
fn snapped(points: f32, snap: bool) -> f32 {
    if snap { (points / PT_PER_CM * 10.0).round() / 10.0 * PT_PER_CM } else { points }
}

/// Whether the rulers show for the document in view `index`: on, with pages shown as pages (not
/// the Organize grid, not full screen).
pub(crate) fn shown(app: &PdfCraftApp, index: usize) -> bool {
    app.house.rulers.on && !app.full_screen() && app.views.get(index).is_some_and(|v| !v.organize)
}

/// What is left of `full` for the pages once the rulers have their strips.
/// The room the top ruler takes above the active document's pages (none while the rulers are hidden).
pub(crate) fn top_inset(app: &PdfCraftApp) -> f32 {
    if app.active.is_some_and(|i| shown(app, i)) { THICK } else { 0.0 }
}

/// How far the floating toolbar stands aside for the left ruler: by the ruler's width whenever the rulers are on,
/// with or without a document, so the saved arrangement and the saved choice always agree.
pub(crate) fn side_shift(app: &PdfCraftApp) -> f32 {
    if app.house.rulers.on { THICK } else { 0.0 }
}

pub(crate) fn body(full: Rect) -> Rect {
    Rect::from_min_max(pos2((full.min.x + THICK).min(full.max.x), (full.min.y + THICK).min(full.max.y)), full.max)
}

impl PdfCraftApp {
    /// View ▸ Rulers: show or hide them. The first time they show, so does how to use them.
    pub fn toggle_rulers(&mut self) {
        self.house.rulers.on = !self.house.rulers.on;
        self.house.rulers.drag = None;
        if self.house.rulers.on && !self.house.rulers.help_seen {
            self.house.rulers.help = true;
            self.house.rulers.help_seen = true;
        }
    }

    /// View ▸ How to use the rulers: the explanation, with the rulers on.
    pub fn show_rulers_help(&mut self) {
        self.house.rulers.on = true;
        self.house.rulers.help = true;
        self.house.rulers.help_seen = true;
    }
}

/// The page a point is measured on: the one it is over, else the nearest one shown.
fn page_at(pages: &[(usize, Rect, f32)], p: Pos2) -> Option<(usize, Rect, f32)> {
    pages
        .iter()
        .find(|(_, r, _)| r.contains(p))
        .or_else(|| pages.iter().min_by(|a, b| a.1.distance_sq_to_pos(p).total_cmp(&b.1.distance_sq_to_pos(p))))
        .copied()
}

/// One frame of the rulers: where everything is, and what the theme and language give.
struct Frame<'a> {
    t: &'a Tokens,
    /// The pages on screen: (page, its rectangle, screen pixels per point).
    pages: &'a [(usize, Rect, f32)],
    /// The page the rulers are numbered for.
    reference: Option<(usize, Rect, f32)>,
    full: Rect,
    body: Rect,
    top: Rect,
    left: Rect,
    /// The pointer, while it is over the pages' area.
    over_pages: Option<Pos2>,
    /// The pointer, wherever it is.
    pointer: Option<Pos2>,
    /// Where the button went down: a drag is only noticed some pixels later, and by then the
    /// pointer has left the small mark it pressed.
    press: Option<Pos2>,
    shift: bool,
    comma: bool,
    /// The colour of guides and of what is being pulled.
    line: Color32,
}

/// The three places a hand can land.
struct Hands {
    corner: egui::Response,
    top: egui::Response,
    left: egui::Response,
}

/// Draw the rulers around `full` (the pages are already drawn in [`body`] of it) and act on
/// what is done to them.
pub(crate) fn show(app: &mut PdfCraftApp, index: usize, ui: &mut egui::Ui, full: Rect) {
    let Some(view) = app.views.get(index) else { return };
    let t = Tokens::get(ui.ctx());
    let doc = view.id;
    let pages: Vec<(usize, Rect, f32)> = view
        .page_xforms()
        .into_iter()
        .map(|(p, xf)| (p, xf.rect, xf.zoom()))
        .filter(|(_, r, z)| r.is_positive() && z.is_finite() && *z > 0.0)
        .collect();
    let current = view.current();
    let body = body(full);
    let pointer = ui.ctx().pointer_latest_pos();
    let over_pages = pointer.filter(|p| body.contains(*p));
    // Numbered for the page under the pointer, else the current one, else any.
    let reference = over_pages
        .and_then(|p| pages.iter().find(|(_, r, _)| r.contains(p)).copied())
        .or_else(|| pages.iter().find(|(p, _, _)| *p == current).copied())
        .or_else(|| pages.first().copied());
    let frame = Frame {
        t: &t,
        pages: &pages,
        reference,
        full,
        body,
        top: Rect::from_min_max(pos2(body.min.x, full.min.y), pos2(full.max.x, body.min.y)),
        left: Rect::from_min_max(pos2(full.min.x, body.min.y), pos2(body.min.x, full.max.y)),
        over_pages,
        pointer,
        press: ui.input(|i| i.pointer.press_origin()),
        shift: ui.input(|i| i.modifiers.shift),
        comma: decimal_comma(),
        line: Color32::from_rgba_unmultiplied(t.accent.r(), t.accent.g(), t.accent.b(), 200),
    };
    // Hands on the rulers first, so this frame draws what they did.
    let id = ui.scope_id().with(("rulers", doc.0));
    let hands = Hands {
        corner: ui.interact(Rect::from_min_max(full.min, body.min), id.with("corner"), Sense::click_and_drag()),
        top: ui.interact(frame.top, id.with("top"), Sense::click_and_drag()),
        left: ui.interact(frame.left, id.with("left"), Sense::click_and_drag()),
    };
    take_hold(&mut app.house.rulers, doc, &frame, &hands);
    let_go(&mut app.house.rulers, doc, &frame, &hands);
    menus(app, doc, &hands);
    let state = app.house.rulers.of(doc);
    let drag = app.house.rulers.drag;

    let painter = ui.painter_at(full);
    painter.rect_filled(frame.top, 0.0, t.chrome);
    painter.rect_filled(frame.left, 0.0, t.chrome);
    if let Some(reference) = frame.reference {
        let body_painter = ui.painter_at(body);
        paint_ticks(&painter, &frame, reference, &state);
        paint_guides(&painter, &body_painter, &frame, reference, &state);
        paint_pointer(&painter, &body_painter, &frame, &state, drag);
        // The zero itself, when it is not at the corner: a small cross on the reference page.
        let (_, r, z) = reference;
        let zero = pos2(r.min.x + state.origin[0] * z, r.min.y + state.origin[1] * z);
        if state.origin != [0.0, 0.0] && body.contains(zero) {
            body_painter.hline(egui::Rangef::new(zero.x - 7.0, zero.x + 7.0), zero.y, Stroke::new(1.5, t.accent));
            body_painter.vline(zero.x, egui::Rangef::new(zero.y - 7.0, zero.y + 7.0), Stroke::new(1.5, t.accent));
        }
    }
    painter.hline(full.x_range(), body.min.y, Stroke::new(1.0, t.divider));
    painter.vline(body.min.x, full.y_range(), Stroke::new(1.0, t.divider));
    paint_corner(&painter, &frame, &hands.corner, state.origin != [0.0, 0.0], drag == Some(Drag::Origin));
    hands.corner.on_hover_text(tl!("Drag onto the page to set the zero there. Double-click to put it back at the page's corner."));
    hands.top.on_hover_text(tl!("Drag down onto the page for a horizontal guide. Right-click for more."));
    hands.left.on_hover_text(tl!("Drag right onto the page for a vertical guide. Right-click for more."));
    // How to use them, always one click away at the end of the top ruler.
    let help_at = Rect::from_min_size(pos2(frame.top.max.x - THICK - 14.0, frame.top.min.y), vec2(THICK, THICK));
    painter.rect_filled(help_at.expand2(vec2(3.0, 0.0)).intersect(frame.top), 0.0, t.chrome);
    let mut help_ui = ui.new_child(egui::UiBuilder::new().max_rect(help_at).id_salt(("rulers-help", doc.0)));
    if widgets::icon_button(&mut help_ui, "circle-help", app.house.rulers.help, tl!("How to use the rulers")).clicked() {
        app.house.rulers.help = !app.house.rulers.help;
    }
    if drag.is_some() {
        ui.ctx().request_repaint();
    }
}

/// A press that starts a drag: the corner pulls the zero; a guide's mark on a ruler moves that
/// guide; anywhere else on a ruler pulls a new guide.
fn take_hold(rulers: &mut Rulers, doc: DocId, frame: &Frame<'_>, hands: &Hands) {
    let primary = |r: &egui::Response| r.drag_started_by(egui::PointerButton::Primary);
    if primary(&hands.corner) {
        rulers.drag = Some(Drag::Origin);
    }
    if hands.corner.double_clicked() {
        rulers.of_mut(doc).origin = [0.0, 0.0];
        rulers.drag = None;
    }
    let Some((_, r, z)) = frame.reference else { return };
    let state = rulers.of(doc);
    let mark = |vertical: bool, press: Pos2| {
        state.guides.iter().position(|g| {
            let at = if vertical { r.min.x + g.at * z } else { r.min.y + g.at * z };
            g.vertical == vertical && (if vertical { press.x } else { press.y } - at).abs() <= GRAB
        })
    };
    if primary(&hands.top) {
        let held = frame.press.and_then(|p| mark(true, p));
        rulers.drag = Some(held.map_or(Drag::New { vertical: false }, Drag::Move));
    }
    if primary(&hands.left) {
        let held = frame.press.and_then(|p| mark(false, p));
        rulers.drag = Some(held.map_or(Drag::New { vertical: true }, Drag::Move));
    }
}

/// Where a guide being moved by its mark would land, in points from the page's edge along its
/// own direction: under the pointer while that is over the pages, or along the guide's own
/// ruler (sliding the mark along the ruler moves the guide, as on the page). `None` anywhere
/// else, which is where a guide is let go to remove it.
fn slid(frame: &Frame<'_>, vertical: bool) -> Option<f32> {
    let p = frame.pointer?;
    let own_ruler = if vertical { frame.top } else { frame.left };
    let (_, r, z) = if frame.body.contains(p) {
        page_at(frame.pages, p)?
    } else if own_ruler.contains(p) {
        frame.reference?
    } else {
        return None;
    };
    Some(if vertical { (p.x - r.min.x) / z } else { (p.y - r.min.y) / z })
}

/// The end of a drag. Let go over the pages, it takes effect there; a guide being moved also
/// lands when let go along its own ruler. Let go anywhere else, a new guide or a new zero is
/// given up, and a guide that was being moved is put away.
fn let_go(rulers: &mut Rulers, doc: DocId, frame: &Frame<'_>, hands: &Hands) {
    if !(hands.corner.drag_stopped() || hands.top.drag_stopped() || hands.left.drag_stopped()) {
        return;
    }
    let Some(drag) = rulers.drag.take() else { return };
    let landed = frame.over_pages.and_then(|p| page_at(frame.pages, p).map(|(_, r, z)| ((p.x - r.min.x) / z, (p.y - r.min.y) / z)));
    let own = rulers.of_mut(doc);
    let origin = own.origin;
    // Along one axis: the distance from the page's edge, landing on a whole millimetre from
    // the zero when Shift is held.
    let place = |vertical: bool, (x, y): (f32, f32)| {
        let zero = if vertical { origin[0] } else { origin[1] };
        zero + snapped(if vertical { x } else { y } - zero, frame.shift)
    };
    match (drag, landed) {
        (Drag::Origin, Some((x, y))) => own.origin = [snapped(x, frame.shift), snapped(y, frame.shift)],
        (Drag::New { vertical }, Some(at)) if own.guides.len() < MAX_GUIDES => own.guides.push(Guide { vertical, at: place(vertical, at) }),
        (Drag::Move(i), _) => {
            let Some(vertical) = own.guides.get(i).map(|g| g.vertical) else { return };
            match slid(frame, vertical) {
                Some(at) => {
                    if let Some(g) = own.guides.get_mut(i) {
                        g.at = place(vertical, (at, at));
                    }
                }
                None => {
                    own.guides.remove(i);
                }
            }
        }
        _ => {}
    }
}

/// The right-click menu of the rulers and their corner.
fn menus(app: &mut PdfCraftApp, doc: DocId, hands: &Hands) {
    let mut chosen = None;
    for resp in [&hands.corner, &hands.top, &hands.left] {
        resp.context_menu(|ui| {
            ui.set_min_width(260.0);
            for (action, label) in [
                (MenuAction::ResetZero, tl!("Put the zero back at the page's top-left corner")),
                (MenuAction::ClearGuides, tl!("Remove all guides")),
                (MenuAction::Help, tl!("How to use the rulers")),
                (MenuAction::Hide, tl!("Hide the rulers")),
            ] {
                if ui.button(label).clicked() {
                    chosen = Some(action);
                    ui.close();
                }
            }
        });
    }
    match chosen {
        Some(MenuAction::ResetZero) => app.house.rulers.of_mut(doc).origin = [0.0, 0.0],
        Some(MenuAction::ClearGuides) => app.house.rulers.of_mut(doc).guides.clear(),
        Some(MenuAction::Help) => app.house.rulers.help = true,
        Some(MenuAction::Hide) => app.house.rulers.on = false,
        None => {}
    }
}

/// The ticks and numbers of both rulers, counted from the zero on the reference page.
fn paint_ticks(painter: &egui::Painter, frame: &Frame<'_>, (_, r, z): (usize, Rect, f32), state: &DocRulers) {
    let t = frame.t;
    let font = FontId::proportional(9.5);
    let px_per_cm = z * PT_PER_CM;
    let (minor, every) = tick_steps(px_per_cm);
    let step = px_per_cm * minor as f32 / 10.0;
    // The page's own stretch of each ruler is lighter, so its edges read at a glance.
    painter.with_clip_rect(frame.top).rect_filled(Rect::from_x_y_ranges(r.x_range(), frame.top.y_range()), 0.0, t.card);
    painter.with_clip_rect(frame.left).rect_filled(Rect::from_x_y_ranges(frame.left.x_range(), r.y_range()), 0.0, t.card);
    for horizontal in [true, false] {
        let (strip, from, to, zero) = if horizontal {
            (frame.top, frame.top.min.x, frame.top.max.x, r.min.x + state.origin[0] * z)
        } else {
            (frame.left, frame.left.min.y, frame.left.max.y, r.min.y + state.origin[1] * z)
        };
        let clipped = painter.with_clip_rect(strip);
        // Ticks on either side of the zero; capped, so a wild zoom draws no more.
        let first = ((from - zero) / step).ceil().clamp(-20_000.0, 20_000.0) as i64;
        let last = ((to - zero) / step).floor().clamp(-20_000.0, 20_000.0) as i64;
        for k in first..=last {
            let mm = k.saturating_mul(i64::from(minor));
            let at = zero + k as f32 * step;
            let (len, colour) = match (mm % 10 == 0, mm % 5 == 0) {
                (true, _) => (10.0, t.text_muted),
                (false, true) => (6.0, t.text_faint),
                (false, false) => (3.5, t.text_faint),
            };
            let numbered = mm % (10 * i64::from(every)) == 0;
            let number = (mm / 10).to_string();
            if horizontal {
                clipped.vline(at, egui::Rangef::new(strip.max.y - len, strip.max.y), Stroke::new(1.0, colour));
                if numbered {
                    clipped.text(pos2(at + 2.5, strip.min.y + 1.0), Align2::LEFT_TOP, number, font.clone(), t.text_muted);
                }
            } else {
                clipped.hline(egui::Rangef::new(strip.max.x - len, strip.max.x), at, Stroke::new(1.0, colour));
                if numbered {
                    clipped.text(pos2(strip.min.x + 2.0, at + 1.5), Align2::LEFT_TOP, number, font.clone(), t.text_muted);
                }
            }
        }
    }
}

/// The guides: across every page shown, at the same place on each, with their reading; their
/// marks on the rulers; and the distance between neighbours of one direction.
fn paint_guides(painter: &egui::Painter, body_painter: &egui::Painter, frame: &Frame<'_>, (_, r, z): (usize, Rect, f32), state: &DocRulers) {
    let t = frame.t;
    for g in &state.guides {
        let reading = cm_text(cm(g.at - if g.vertical { state.origin[0] } else { state.origin[1] }), frame.comma);
        for (_, pr, pz) in frame.pages {
            if g.vertical {
                let x = pr.min.x + g.at * pz;
                body_painter.vline(x, pr.y_range(), Stroke::new(1.0, frame.line));
                tag(body_painter, t, pos2(x + 3.0, pr.min.y + 3.0), Align2::LEFT_TOP, &reading);
            } else {
                let y = pr.min.y + g.at * pz;
                body_painter.hline(pr.x_range(), y, Stroke::new(1.0, frame.line));
                tag(body_painter, t, pos2(pr.min.x + 3.0, y - 3.0), Align2::LEFT_BOTTOM, &reading);
            }
        }
        // Its mark on the ruler, which is what moves it.
        let (strip, mark) = if g.vertical {
            let at = r.min.x + g.at * z;
            (frame.top, vec![pos2(at - 4.0, frame.top.max.y - 7.0), pos2(at + 4.0, frame.top.max.y - 7.0), pos2(at, frame.top.max.y)])
        } else {
            let at = r.min.y + g.at * z;
            (frame.left, vec![pos2(frame.left.max.x - 7.0, at - 4.0), pos2(frame.left.max.x - 7.0, at + 4.0), pos2(frame.left.max.x, at)])
        };
        painter.with_clip_rect(strip).add(egui::Shape::convex_polygon(mark, t.accent, Stroke::NONE));
    }
    for vertical in [true, false] {
        let mut ats: Vec<f32> = state.guides.iter().filter(|g| g.vertical == vertical).map(|g| g.at).collect();
        ats.sort_by(f32::total_cmp);
        for pair in ats.windows(2) {
            let [a, b] = pair else { continue };
            let text = format!("{} {} cm", if vertical { "↔" } else { "↕" }, cm_text(cm(b - a), frame.comma));
            let mid = (a + b) / 2.0 * z;
            let at = if vertical { pos2(r.min.x + mid, r.min.y + 22.0) } else { pos2(r.min.x + 60.0, r.min.y + mid) };
            tag(body_painter, t, at, Align2::CENTER_CENTER, &text);
        }
    }
}

/// Where the pointer is: a mark on each ruler, the reading on the page it is over, and the
/// line of what is being pulled, which follows it until it is let go.
fn paint_pointer(painter: &egui::Painter, body_painter: &egui::Painter, frame: &Frame<'_>, state: &DocRulers, drag: Option<Drag>) {
    // A guide being slid along its own ruler: its line follows there too.
    if frame.over_pages.is_none()
        && let Some(Drag::Move(i)) = drag
        && let Some(g) = state.guides.get(i)
        && let (Some(p), Some(_)) = (frame.pointer, slid(frame, g.vertical))
    {
        if g.vertical {
            body_painter.vline(p.x, frame.body.y_range(), Stroke::new(1.0, frame.line));
        } else {
            body_painter.hline(frame.body.x_range(), p.y, Stroke::new(1.0, frame.line));
        }
    }
    let Some(p) = frame.over_pages else { return };
    let t = frame.t;
    painter.with_clip_rect(frame.top).vline(p.x, frame.top.y_range(), Stroke::new(1.0, t.accent));
    painter.with_clip_rect(frame.left).hline(frame.left.x_range(), p.y, Stroke::new(1.0, t.accent));
    if let Some((_, pr, pz)) = page_at(frame.pages, p) {
        let snap = frame.shift && drag.is_some();
        let x = snapped((p.x - pr.min.x) / pz - state.origin[0], snap);
        let y = snapped((p.y - pr.min.y) / pz - state.origin[1], snap);
        let text = format!("X {} cm    Y {} cm", cm_text(cm(x), frame.comma), cm_text(cm(y), frame.comma));
        tag(body_painter, t, frame.body.min + vec2(8.0, 8.0), Align2::LEFT_TOP, &text);
    }
    let (down, across) = match drag {
        Some(Drag::Origin) => (true, true),
        Some(Drag::New { vertical }) => (vertical, !vertical),
        Some(Drag::Move(i)) => state.guides.get(i).map_or((false, false), |g| (g.vertical, !g.vertical)),
        None => (false, false),
    };
    if down {
        body_painter.vline(p.x, frame.body.y_range(), Stroke::new(1.0, frame.line));
    }
    if across {
        body_painter.hline(frame.body.x_range(), p.y, Stroke::new(1.0, frame.line));
    }
}

/// The corner where the rulers meet: a cross, which is where the zero is pulled from. It takes
/// the accent colour while the zero is somewhere other than the page's corner.
fn paint_corner(painter: &egui::Painter, frame: &Frame<'_>, corner: &egui::Response, moved: bool, pulling: bool) {
    let t = frame.t;
    let rect = Rect::from_min_max(frame.full.min, frame.body.min);
    painter.rect_filled(rect, 0.0, if corner.hovered() || pulling { t.hover } else { t.chrome });
    let c = rect.center();
    let cross = Stroke::new(1.2, if moved { t.accent } else { t.text_muted });
    painter.hline(egui::Rangef::new(c.x - 6.0, c.x + 6.0), c.y, cross);
    painter.vline(c.x, egui::Rangef::new(c.y - 6.0, c.y + 6.0), cross);
    corner.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tl!("Ruler zero")));
}

#[derive(Clone, Copy)]
enum MenuAction {
    ResetZero,
    ClearGuides,
    Help,
    Hide,
}

/// A small reading on the page: text on a plate, so it reads over any page.
fn tag(painter: &egui::Painter, t: &Tokens, at: Pos2, anchor: Align2, text: &str) {
    let galley = painter.layout_no_wrap(text.to_owned(), FontId::proportional(11.0), t.text);
    let rect = anchor.anchor_size(at, galley.size()).expand2(vec2(4.0, 2.0));
    painter.rect_filled(rect, 3.0, Color32::from_rgba_unmultiplied(t.card.r(), t.card.g(), t.card.b(), 235));
    painter.rect_stroke(rect, 3.0, Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
    painter.galley(rect.min + vec2(4.0, 2.0), galley, t.text);
}

/// The "How to use the rulers" window, while it is open.
pub(crate) fn help_window(app: &mut PdfCraftApp, ctx: &egui::Context) {
    if !app.house.rulers.help {
        return;
    }
    let mut open = true;
    let mut close = false;
    let frame = crate::house_ui::window_frame(ctx);
    egui::Window::new(tl!("How to use the rulers")).title_bar(false).frame(frame).resizable(false).default_width(430.0).show(ctx, |ui| {
        ui.set_max_width(430.0);
        if crate::house_ui::window_header(ui, tl!("How to use the rulers")) {
            open = false;
        }
        let steps: [(&str, &str); 6] = [
            (tl!("Reading a position"), tl!("Move the pointer over a page: the X and Y at the top left of the pages say how far it is from the zero, in centimetres. The numbers on the rulers are centimetres; the small ticks are millimetres.")),
            (tl!("The zero"), tl!("It starts at the top-left corner of each page. To measure from somewhere else, drag the cross in the corner where the rulers meet onto the page and let go at the new zero. Double-click that cross to put the zero back.")),
            (tl!("Guides"), tl!("Drag from the top ruler down onto the page for a horizontal line, or from the left ruler for a vertical one. Each guide shows its distance from the zero, and two guides show the distance between them.")),
            (tl!("Comparing pages"), tl!("A guide is drawn on every page at the same distance from the page's corner. Set one on a margin or an element, then go to another page: what lines up there is at the same measure.")),
            (tl!("Moving and removing"), tl!("Drag a guide's small triangle along the ruler, or onto the page, to move it. To remove it, let it go on the corner where the rulers meet. Right-click a ruler to remove all guides or put the zero back.")),
            (tl!("Whole millimetres"), tl!("Hold Shift while letting go and the zero or the guide lands on a whole millimetre. Zoom in for a finer aim: the zoom never changes a measure.")),
        ];
        for (title, text) in steps {
            ui.label(egui::RichText::new(title).strong());
            ui.label(text);
            ui.add_space(6.0);
        }
        ui.label(egui::RichText::new(tl!("Rulers are turned on and off in View ▸ Rulers (Ctrl+R).")).small());
        ui.add_space(6.0);
        if widgets::pill_button(ui, tl!("Got it"), true).clicked() {
            close = true;
        }
    });
    if !open || close {
        app.house.rulers.help = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_is_a_seventy_second_of_an_inch() {
        // An A4 page is 595.276 × 841.89 points: 21 × 29.7 cm.
        assert!((cm(595.276) - 21.0).abs() < 0.001);
        assert!((cm(841.89) - 29.7).abs() < 0.001);
        assert_eq!(cm_text(cm(72.0), true), "2,54");
        assert_eq!(cm_text(cm(72.0), false), "2.54");
        assert_eq!(cm_text(-0.001, true), "0,00", "no negative zero");
        assert_eq!(cm_text(f32::NAN, true), "0,00");
    }

    #[test]
    fn ticks_thin_out_as_the_page_gets_smaller_and_never_crowd() {
        let mut last = (1, 1);
        for px_per_cm in [400.0, 80.0, 40.0, 39.0, 12.0, 6.0, 1.0, 0.0, f32::NAN] {
            let (minor, every) = tick_steps(px_per_cm);
            assert!(minor >= last.0 && every >= last.1, "coarser as the scale drops: {px_per_cm}");
            last = (minor, every);
        }
        // Millimetres show from 4 px each; numbers on every centimetre from 30 px each.
        assert_eq!(tick_steps(40.0), (1, 1));
        assert_eq!(tick_steps(39.0).0, 5);
    }

    #[test]
    fn shift_lands_on_whole_millimetres() {
        let landed = snapped(100.0, true);
        let mm = cm(landed) * 10.0;
        assert!((mm - mm.round()).abs() < 1e-3, "{mm} mm");
        assert!((landed - 100.0).abs() <= PT_PER_CM / 20.0 + 1e-3, "the nearest one");
        assert_eq!(snapped(100.0, false), 100.0);
    }

    #[test]
    fn a_point_between_pages_is_measured_on_the_nearest_one() {
        let pages =
            [(0, Rect::from_min_max(pos2(0.0, 0.0), pos2(100.0, 100.0)), 1.0), (1, Rect::from_min_max(pos2(0.0, 120.0), pos2(100.0, 220.0)), 1.0)];
        assert_eq!(page_at(&pages, pos2(50.0, 50.0)).map(|p| p.0), Some(0));
        assert_eq!(page_at(&pages, pos2(50.0, 116.0)).map(|p| p.0), Some(1));
        assert_eq!(page_at(&[], pos2(0.0, 0.0)), None);
    }
}
