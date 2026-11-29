//! View ▸ Rulers: the rulers take their strips beside the pages, a guide pulled out of a ruler
//! lands where it is let go and reads in centimetres, the zero moves from the corner and comes
//! back, and a guide dragged off the pages is removed.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use pdfcraft_ui_egui::PdfCraftApp;

use crate::support::AppHarness as _;
use pdfcraft_ui_egui::rulers::cm;

/// Two 200 × 300 point pages.
fn fixture() -> Vec<u8> {
    let objs = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 /MediaBox [0 0 200 300] >>",
        "<< /Type /Page /Parent 2 0 R >>",
        "<< /Type /Page /Parent 2 0 R >>",
    ];
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offs = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offs.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
    }
    let x = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for o in offs {
        out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{x}\n%%EOF\n", objs.len() + 1).as_bytes());
    out
}

fn settle(h: &mut Harness<'static, PdfCraftApp>) {
    for _ in 0..3000 {
        h.run_steps(2);
        if !h.state().render_pending() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    h.run_steps(2);
}

/// The document open with the rulers on and their explanation closed.
fn ruled() -> Harness<'static, PdfCraftApp> {
    // Short steps, so two clicks a step apart are a double-click.
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).with_step_dt(1.0 / 60.0).build_eframe(|cc| {
        crate::support::install_runtime(&cc.egui_ctx);
        let mut app = crate::support::test_app(crate::support::host());
        app.set_option(&egui::Context::default(), "language", "en").unwrap();
        app.open_bytes(&egui::Context::default(), "pages.pdf", None, fixture()).unwrap();
        app
    });
    settle(&mut h);
    assert!(h.execute("view.rulers"));
    h.state_mut().house.rulers.help = false;
    settle(&mut h);
    h
}

fn button(h: &mut Harness<'static, PdfCraftApp>, pos: egui::Pos2, pressed: bool) {
    h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
    h.run_steps(2);
}

/// Press at `from`, move to `to` in a few steps, let go.
fn drag(h: &mut Harness<'static, PdfCraftApp>, from: egui::Pos2, to: egui::Pos2) {
    h.event(egui::Event::PointerMoved(from));
    h.run_steps(2);
    button(h, from, true);
    for k in 1..=4 {
        h.event(egui::Event::PointerMoved(from + (to - from) * (k as f32 / 4.0)));
        h.run_steps(2);
    }
    button(h, to, false);
    h.run_steps(2);
}

/// The first page on screen, its screen pixels per point, and the middle of the corner where
/// the rulers meet (half a ruler up and left of the pages' area).
fn geometry(h: &Harness<'static, PdfCraftApp>) -> (egui::Rect, f32, egui::Pos2) {
    let view = &h.state().views[0];
    let page = view.page_screen_rect(0).expect("the first page is on screen");
    let area = view.viewport_rect();
    (page, page.width() / 200.0, area.min - egui::vec2(11.0, 11.0))
}

#[test]
fn turning_the_rulers_on_explains_them_once_and_keeps_the_pages_beside_them() {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(|cc| {
        crate::support::install_runtime(&cc.egui_ctx);
        let mut app = crate::support::test_app(crate::support::host());
        app.set_option(&egui::Context::default(), "language", "en").unwrap();
        app.open_bytes(&egui::Context::default(), "pages.pdf", None, fixture()).unwrap();
        app
    });
    settle(&mut h);
    let before = h.state().views[0].viewport_rect();
    assert!(h.execute("view.rulers"));
    settle(&mut h);
    assert!(h.state().house.rulers.on && h.state().house.rulers.help, "on, with how to use them the first time");
    let after = h.state().views[0].viewport_rect();
    assert!(after.min.x > before.min.x && after.min.y > before.min.y, "the pages make room: {before:?} then {after:?}");
    assert_eq!(after.max, before.max);
    h.get_by_label("Ruler zero");
    // Off and on again: no explanation a second time.
    h.state_mut().house.rulers.help = false;
    assert!(h.execute("view.rulers"));
    settle(&mut h);
    assert_eq!(h.state().views[0].viewport_rect(), before, "the pages have the whole area back");
    assert!(h.execute("view.rulers"));
    settle(&mut h);
    assert!(h.state().house.rulers.on && !h.state().house.rulers.help);
}

#[test]
fn a_guide_pulled_from_the_top_ruler_lands_where_it_is_let_go() {
    let mut h = ruled();
    let (page, z, corner) = geometry(&h);
    let id = h.state().views[0].id;
    // One inch (72 points, 2.54 cm) below the page's top edge.
    drag(&mut h, egui::pos2(page.center().x, corner.y), egui::pos2(page.center().x, page.min.y + 72.0 * z));
    let guides = h.state().house.rulers.of(id).guides;
    assert_eq!(guides.len(), 1, "{guides:?}");
    assert!(!guides[0].vertical, "the top ruler gives horizontal guides");
    assert!((cm(guides[0].at) - 2.54).abs() < 0.05, "{} cm", cm(guides[0].at));
    // Its mark slid along the left ruler moves it: another inch down, the pointer never leaving
    // the ruler.
    drag(&mut h, egui::pos2(corner.x, page.min.y + guides[0].at * z), egui::pos2(corner.x, page.min.y + 144.0 * z));
    let guides = h.state().house.rulers.of(id).guides;
    assert_eq!(guides.len(), 1, "sliding the mark along its ruler keeps the guide: {guides:?}");
    assert!((cm(guides[0].at) - 5.08).abs() < 0.05, "{} cm", cm(guides[0].at));
    // Let go on the corner where the rulers meet, it is removed.
    drag(&mut h, egui::pos2(corner.x, page.min.y + guides[0].at * z), corner);
    assert!(h.state().house.rulers.of(id).guides.is_empty(), "let go on the corner, the guide is put away");
}

#[test]
fn a_guide_let_go_off_the_pages_is_not_made() {
    let mut h = ruled();
    let (page, _, corner) = geometry(&h);
    let id = h.state().views[0].id;
    drag(&mut h, egui::pos2(corner.x, page.center().y), egui::pos2(corner.x + 2.0, page.center().y + 30.0));
    assert!(h.state().house.rulers.of(id).guides.is_empty());
}

#[test]
fn the_zero_moves_from_the_corner_and_guides_are_read_from_it() {
    let mut h = ruled();
    let (page, z, corner) = geometry(&h);
    let id = h.state().views[0].id;
    assert_eq!(h.state().house.rulers.of(id).origin, [0.0, 0.0], "the page's top-left corner to begin with");
    drag(&mut h, corner, page.min + egui::vec2(36.0 * z, 54.0 * z));
    let origin = h.state().house.rulers.of(id).origin;
    assert!((origin[0] - 36.0).abs() < 1.5 / z && (origin[1] - 54.0).abs() < 1.5 / z, "{origin:?}");
    // A vertical guide from the left ruler, 72 points right of the page's edge: still stored
    // from the page's edge, so it stays put if the zero moves again.
    drag(&mut h, egui::pos2(corner.x, page.center().y), egui::pos2(page.min.x + 72.0 * z, page.center().y));
    let guides = h.state().house.rulers.of(id).guides;
    assert!(guides.len() == 1 && guides[0].vertical && (guides[0].at - 72.0).abs() < 1.5 / z, "{guides:?}");
    // Two quick clicks on the corner put the zero back.
    h.event(egui::Event::PointerMoved(corner));
    h.run_steps(2);
    for _ in 0..2 {
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton { pos: corner, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        }
        h.run_steps(1);
    }
    h.run_steps(3);
    assert_eq!(h.state().house.rulers.of(id).origin, [0.0, 0.0]);
    assert_eq!(h.state().house.rulers.of(id).guides.len(), 1, "the guides stay");
}
