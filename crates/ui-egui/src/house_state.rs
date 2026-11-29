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

/// This build's dialog, while one is open: drawn over the window, and acted on when it is
/// confirmed.
pub(crate) fn windows(app: &mut PdfCraftApp, ui: &mut egui::Ui) {
    let Some(dialog) = app.house.dialog else { return };
    // A dialog is about the open document: without one it has nothing to say.
    if app.active_ids().is_none() {
        app.house.dialog = None;
        return;
    }
    let ctx = ui.ctx().clone();
    let t = Tokens::get(&ctx);
    let mut confirmed = false;
    let mut closed = false;
    let shown = egui::Modal::new(egui::Id::new(("house-dialog", dialog as u8))).show(&ctx, |ui| match dialog {
        HouseDialog::SplitSpreads => {
            let (ok, cancel) = spreads_ui::body(ui, app, &t);
            (confirmed, closed) = (ok, ok || cancel);
        }
        HouseDialog::InitialEveryPage => {
            let (ok, cancel) = house::initials_body(ui, app, &t);
            (confirmed, closed) = (ok, ok || cancel);
        }
        HouseDialog::TocLinks => {
            let labels: Vec<String> =
                app.active_ids().and_then(|(_, id)| app.session.get(id)).map(|d| d.info.pages.iter().map(|p| p.label.clone()).collect()).unwrap_or_default();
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
