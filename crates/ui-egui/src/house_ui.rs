//! What this build's own screens draw with: the theme's colours under the names those screens
//! use, and the few controls they share, made from the interface library's components. Kept in
//! one place so the screens stay small and a change of library touches this file alone.

use craft::theme::variant::Variant;
use craft::ui::buttons::{Button, IconButton};
use craft::ui::choice::{Checkbox, Radio, RadioGroup};
use craft::ui::contract::{Bind, Props as _, Show as _, ShowContainer as _};
use craft::ui::runtime::env::Env;
use egui::{Color32, FontId, Response};

/// The theme's colours, as this build's screens name them.
#[derive(Clone, Copy)]
pub struct Tokens {
    pub chrome: Color32,
    pub panel: Color32,
    pub card: Color32,
    pub border: Color32,
    pub divider: Color32,
    pub text: Color32,
    pub text_muted: Color32,
    pub text_faint: Color32,
    pub hover: Color32,
    pub pressed: Color32,
    pub selected: Color32,
    pub accent: Color32,
    pub accent_text: Color32,
    pub accent_soft: Color32,
    pub field: Color32,
    /// What says something is wrong.
    pub warn: Color32,
}

fn colour(c: craft::theme::Rgba) -> Color32 {
    let [r, g, b, a] = c.0;
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

impl Tokens {
    /// The colours in force for the whole window.
    pub fn get(ctx: &egui::Context) -> Self {
        Self::from_env(&Env::of_root(ctx))
    }

    /// The colours in force where `ui` draws.
    pub fn of(ui: &egui::Ui) -> Self {
        Self::from_env(&Env::of(ui))
    }

    fn from_env(env: &Env) -> Self {
        let c = &env.tokens.color;
        Self {
            chrome: colour(c.surface.chrome),
            panel: colour(c.surface.panel),
            card: colour(c.surface.raised),
            border: colour(c.line.border),
            divider: colour(c.line.divider),
            text: colour(c.text.normal),
            text_muted: colour(c.text.muted),
            text_faint: colour(c.text.faint),
            hover: colour(c.state.hover),
            pressed: colour(c.state.pressed),
            selected: colour(c.state.selected),
            accent: colour(c.accent.solid),
            accent_text: colour(c.text.on_accent),
            accent_soft: colour(c.accent.soft),
            field: colour(c.surface.sunken),
            warn: Color32::from_rgb(0xC6, 0x28, 0x28),
        }
    }
}

/// The interface font at `size`, for a heading.
pub fn semibold(size: f32) -> FontId {
    FontId::proportional(size)
}

/// The interface font at `size`.
pub fn medium(size: f32) -> FontId {
    FontId::proportional(size)
}

/// A push button; `primary` is the one a dialog is for.
pub fn button(ui: &mut egui::Ui, label: &str, primary: bool) -> Response {
    let b = Button::new(label.to_owned());
    if primary { b.variant(Variant::PRIMARY).show(ui).response } else { b.show(ui).response }
}

/// A push button that can be greyed out.
pub fn button_enabled(ui: &mut egui::Ui, label: &str, primary: bool, enabled: bool) -> Response {
    let b = Button::new(label.to_owned()).enabled(enabled);
    if primary { b.variant(Variant::PRIMARY).show(ui).response } else { b.show(ui).response }
}

/// A small button that is an icon alone; `tip` names it.
pub fn icon_button(ui: &mut egui::Ui, icon: &'static str, selected: bool, tip: &str) -> Response {
    IconButton::new(craft::behavior::IconId::new(icon)).label(tip.to_owned()).selected(selected).show(ui).response
}

/// A check box. Returns whether this pass changed it.
pub fn checkbox(ui: &mut egui::Ui, value: &mut bool, label: &str) -> bool {
    let before = *value;
    Checkbox::new(Bind::bound(value)).label(label.to_owned()).show(ui);
    *value != before
}

/// A check box that can be greyed out. Returns whether this pass changed it.
pub fn checkbox_enabled(ui: &mut egui::Ui, value: &mut bool, label: &str, enabled: bool) -> bool {
    let before = *value;
    Checkbox::new(Bind::bound(value)).label(label.to_owned()).enabled(enabled).show(ui);
    *value != before
}

/// One choice of several, each `(value, label, enabled)`, under the group's name. Returns
/// whether this pass changed the choice.
pub fn radios<T: Copy + PartialEq + std::fmt::Debug + Send + Sync + 'static>(
    ui: &mut egui::Ui,
    group: &str,
    value: &mut T,
    choices: &[(T, &str, bool)],
) -> bool {
    let before = *value;
    RadioGroup::new(group.to_owned(), Bind::bound(value)).show(ui, |ui, _| {
        for (choice, label, enabled) in choices {
            Radio::new(*choice).label((*label).to_owned()).enabled(*enabled).show(ui);
        }
    });
    *value != before
}

/// A one-line text box `width` points wide, with `hint` shown while it is empty.
pub fn line(ui: &mut egui::Ui, value: &mut String, hint: &str, width: f32) -> Response {
    ui.add(egui::TextEdit::singleline(value).hint_text(hint.to_owned()).desired_width(width))
}

/// Secondary text.
pub fn muted(ui: &mut egui::Ui, text: &str) -> Response {
    let t = Tokens::of(ui);
    ui.label(egui::RichText::new(text).color(t.text_muted))
}

/// A hint or caption.
pub fn faint(ui: &mut egui::Ui, text: &str) -> Response {
    let t = Tokens::of(ui);
    ui.label(egui::RichText::new(text).small().color(t.text_faint))
}

/// Text that says something is wrong.
pub fn warning(ui: &mut egui::Ui, text: &str) -> Response {
    let t = Tokens::of(ui);
    ui.label(egui::RichText::new(text).color(t.warn))
}

/// A swatch that opens a colour picker for an sRGB colour (0..=1 each). The colour is written to
/// the PDF as DeviceRGB, so it is edited as sRGB, not as linear light.
pub fn color_button(ui: &mut egui::Ui, c: &mut [f64; 3]) -> Response {
    let to8 = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    let mut srgb = Color32::from_rgb(to8(c[0]), to8(c[1]), to8(c[2]));
    let r = egui::color_picker::color_edit_button_srgba(ui, &mut srgb, egui::color_picker::Alpha::Opaque);
    if r.changed() {
        *c = [srgb.r(), srgb.g(), srgb.b()].map(|v| f64::from(v) / 255.0);
    }
    r
}

/// [`button`] under the name this build's screens call it by.
pub fn pill_button(ui: &mut egui::Ui, label: &str, primary: bool) -> Response {
    button(ui, label, primary)
}

/// One choice of several: selecting it sets `current` to `value`.
pub fn radio_value<T: Copy + PartialEq + std::fmt::Debug + Send + Sync + 'static>(ui: &mut egui::Ui, current: &mut T, value: T, label: &str) {
    RadioGroup::new(label.to_owned(), Bind::bound(current)).show(ui, |ui, _| {
        Radio::new(value).label(label.to_owned()).show(ui);
    });
}

/// A one-line text box over `value`, to finish with the usual builder calls and `ui.add`.
pub fn text_line(value: &mut String) -> egui::TextEdit<'_> {
    egui::TextEdit::singleline(value)
}

/// The frame of this build's own windows and pop-ups, in the theme's colours: the windows are
/// drawn directly, so they do not take the look of the interface on their own.
pub fn window_frame(ctx: &egui::Context) -> egui::Frame {
    let t = Tokens::get(ctx);
    egui::Frame::new()
        .fill(t.card)
        .stroke(egui::Stroke::new(1.0, t.border))
        .corner_radius(egui::CornerRadius::same(10))
        .inner_margin(egui::Margin::same(14))
        .shadow(egui::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(60) })
}

/// Give `ui` the theme's colours for what is drawn in it directly (labels, text boxes, links):
/// called first thing inside each of this build's own windows.
pub fn dress(ui: &mut egui::Ui) {
    let t = Tokens::of(ui);
    let [r, g, b, _] = t.card.to_array();
    let dark = u32::from(r) * 3 + u32::from(g) * 6 + u32::from(b) < 1280;
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.override_text_color = Some(t.text);
    v.panel_fill = t.card;
    v.window_fill = t.card;
    v.extreme_bg_color = t.field;
    v.hyperlink_color = t.accent;
    v.selection.bg_fill = t.accent_soft;
    v.selection.stroke = egui::Stroke::new(1.0, t.accent);
    // Text boxes show their edge at rest too, so an empty one is seen on a surface of its own colour.
    v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, t.border);
    v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, t.text_muted);
    *ui.visuals_mut() = v;
}

/// The heading of one of this build's floating windows: its title and a Close button. Returns
/// whether Close was clicked. Also dresses `ui` in the theme's colours.
pub fn window_header(ui: &mut egui::Ui, title: &str) -> bool {
    dress(ui);
    let mut close = false;
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(title).font(semibold(15.0)));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            close = icon_button(ui, "close", false, tl!("Close")).clicked();
        });
    });
    ui.add_space(6.0);
    close
}
