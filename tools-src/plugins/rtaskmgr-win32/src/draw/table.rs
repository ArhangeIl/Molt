use crate::{app::*, data::*, model::*, ui::*};
use tok::{space, diameter};
use super::{ROW_H, agg_text, agg_value, draw_vbar};

fn has_icon(page: Page, row: &Row) -> bool {
    row.icon_path.is_some() || page == Page::Processes || (page == Page::Users && row.depth > 0)
}

/// Where the text of the first column starts, from the left edge of its cell: after the arrow of a group and the icon.
pub fn name_x(g: &G, page: Page, row: &Row) -> i32 {
    let arrow = if matches!(page, Page::Processes | Page::Users) { g.dp(space::GROUP) } else { 0 };
    let icon = if has_icon(page, row) { g.dp(space::PANEL) + g.dp(space::COMPACT) } else { 0 };
    g.dp(space::COMPACT) + g.dp(space::TIGHT) + row.depth as i32 * g.px(22.0) + arrow + icon
}

// Keep the arrow on the label's line. Numeric totals retain the full width above it.
fn header_label(g: &G, mut r: R, col: &Col, font: Font, color: Rgb, sorted: Option<bool>) {
    if let Some(desc) = sorted {
        let gap = g.dp(space::TIGHT);
        let slot = g.dp(space::PANEL).min(r.w().max(0));
        let end = (r.r - slot - gap).max(r.l);
        let right = if col.align == Align::Right { end } else { (r.l + g.text_w(col.title, font)).min(end) };
        let x = (right + gap).min(r.r - slot);
        g.glyph(R::new(x, r.t, x + slot, r.b), if desc { '\u{E70D}' } else { '\u{E70E}' }, color, true);
        r.r = end;
    }
    if r.w() <= 0 { return; }
    match col.align {
        Align::Left => g.text(r, col.title, font, color),
        Align::Right => g.text_right(r, col.title, font, color),
    }
}

impl App {
    // ---------------- боковая панель ----------------
    pub fn draw_nav(&self, g: &G, ui: &Ui, lay: &Lay) {
        let th = g.th;
        if !g.shown(lay.nav) {
            return;
        }
        g.fill(lay.nav, th.sidebar);
        if g.hwnd != 0 && !th.contrast && th.dark && !th.square {
            g.frosted(lay.nav, 0.16);
        }
        let hover = if th.contrast { th.hover } else { th.sidebar.lerp(th.text, tok::surface::ROW_HOVER) };
        if ui.hit == Hit::NavToggle {
            g.round(lay.nav_toggle, g.dp(diameter::CONTROL), hover, None);
        }
        g.glyph(lay.nav_toggle, '\u{E700}', th.text, false);
        if let Some(first_extra) = lay.nav_items.get(NAV_EXTRA_START) {
            let y = lay.nav_extra_top;
            if ui.nav_open {
                g.text(R::new(first_extra.l + g.dp(space::COMPACT), y, lay.nav.r - g.dp(space::CONTROL), first_extra.t - g.dp(2)), nav_extra_label(), Font::Small, th.dim);
            } else {
                g.hline(lay.nav.l + g.dp(space::CONTROL), lay.nav.r - g.dp(space::CONTROL), (y + first_extra.t) / 2, th.divider);
            }
        }
        for (i, &r) in lay.nav_items.iter().enumerate() {
            let (page, icon, label) = NAV[i];
            let sel = page == ui.page;
            if sel && th.contrast {
                g.round(r, g.dp(diameter::CONTROL), th.sel, None);
            } else if sel {
                g.round_alpha(r, g.dp(14), th.accent, 0.16, Some((th.accent, 0.48)));
            } else if ui.hit == Hit::Nav(i) {
                g.round_alpha(r, g.dp(14), th.text, 0.06, None);
            }
            let ir = R::new(r.l, r.t, r.l + g.dp(tok::nav::ICON_SLOT), r.b);
            let icon_col = if th.contrast && sel { th.on_accent } else if sel { th.accent } else { th.dim.lerp(th.text, 0.65) };
            let text_col = if th.contrast && sel { th.on_accent } else if sel || th.square { th.text } else { th.dim.lerp(th.text, 0.85) };
            g.glyph(ir, icon, icon_col, false);
            if ui.nav_open {
                g.text(R::new(ir.r, r.t, r.r - g.dp(space::COMPACT), r.b), label, Font::Ui, text_col);
            }
        }
    }

    // ---------------- шапка страницы ----------------
    pub fn draw_band(&self, g: &G, ui: &Ui, d: &Data, lay: &Lay) {
        let th = g.th;
        if !g.shown(lay.band) {
            return;
        }
        g.fill(lay.band, th.bg);
        if g.hwnd != 0 && !th.contrast && th.dark && !th.square {
            g.frosted(lay.band, 0.07);
        }
        g.fill(R::new(lay.band.l, lay.band.b - DIVIDER_PX, lay.band.r, lay.band.b), th.divider);
        g.text(lay.title, page_title(ui.page), Font::Title, th.text);
        if ui.page_has_search() && !ui.search_open {
            if ui.hit == Hit::Search {
                g.round(lay.search, g.dp(diameter::CONTROL), th.hover, None);
            }
            g.glyph(lay.search, '\u{E721}', th.text, false);
        } else if ui.page_has_search() {
            g.round(lay.search, g.dp(diameter::CONTROL), th.field, th.contrast.then_some(th.text));
            if self.search.handle.hwnd().is_some_and(|h| unsafe { winapi::um::winuser::GetFocus() == h }) {
                let pad = g.dp(space::TIGHT);
                g.fill(R::new(lay.search.l + pad, lay.search.b - g.dp(tok::text_entry::UNDERLINE), lay.search.r - pad, lay.search.b), th.accent);
            }
            let close = R::new(lay.search.r - g.dp(tok::control::ICON_SLOT), lay.search.t, lay.search.r, lay.search.b);
            if ui.hit == Hit::CloseSearch {
                g.round(close, g.dp(diameter::CONTROL), th.field.lerp(th.text, tok::surface::ROW_HOVER), None);
            }
            g.glyph(close, '\u{E711}', th.text, true);
        }
        for (r, btn, label, glyph) in &lay.buttons {
            let enabled = self.btn_enabled(ui, d, *btn);
            let hov = enabled && ui.hit == Hit::Button(*btn);
            if hov {
                g.round(*r, g.dp(diameter::CONTROL), th.hover, None);
            }
            let c = if enabled { th.text } else { th.dim };
            let gr = R::new(r.l + g.dp(space::COMPACT), r.t, r.l + g.px(30.0), r.b);
            g.glyph(gr, *glyph, if enabled && *btn == Btn::Efficiency { th.good } else { c }, true);
            if r.w() > g.px(ICON_BTN_W) {
                g.text(R::new(r.l + g.px(32.0), r.t, r.r - g.dp(space::COMPACT), r.b), label, Font::Ui, c);
            }
        }
    }

    // ---------------- таблица ----------------
    pub fn draw_table(&self, g: &G, ui: &Ui, d: &Data, lay: &Lay) {
        let th = g.th;
        let page = ui.page;
        let cols = columns(page);
        let xs = &lay.col_x;
        let area = lay.rows_area;

        if lay.startup_banner.h() > 0 && g.shown(lay.startup_banner) {
            let b = lay.startup_banner;
            g.round_alpha(b, g.dp(12), th.panel, 0.92, Some((th.border, 1.0)));
            let ic = R::new(b.l + g.dp(space::CONTROL), b.t, b.l + g.dp(space::CONTROL + 20), b.b);
            g.glyph(ic, '\u{E946}', th.accent, true);
            let msg = t!(
                "Чтобы измерять влияние на загрузку и управлять системными пунктами, запустите от администратора",
                "Run as administrator to measure boot impact and manage system startup items",
                uk: "Щоб вимірювати вплив на завантаження і керувати системними пунктами, запустіть від адміністратора"
            );
            g.text(R::new(ic.r + g.dp(space::SMALL), b.t, lay.startup_btn.l - g.dp(space::COMPACT), b.b), msg, Font::Small, th.dim);
            let btn_hov = ui.hit == Hit::AdminBanner;
            g.round_alpha(lay.startup_btn, g.dp(10), if btn_hov { th.text } else { th.field }, if btn_hov { 0.14 } else { 0.85 }, Some((th.border, 0.9)));
            let btn_lbl = t!("От администратора", "As administrator", uk: "Від адміністратора");
            g.text_center(lay.startup_btn, btn_lbl, Font::Small, th.text);
        }

        // шапка
        let sort = ui.sort_of(page);
        // the first column last and over the others: they slide under it (see `app::hscroll`)
        g.clip(R::new(lay.pin, lay.header.t, lay.header.r, lay.header.b));
        for (i, &n) in lay.cols.iter().enumerate().skip(1).chain(lay.cols.iter().enumerate().take(1)) {
            if i == 0 {
                g.clip(lay.header);
            }
            let c = &cols[n];
            let cell = R::new(xs[i], lay.header.t, if i == 0 { lay.pin } else { xs[i + 1] }, lay.header.b);
            if !g.shown(cell) {
                continue;
            }
            let hov = ui.hit == Hit::Header(i);
            let back = if hov || sort.0 == n {
                if th.contrast { th.hover } else { th.bg.lerp(th.text, if hov { 0.06 } else { 0.035 }) }
            } else {
                th.bg
            };
            g.fill(cell, back);
            let dim = th.dim.readable_on(back);
            let ink = th.text.readable_on(back);
            let totals = page == Page::Processes;
            let pad = g.dp(space::COMPACT);
            let label = R::new(cell.l + pad + if i == 0 { g.dp(space::CONTROL) } else { 0 },
                if totals { cell.t + g.dp(tok::FIELD_H) } else { cell.t },
                cell.r - pad, if totals { cell.b - g.dp(space::TIGHT) } else { cell.b });
            if totals && let Some(m) = c.metric {
                let value = R::new(label.l, cell.t + pad, label.r, label.t);
                let val_col = if agg_value(d, m) >= 75.0 && !th.contrast { th.warn } else { ink };
                g.text_right(value, &agg_text(d, m), Font::Big, val_col);
            }
            let font = if totals { Font::Small } else { Font::Semibold };
            header_label(g, label, c, font, if totals { dim } else { ink }, (sort.0 == n).then_some(sort.1));
        }
        g.hline(lay.header.l, lay.header.r, lay.header.b - 1, th.border);
        // граница, под которой курсор (или которую тянут): тонкая линия акцентом
        g.unclip();
        if let Some(x) = match ui.hit { Hit::ColResize(i) => lay.border(i), _ => None } {
            g.vline(x - 1, lay.header.t, lay.header.b, th.accent);
        }
        // where the dragged column would land
        if let Some(x) = self.drop_line(ui, lay) {
            g.fill(R::new(x - g.px(2.0), lay.header.t, x + g.px(1.0), lay.header.b), th.accent);
        }

        // строки
        let row_h = g.px(ROW_H);
        // three times over the rows: what is behind the cells, the columns that slide, then the first column over them
        for (pass, i) in (0..3).flat_map(|p| looks::rows_shown(ui, area, row_h).map(move |i| (p, i))) {
            g.clip(match pass { 0 => area, 1 => R::new(lay.pin, area.t, area.r, area.b), _ => R::new(area.l, area.t, lay.pin.min(area.r), area.b) });
            let (row, y) = (&ui.rows[i], area.t + i as i32 * row_h - ui.scroll as i32);
            if !g.shown(R::new(area.l, y, area.r, y + row_h)) {
                continue;
            }
            if row.header && pass > 0 {
                continue;
            }
            if row.header {
                // a section heading: the name over the whole row, no cells
                g.fill(R::new(area.l, y, area.r, y + row_h), th.bg);
                g.text(R::new(xs[0] + g.dp(space::CONTROL), y, area.r, y + row_h), row.cells.first().map_or("", String::as_str), Font::Semibold, th.accent);
                g.hline(area.l, area.r, y + row_h - 1, th.border);
                continue;
            }
            let selected = ui.sel.as_deref() == Some(row.key.as_str());
            let hovered = matches!(ui.hit, Hit::Row(j) | Hit::Chevron(j) if j == i);
            let base = if selected { th.sel } else if hovered { th.hover } else { th.bg };
            if pass == 0 {
                g.fill(R::new(area.l, y, xs[lay.cols.len()].min(area.r), y + row_h), base);
                continue;
            }
            if pass == 2 && selected && ui.row_focus {
                g.unclip();
                g.with_clip(area, || g.frame(R::new(area.l, y, area.r, y + row_h), th.accent.readable_on(base)));
                g.clip(R::new(area.l, area.t, lay.pin.min(area.r), area.b));
            }
            for (i, &ci) in lay.cols.iter().enumerate().filter(|x| (x.0 == 0) == (pass == 2)) {
                let c = &cols[ci];
                let cell = R::new(xs[i], y, if i == 0 { lay.pin } else { xs[i + 1] }, y + row_h);
                if !g.shown(cell) {
                    continue;
                }
                let mut tc = th.text.readable_on(base);
                if let Some(Some((v, scale))) = row.heat.get(ci).filter(|_| !th.contrast) {
                    let ratio = (*v / *scale).clamp(0.0, 1.0);
                    if ratio >= 0.05 {
                        let a = 0.08 + 0.24 * ratio.sqrt() as f32;
                        let pill_c = if ratio >= 0.75 { th.warn } else { th.accent };
                        g.round_alpha(cell.inset(g.dp(2)), g.dp(8), pill_c, a, None);
                    } else if *v < 0.05 {
                        tc = th.dim.readable_on(base);
                    }
                }
                let text = row.cells.get(ci).map(String::as_str).unwrap_or("");
                let inner = R::new(cell.l + g.dp(space::COMPACT), cell.t, cell.r - g.dp(space::COMPACT), cell.b);
                if ci == 0 {
                    let mut x = inner.l + g.dp(space::TIGHT) + row.depth as i32 * g.px(22.0);
                    if matches!(page, Page::Processes | Page::Users) {
                        if row.expandable {
                            g.glyph(R::new(x - g.dp(space::TIGHT), y, x + g.px(14.0), y + row_h), if row.expanded { '\u{E70D}' } else { '\u{E76C}' }, th.dim.readable_on(base), true);
                        }
                        x += g.dp(space::GROUP);
                    }
                    if has_icon(page, row) {
                        let sz = g.dp(space::PANEL);
                        let ico = row.icon_path.as_deref().map_or(0, |p| d.res.icon(p));
                        if ico != 0 {
                            g.icon(ico, x, y + (row_h - sz) / 2, sz);
                        } else {
                            // Quiet monochrome vector glyph instead of loud repeated Windows generic executable icon
                            g.glyph(R::new(x, y, x + sz, y + row_h), '\u{E912}', th.dim.lerp(th.bg, 0.25), true);
                        }
                    }
                    g.text(R::new(cell.l + name_x(g, page, row), y, inner.r, y + row_h), text, Font::Compact, tc);
                } else if (page == Page::Processes && ci == cols.len() - 1 && row.sev > 0) || (page == Page::Startup && ci == 2 && row.sev > 0) || (page == Page::Rules && ci == 1 && row.sev > 0) {
                    let col = match row.sev {
                        3 => th.bad,
                        2 => th.warn,
                        _ => th.dim,
                    };
                    g.text(inner, text, Font::Compact, col.readable_on(base));
                } else if c.align == Align::Right {
                    g.text_right(inner, text, Font::Compact, tc);
                } else {
                    g.text(inner, text, Font::Compact, tc);
                }
            }
        }
        g.unclip();

        if ui.rows.is_empty() {
            let ticks = if page == Page::Startup { u32::from(d.startup.is_some()) } else { d.ticks }; // it has a reading of its own
            let msg = empty_table_msg(page, ticks, &ui.search);
            g.text_center(R::new(area.l, area.t + g.px(30.0), area.r, area.t + g.px(70.0)), msg, Font::Ui, th.dim);
        } else if lay.history_note.h() > 0 && g.shown(lay.history_note) {
            let note = t!(
                "История ещё собирается — со временем здесь появятся записи по минутам.",
                "App history is still accumulating — more intervals will appear over time.",
                uk: "Історія ще збирається — згодом тут з'являться записи за хвилинами."
            );
            g.text(lay.history_note, note, Font::Small, th.dim);
        }

        // полоса прокрутки
        draw_vbar(g, lay.vbar, ui.rows.len() as f64 * row_h as f64, ui.scroll, ui.drag.is_some() || ui.hit == Hit::VBar);
        crate::app::draw_bar(g, lay, ui.hscroll, ui.hdrag.is_some() || ui.hit == Hit::HBar);
    }

    // ---------------- «Что тормозит» ----------------
}

fn empty_table_msg(page: Page, ticks: u32, search: &str) -> &'static str {
    if !search.is_empty() {
        t!("Ничего не найдено", "Nothing found", ja: "見つかりません", pt: "Nada encontrado", zh: "未找到任何内容", es: "No se encontró nada", de: "Nichts gefunden", fr: "Aucun résultat", tr: "Bir şey bulunamadı", tw: "找不到任何項目", ko: "검색 결과가 없습니다", uk: "Нічого не знайдено", ar: "لم يتم العثور على شيء", pl: "Nic nie znaleziono")
    } else if ticks == 0 && matches!(page, Page::Processes | Page::Users | Page::Details | Page::Services | Page::Startup) {
        t!("Загрузка…", "Loading…", ja: "読み込み中…", pt: "Carregando…", zh: "加载中…", cs: "Načítání…", es: "Cargando…", de: "Wird geladen…", fr: "Chargement…", tr: "Yükleniyor…", tw: "載入中…", ko: "불러오는 중…", uk: "Завантаження…", ar: "جارٍ التحميل…", pl: "Ładowanie…")
    } else if page == Page::History {
        t!("История ещё собирается — записи появятся через минуту", "History is still accumulating — entries will appear shortly", uk: "Історія ще збирається — записи з'являться за хвилину")
    } else {
        t!("Нет данных", "No data", ar: "لا توجد بيانات", ja: "データなし", pt: "Sem dados", zh: "无数据", es: "Sin datos", de: "Keine Daten", fr: "Aucune donnée", tr: "Veri yok", tw: "無資料", uk: "Немає даних", pl: "Brak danych")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_table_msg_shows_loading_only_before_first_tick_on_live_pages() {
        for page in [Page::Processes, Page::Users, Page::Details, Page::Services, Page::Startup] {
            assert_eq!(empty_table_msg(page, 0, ""), "Загрузка…");
            assert_eq!(empty_table_msg(page, 1, ""), "Нет данных");
            assert_eq!(empty_table_msg(page, 0, "abc"), "Ничего не найдено");
            assert_eq!(empty_table_msg(page, 1, "abc"), "Ничего не найдено");
        }
        for page in [Page::Rules, Page::Boost] {
            assert_eq!(empty_table_msg(page, 0, ""), "Нет данных");
            assert_eq!(empty_table_msg(page, 1, ""), "Нет данных");
            assert_eq!(empty_table_msg(page, 0, "abc"), "Ничего не найдено");
        }
        assert!(empty_table_msg(Page::History, 0, "").contains("История"));
    }

    #[test]
    fn initial_frame_before_first_tick_builds_every_page_safely() {
        let d = Data::new(crate::store::Settings::default());
        assert_eq!(d.ticks, 0);
        let expanded = std::collections::HashSet::new();
        for page in [Page::Processes, Page::Users, Page::Details, Page::Services] {
            let ctx = BuildCtx { page, search: "", expanded: &expanded, sort: default_sort(page) };
            assert!(build_rows(&d, &ctx).is_empty(), "{page:?}");
        }
        let boost = BuildCtx { page: Page::Boost, search: "", expanded: &expanded, sort: default_sort(Page::Boost) };
        assert!(!build_rows(&d, &boost).is_empty());
        for page in [Page::Startup, Page::History, Page::Rules] {
            let ctx = BuildCtx { page, search: "", expanded: &expanded, sort: default_sort(page) };
            let _ = build_rows(&d, &ctx);
        }
        let items = crate::draw::perf_items(&d);
        assert!(items.len() >= 2);
        assert!(!d.hints().is_empty());
    }
}
