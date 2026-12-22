use egui::{pos2, vec2, Color32, Rect, RichText, Sense, Stroke, Ui};

use crate::ui::{
    book_cover_art::book_binding_style,
    bookshelf_3d::ShelfAction,
    controls::{primary, TOUCH},
    theme::{serif_font, ThemePalette},
};

pub(in crate::ui) fn empty_shelf(ui: &mut Ui, pal: ThemePalette) -> Option<ShelfAction> {
    let short = ui.ctx().screen_rect().height() < 500.;
    if !short {
        ui.add_space((ui.available_height() * 0.14).clamp(4., 110.));
    }
    let intro = |ui: &mut Ui| {
        ui.label(
            RichText::new("Tu primer libro")
                .font(serif_font(26.))
                .color(pal.text),
        );
        ui.label(
            RichText::new("Elegí uno o varios archivos de tu dispositivo para empezar a leer.")
                .size(15.)
                .color(pal.muted),
        );
    };
    let import = |ui: &mut Ui| {
        let clicked = ui
            .add_sized([190., TOUCH], primary("Importar libros", pal))
            .clicked();
        ui.label(
            RichText::new("EPUB, PDF, TXT y más")
                .size(13.)
                .color(pal.muted),
        );
        clicked.then_some(ShelfAction::LoadBooks)
    };
    if short && ui.available_width() >= 500. {
        ui.add_space(8.);
        return ui.columns(2, |columns| {
            columns[0].vertical_centered(intro);
            columns[1].vertical_centered(import).inner
        });
    }
    ui.vertical_centered(|ui| {
        if !short {
            empty_art(ui, pal);
            ui.add_space(9.);
        }
        intro(ui);
        ui.add_space(12.);
        import(ui)
    })
    .inner
}

fn empty_art(ui: &mut Ui, pal: ThemePalette) {
    let (r, _) = ui.allocate_exact_size(vec2(174., 126.), Sense::hover());
    let p = ui.painter();
    p.circle_filled(r.center(), 62., pal.accent_soft);
    let base = r.bottom() - 13.;
    for (i, (w, h)) in [(24., 73.), (16., 90.), (28., 64.), (18., 81.)]
        .iter()
        .copied()
        .enumerate()
    {
        let x = r.left() + [35., 62., 81., 112.][i];
        let c = book_binding_style(&format!("shelf-{i}")).cover_bg;
        let spine = Rect::from_min_size(pos2(x, base - h), vec2(w, h));
        p.rect_filled(spine, 3., c);
        for y in [base - 8., spine.top() + 8., spine.top() + 12.] {
            p.line_segment(
                [pos2(x + 3., y), pos2(x + w - 3., y)],
                Stroke::new(1.2_f32, Color32::from_white_alpha(160)),
            );
        }
    }
    p.line_segment(
        [pos2(r.left() + 9., base), pos2(r.right() - 9., base)],
        Stroke::new(2_f32, pal.accent),
    );
}
