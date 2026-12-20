//! The state of this build's own tools, in one place on the app, and the window each of their
//! dialogs is shown in. The interface underneath belongs to the original; keeping this build's
//! additions behind one field keeps the two apart.

use crate::house_ui::Tokens;
use crate::{PdfCraftApp, assistant, drm_social, house, read_aloud, rulers, sign_ui, spreads_ui, toc_ui, updates};

/// This build's own dialogs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HouseDialog {
    /// House tools ▸ Finish publisher file.
    FinishPublisher,
    /// House tools ▸ Proof for the author.
    AuthorProof,
    /// House tools ▸ DRM Social.
    DrmSocial,
    /// House tools ▸ Table of contents to links.
    TocLinks,
    /// House tools ▸ Initial every page.
    InitialEveryPage,
    /// Pages ▸ Split book spreads.
    SplitSpreads,
}

/// Everything this build adds to the app.
#[derive(Default)]
pub struct House {
    /// The dialog of this build that is open.
    pub dialog: Option<HouseDialog>,
    /// Asks for the newest build of this fork (blocking; run on its own thread).
    pub update_source: Option<updates::UpdateSource>,
    /// Downloads and stages a release (the desktop portable build); none: no self-update.
    pub update_installer: Option<updates::UpdateInstaller>,
    /// Swaps the staged program in and starts it.
    pub update_apply: Option<updates::UpdateApply>,
    /// The commit this program was built from, when the build knows it (`PDFCRAFT_BUILD_SHA`).
    pub build_sha: Option<&'static str>,
    pub(crate) updates: updates::Updates,
    /// Extra items on the mode bar: `house`, `metadata`, `certificate` or `tool:<group id>`.
    pub bar_items: Vec<String>,
    /// The window as this build's desktop app starts it: its own mode bar, and the original's community
    /// card and button left to the Help menu.
    pub own_chrome: bool,
    /// Where the mode bar's chooser is open (a right-click on the bar).
    pub(crate) bar_menu: Option<egui::Pos2>,
    /// Where the mode bar was last drawn: a right-click there opens the chooser.
    pub(crate) bar_rect: Option<egui::Rect>,
    /// How far the floating toolbar stands aside for the left ruler.
    pub(crate) toolbar_shift: f32,
    /// Whether the bars' cursor rule is on the window yet.
    pub(crate) cursor_rule: bool,
    /// Sign as ▸ Keep as my default.
    pub sign_default: Option<sign_ui::SignDefault>,
    pub finish_draft: house::FinishDraft,
    pub proof_draft: house::ProofDraft,
    pub drm_draft: drm_social::DrmDraft,
    /// The look of the last licensed copy made, which the next one starts with.
    pub drm_style: Option<drm_social::DrmStyle>,
    pub toc_draft: toc_ui::TocDraft,
    /// The password of the licensed copy made by DRM Social, written beside it on each save.
    pub drm_password: Option<drm_social::PendingPassword>,
    pub initials_draft: house::InitialsDraft,
    /// View ▸ Read aloud.
    pub reading: Option<read_aloud::Reading>,
    pub read_prefs: read_aloud::ReadAloudPrefs,
    pub spread_draft: spreads_ui::SpreadDraft,
    pub(crate) spread_run: Option<spreads_ui::SpreadRun>,
    /// View ▸ Assistant.
    pub assistant: assistant::Assistant,
    /// How the Assistant reaches the AI (the desktop app's network code; `None` in tests).
    pub ai_transport: Option<assistant::AiTransport>,
    /// View ▸ Rulers.
    pub rulers: rulers::Rulers,
    /// Tests: background work of this build runs on the calling thread, so its result is there
    /// by the next pass.
    pub run_inline: bool,
}

/// This build's commands. `None`: `id` is not one of them.
pub(crate) fn command(app: &mut PdfCraftApp, id: &str) -> Option<bool> {
    match id {
        "house.finish" => app.open_finish_publisher(),
        "house.proof" => app.open_author_proof(),
        "house.drm_social" => app.open_drm_social(),
        "house.toc_links" => app.open_toc_links(),
        "house.initials" => app.open_initial_every_page(),
        "page.split_spreads" => app.open_split_spreads(),
        "view.read_aloud" => app.toggle_read_aloud(),
        "view.read_aloud.pause" => app.pause_read_aloud(),
        "view.assistant" => app.toggle_assistant(),
        "view.rulers" => app.toggle_rulers(),
        "view.rulers.help" => app.show_rulers_help(),
        // This fork updates itself from its own releases, never from the original's: wherever it was given where
        // to ask (the desktop app), the check is this build's.
        "help.check_updates" if app.house.update_source.is_some() => app.house_check_for_updates(),
        _ => return None,
    }
    Some(true)
}

/// Each pass, before the windows: what this build's background work has finished.
pub(crate) fn frame(app: &mut PdfCraftApp, ctx: &egui::Context) {
    if !std::mem::replace(&mut app.house.cursor_rule, true) {
        ctx.add_plugin(BarCursor);
    }
    app.house_check_for_updates_at_start();
    app.poll_updates();
    app.poll_read_aloud(ctx);
    app.poll_spreads(ctx);
    app.poll_assistant();
    crate::house_fonts::keep(app);
    let open: Vec<pdfcraft_engine::DocId> = app.views.iter().map(|v| v.id).collect();
    app.house.rulers.keep_only(&open);
}

/// This build's dialog, while one is open: drawn over the window, and acted on when it is
/// confirmed.
pub(crate) fn windows(app: &mut PdfCraftApp, ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    // What is shown beside the pages whether or not a dialog is open.
    read_aloud::bar(&ctx, app);
    rulers::help_window(app, &ctx);
    assistant::window(app, ui);
    if let Some(bar) = app.house.bar_rect {
        bar_menu(app, ui, bar);
    }
    updates::dialog(app, &ctx);
    let Some(dialog) = app.house.dialog else { return };
    // A dialog is about the open document: without one it has nothing to say.
    if app.active_ids().is_none() {
        app.house.dialog = None;
        return;
    }
    let t = Tokens::get(&ctx);
    let mut confirmed = false;
    let mut closed = false;
    let shown = egui::Modal::new(egui::Id::unique(("house-dialog", dialog as u8))).frame(crate::house_ui::window_frame(&ctx)).show(&ctx, |ui| {
        crate::house_ui::dress(ui);
        match dialog {
            HouseDialog::SplitSpreads => {
                let (ok, cancel) = spreads_ui::body(ui, app, &t);
                (confirmed, closed) = (ok, ok || cancel);
            }
            HouseDialog::InitialEveryPage => {
                let (ok, cancel) = house::initials_body(ui, app, &t);
                (confirmed, closed) = (ok, ok || cancel);
            }
            HouseDialog::TocLinks => {
                let labels: Vec<String> = app
                    .active_ids()
                    .and_then(|(_, id)| app.session.get(id))
                    .map(|d| d.info.pages.iter().map(|p| p.label.clone()).collect())
                    .unwrap_or_default();
                match toc_ui::toc_body(ui, &mut app.house.toc_draft, &t, &labels) {
                    Some(toc_ui::TocAction::Rescan) => app.scan_toc(),
                    Some(toc_ui::TocAction::Apply) => (confirmed, closed) = (true, true),
                    Some(toc_ui::TocAction::Cancel) => closed = true,
                    None => {}
                }
            }
            HouseDialog::DrmSocial => {
                let (ok, cancel) = drm_social::drm_body(ui, &mut app.house.drm_draft, &t);
                (confirmed, closed) = (ok, ok || cancel);
            }
            HouseDialog::AuthorProof => {
                let (ok, cancel) = house::proof_body(ui, &mut app.house.proof_draft, &t);
                (confirmed, closed) = (ok, ok || cancel);
            }
            HouseDialog::FinishPublisher => {
                let (ok, cancel) = house::finish_body(ui, &mut app.house.finish_draft, &t);
                (confirmed, closed) = (ok, ok || cancel);
            }
        }
    });
    // Escape or a click outside closes it, as Cancel does.
    if shown.should_close() {
        closed = true;
    }
    if closed && app.house.dialog == Some(dialog) {
        app.house.dialog = None;
    }
    if confirmed {
        finish(app, &ctx, dialog);
    }
}

/// What a confirmed dialog does.
fn finish(app: &mut PdfCraftApp, ctx: &egui::Context, dialog: HouseDialog) {
    match dialog {
        HouseDialog::SplitSpreads => app.split_spreads(),
        HouseDialog::InitialEveryPage => {
            let n = app.initials_pages().len();
            match app.initial_every_page_edit() {
                Some(edit) => {
                    if app.apply_edit(ctx, edit) {
                        app.notify_fmt("Initialled {n} pages.", &[("n", &n.to_string())]);
                        if app.house.initials_draft.sign_last {
                            app.sign_last_page(ctx);
                        }
                    }
                }
                // Nothing to place: never silent.
                None => app.notify_tr("No initials were added: check that your initials are saved and that there are pages to initial."),
            }
        }
        HouseDialog::DrmSocial => app.apply_drm_social(ctx),
        HouseDialog::TocLinks => app.apply_toc_links(ctx),
        HouseDialog::AuthorProof => {
            if let Some(edit) = app.author_proof_edit()
                && app.apply_edit(ctx, edit)
            {
                app.notify_tr("Proof ready. Use Save As to keep the original unprotected.");
            }
        }
        HouseDialog::FinishPublisher => {
            if let Some(edit) = app.finish_publisher_edit()
                && app.apply_edit(ctx, edit)
            {
                app.notify_tr("File finished. Save to write the changes into it.");
            }
        }
    }
}

/// The keys of this build's settings.
const KEYS: [&str; 8] = ["trust_builtin_roots", "lock_signed", "bar_items", "assistant", "drm_style", "sign_default", "rulers", "read_aloud"];

/// This build's settings as JSON text, for the settings store.
pub(crate) fn settings_text(app: &PdfCraftApp) -> String {
    let h = &app.house;
    serde_json::json!({
        "trust_builtin_roots": app.session.builtin_roots(),
        "lock_signed": app.session.lock_signed(),
        "bar_items": h.bar_items,
        "assistant": h.assistant.settings.to_json(),
        "drm_style": serde_json::to_value(&h.drm_style).unwrap_or(serde_json::Value::Null),
        "sign_default": serde_json::to_value(&h.sign_default).unwrap_or(serde_json::Value::Null),
        "rulers": { "on": h.rulers.on, "help_seen": h.rulers.help_seen, "toolbar_shift": h.toolbar_shift },
        "read_aloud": { "voice": h.read_prefs.voice, "rate": h.read_prefs.rate },
    })
    .to_string()
}

/// Applies settings [`settings_text`] wrote. A key that is absent or does not read keeps what the
/// app has.
pub(crate) fn apply_settings_text(app: &mut PdfCraftApp, text: &str) {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(text) else { return };
    if let Some(on) = v["lock_signed"].as_bool() {
        app.session.set_lock_signed(on);
    }
    if let Some(on) = v["trust_builtin_roots"].as_bool() {
        app.session.set_builtin_roots(on);
    }
    if let Some(items) = v["bar_items"].as_array() {
        app.house.bar_items = items.iter().filter_map(|i| i.as_str()).filter(|i| crate::chrome::bar_item_known(i)).map(str::to_owned).collect();
    }
    if v.get("assistant").is_some_and(|a| !a.is_null()) {
        app.house.assistant.settings = assistant::AssistantSettings::from_json(&v["assistant"]);
    }
    // Settings from before these existed, or values that no longer read: none.
    app.house.sign_default = serde_json::from_value(v["sign_default"].clone()).ok().flatten();
    app.house.drm_style = serde_json::from_value(v["drm_style"].clone()).ok().flatten();
    if let Some(on) = v["rulers"]["on"].as_bool() {
        app.house.rulers.on = on;
    }
    // The saved arrangement already has the toolbar standing this far aside.
    if let Some(shift) = v["rulers"]["toolbar_shift"].as_f64().filter(|s| s.is_finite() && (0.0..=64.0).contains(s)) {
        app.house.toolbar_shift = shift as f32;
    }
    if let Some(seen) = v["rulers"]["help_seen"].as_bool() {
        app.house.rulers.help_seen = seen;
    }
    if let Some(voice) = v["read_aloud"]["voice"].as_str() {
        app.house.read_prefs.voice = Some(voice.to_owned());
    }
    if let Some(rate) = v["read_aloud"]["rate"].as_f64().filter(|r| r.is_finite()) {
        app.house.read_prefs.rate = rate.clamp(0.5, 3.0);
    }
}

/// This build's settings out of the last release's settings object, where its keys sat at the
/// top level; `None` when it has none of them.
pub(crate) fn legacy_settings(root: &serde_json::Map<String, serde_json::Value>) -> Option<String> {
    let kept: serde_json::Map<String, serde_json::Value> = KEYS.iter().filter_map(|k| root.get(*k).map(|v| ((*k).to_owned(), v.clone()))).collect();
    (!kept.is_empty()).then(|| serde_json::Value::Object(kept).to_string())
}

/// This build's view options (`--rulers on`, `--ruler-zero 2.5,3`, …): `None` for a key that is
/// not one of them.
pub(crate) fn option(app: &mut PdfCraftApp, ctx: &egui::Context, key: &str, value: &str) -> Option<Result<(), String>> {
    let doc = app.active.and_then(|i| app.views.get(i)).map(|v| v.id);
    Some(match (key, doc) {
        ("rulers", _) => {
            app.house.rulers.on = match value {
                "on" => true,
                "off" => false,
                _ => return Some(Err("rulers must be on or off".into())),
            };
            // Set from outside, nobody is there to read how to use them.
            app.house.rulers.help_seen = true;
            Ok(())
        }
        // "x,y" in centimetres from the shown page's top-left corner.
        ("ruler-zero", Some(id)) => {
            let parsed = value.split_once(',').and_then(|(x, y)| Some((x.trim().parse::<f32>().ok()?, y.trim().parse::<f32>().ok()?)));
            match parsed {
                Some((x, y)) => app.house.rulers.set_zero_cm(id, x, y),
                None => Err("ruler-zero must be x,y in centimetres, such as 2.5,3".into()),
            }
        }
        // "h 2.5" or "v 3": a horizontal or vertical guide, in centimetres from the zero; "clear" removes all.
        ("ruler-guide", Some(id)) => {
            if value.trim() == "clear" {
                app.house.rulers.clear_guides(id);
                return Some(Ok(()));
            }
            let parsed =
                value.trim().split_once(' ').and_then(|(d, at)| Some((matches!(d, "v" | "h").then_some(d == "v")?, at.trim().parse::<f32>().ok()?)));
            match parsed {
                Some((vertical, at)) => app.house.rulers.add_guide_cm(id, vertical, at),
                None => Err("ruler-guide must be h or v and a distance in centimetres, such as h 2.5, or clear".into()),
            }
        }
        // Open a command's dialog or tool, as its menu entry does (screenshots, automation).
        ("command", _) => {
            if app.execute(ctx, value) {
                Ok(())
            } else {
                Err(format!("unknown or unavailable command {value}"))
            }
        }
        _ => return None,
    })
}

/// The mode bar's chooser: a right-click on the bar opens it, and it ticks the tools and controls
/// the bar shows. A choice closes it, as a menu item does.
pub(crate) fn bar_menu(app: &mut PdfCraftApp, ui: &mut egui::Ui, bar: egui::Rect) {
    let ctx = ui.ctx().clone();
    let pointer = ctx.input(|i| i.pointer.interact_pos());
    if ctx.input(|i| i.pointer.secondary_clicked()) && pointer.is_some_and(|p| bar.contains(p)) {
        app.house.bar_menu = pointer;
        return;
    }
    let Some(at) = app.house.bar_menu else { return };
    let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    let shown = egui::Area::new(egui::Id::unique("house-bar-menu")).order(egui::Order::Foreground).fixed_pos(at).show(&ctx, |ui| {
        crate::house_ui::window_frame(&ctx).show(ui, |ui| {
            crate::house_ui::dress(ui);
            ui.set_min_width(240.0);
            ui.label(egui::RichText::new(tl!("Add tools and controls")).strong());
            ui.separator();
            let mut toggle = |ui: &mut egui::Ui, id: String, label: &str| {
                let mut on = app.house.bar_items.contains(&id);
                // One id per item: the framework's check boxes need distinct ones.
                if ui.push_id(("bar-menu", id.as_str()), |ui| crate::house_ui::checkbox(ui, &mut on, tl!(label))).inner {
                    if on {
                        app.house.bar_items.push(id);
                    } else {
                        app.house.bar_items.retain(|i| *i != id);
                    }
                    close = true;
                }
            };
            for (id, label) in crate::chrome::BAR_EXTRAS {
                toggle(ui, id.to_owned(), label);
            }
            ui.separator();
            egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                for g in pdfcraft_engine::catalog::TOOL_GROUPS.iter().filter(|g| g.id != "certificate" && g.id != "house") {
                    toggle(ui, format!("tool:{}", g.id), g.label);
                }
            });
            ui.separator();
            if crate::house_ui::button(ui, tl!("Reset to default"), false).clicked() {
                app.use_default_bar_items();
                close = true;
            }
        });
    });
    // A press anywhere else puts it away.
    let outside = ctx.input(|i| i.pointer.any_pressed()) && pointer.is_some_and(|p| !shown.response.rect.contains(p));
    if close || outside {
        app.house.bar_menu = None;
    }
}

/// The bars at the top of the window this pass (the title bar and the bar under it), and the pass
/// they were drawn in.
#[derive(Clone, Copy)]
struct Bars {
    pass: u64,
    area: egui::Rect,
}

fn bars_id() -> egui::Id {
    egui::Id::unique("house-top-bars")
}

/// Note that a top bar took `rect` this pass.
pub(crate) fn note_bar(ctx: &egui::Context, rect: egui::Rect) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| {
        let before = d.get_temp::<Bars>(bars_id()).filter(|b| b.pass == pass);
        let area = before.map_or(rect, |b| b.area.union(rect));
        d.insert_temp(bars_id(), Bars { pass, area });
    });
}

/// The cursor to show in place of `asked` with the pointer at `at`: over the top bars, the hand
/// that says "this moves the window" gives way to the arrow. The bars' buttons lie over the band
/// the window is dragged by, so the hand showed over every one of them, and Windows draws that
/// hand as the four-way arrow of moving an object.
fn bar_cursor(asked: egui::CursorIcon, at: Option<egui::Pos2>, bars: Option<egui::Rect>) -> egui::CursorIcon {
    let over = matches!((at, bars), (Some(at), Some(bars)) if bars.contains(at));
    if over && asked == egui::CursorIcon::Grab { egui::CursorIcon::Default } else { asked }
}

/// Applies [`bar_cursor`] to what each pass asks of the platform.
struct BarCursor;

impl egui::Plugin for BarCursor {
    fn debug_name(&self) -> &'static str {
        "house.bar_cursor"
    }

    fn output_hook(&mut self, ctx: &egui::Context, output: &mut egui::FullOutput) {
        let bars = ctx.data(|d| d.get_temp::<Bars>(bars_id())).map(|b| b.area);
        let at = ctx.pointer_latest_pos();
        output.platform_output.cursor_icon = bar_cursor(output.platform_output.cursor_icon, at, bars);
    }
}

#[cfg(test)]
mod tests {
    use super::bar_cursor;
    use egui::{CursorIcon, Rect, pos2};

    #[test]
    fn the_move_hand_gives_way_to_the_arrow_over_the_bars_only() {
        let bars = Some(Rect::from_min_max(pos2(0.0, 0.0), pos2(800.0, 70.0)));
        assert_eq!(bar_cursor(CursorIcon::Grab, Some(pos2(300.0, 20.0)), bars), CursorIcon::Default);
        // A grip elsewhere keeps its hand, and other cursors over the bars are left alone.
        assert_eq!(bar_cursor(CursorIcon::Grab, Some(pos2(300.0, 200.0)), bars), CursorIcon::Grab);
        assert_eq!(bar_cursor(CursorIcon::Text, Some(pos2(300.0, 20.0)), bars), CursorIcon::Text);
        assert_eq!(bar_cursor(CursorIcon::Grabbing, Some(pos2(300.0, 20.0)), bars), CursorIcon::Grabbing);
        assert_eq!(bar_cursor(CursorIcon::Grab, None, bars), CursorIcon::Grab);
    }
}
