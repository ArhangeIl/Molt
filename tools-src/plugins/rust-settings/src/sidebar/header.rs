//! The Settings header shares its hit targets with the window drag area.

use super::*;

/// Layout and both hit tests share the same rectangles, including the gap.
pub(super) fn header(dpi: i32, show_mini: bool) -> (RECT, Option<RECT>) {
    let p = |v: i32| v * dpi / 96;
    let logo = RECT { left: p(16), top: p(18), right: p(if show_mini { SIDE - 58 } else { SIDE - 16 }), bottom: p(52) };
    let button = show_mini.then(|| RECT { left: p(SIDE - 50), right: p(SIDE - 16), ..logo });
    (logo, button)
}

pub(crate) fn header_at(dpi: i32, show_mini: bool, x: i32, y: i32) -> Option<Nav> {
    let (logo, button) = header(dpi, show_mini);
    let within = |r: RECT| x >= r.left && x < r.right && y >= r.top && y < r.bottom;
    if button.is_some_and(within) { Some(Nav::Mini) }
    else { within(logo).then_some(Nav::Logo) }
}

pub(super) fn labels(ink: &mut Ink, lg: RECT, mini: Option<RECT>, dpi: i32, t: &Theme, home: bool) {
    let p = |v: i32| v * dpi / 96;
    let icon_col = if home { t.accent } else { mix(t.dim, t.fg, 0.65) };
    let text_col = if home || t.square { t.fg } else { mix(t.dim, t.fg, 0.85) };
    ink.icon(16.0, "\u{E80F}", RECT { left: lg.left + p(8), right: lg.left + p(28), ..lg }, icon_col, DT_CENTER);
    let title = winrust_common::t!("Обзор", "Overview", ar: "نظرة عامة", ja: "概要", pt: "Visão geral", zh: "概览", cs: "Přehled", es: "Resumen", de: "Übersicht", fr: "Aperçu", tr: "Genel bakış", tw: "概覽", ko: "개요", uk: "Огляд", pl: "Przegląd");
    ink.body(13.5, title, RECT { left: lg.left + p(36), right: lg.right - p(8), ..lg }, text_col, DT_LEFT);
    if let Some(rect) = mini { mini_label(ink, rect, t); }
}

fn mini_label(ink: &mut Ink, mini: RECT, t: &Theme) {
    ink.icon(14.0, "\u{E8E2}", mini, mix(t.dim, t.fg, 0.65), DT_CENTER);
}
