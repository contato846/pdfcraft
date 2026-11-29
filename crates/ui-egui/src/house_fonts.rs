//! The fonts installed on this machine, for the paragraph editor: a paragraph whose PDF font is
//! a subset (or cannot be drawn here at all) shows in the installed face of the same name, and
//! an edit embeds that face for the characters the subset lacks.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use craft::ui::primitives::FacesCx;
use craft::ui::fonts::{FaceBytes, FaceState, FontRef};

/// The installed font files by face key (the PostScript name without a subset tag).
type Index = Arc<BTreeMap<String, PathBuf>>;

fn index() -> &'static Mutex<Option<Index>> {
    static INDEX: OnceLock<Mutex<Option<Index>>> = OnceLock::new();
    INDEX.get_or_init(|| Mutex::new(None))
}

/// Keep the scan's answer for the editor. Cheap to call every frame: it is taken once.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn keep(app: &mut crate::PdfCraftApp) {
    if app.views.is_empty() || index().lock().is_ok_and(|i| i.is_some()) {
        return;
    }
    let Some(found) = app.installed_document_fonts(false) else { return };
    let map: BTreeMap<String, PathBuf> = found
        .files
        .iter()
        .map(|f| (pdfcraft_fonts::embedding::face_key(&f.face), f.path.clone()))
        .filter(|(key, _)| !key.is_empty())
        .collect();
    if let Ok(mut i) = index().lock() {
        *i = Some(Arc::new(map));
    }
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn keep(_app: &mut crate::PdfCraftApp) {}

/// The installed file whose face is `base_font`'s, ignoring the subset tag. `None` while the
/// scan still runs.
fn path_of(base_font: &str) -> Option<(String, PathBuf)> {
    let key = pdfcraft_fonts::embedding::face_key(base_font);
    if key.is_empty() {
        return None;
    }
    let found = index().lock().ok()?.clone()?;
    let path = found.get(&key)?.clone();
    Some((key, path))
}

/// The bytes of the installed face matching `base_font`.
pub(crate) fn installed_match(base_font: &str) -> Option<Vec<u8>> {
    std::fs::read(path_of(base_font)?.1).ok()
}

/// Ask for the installed face of `base_font` as a document face: its key (for a chain) and its
/// state. `None` when no installed font has that face.
pub(crate) fn face(cx: &impl FacesCx, base_font: &str) -> Option<(String, FaceState)> {
    let (key, path) = path_of(base_font)?;
    let key = format!("pdf-installed-{key}");
    let state = cx.document_face(&key, || move || std::fs::read(path).ok().map(|bytes| FaceBytes::new(Arc::from(bytes), 0)));
    Some((key, state))
}

/// The installed face of `base_font`, once it is ready to draw.
pub(crate) fn ready(cx: &impl FacesCx, base_font: &str) -> Option<FontRef> {
    match face(cx, base_font)?.1 {
        FaceState::Ready(face) => Some(face),
        _ => None,
    }
}
