//! Painting the overview: its cards and every part in them.

use super::state::Disp;
use super::*;
use std::sync::Arc;

pub(crate) fn connected_text() -> &'static str {
    tr!("rust_settings.connected")
}

pub(crate) fn title() -> &'static str {
    winrust_common::t!("Обзор", "Overview", ar: "نظرة عامة", ja: "概要", pt: "Visão geral", zh: "概览", cs: "Přehled", es: "Resumen", de: "Übersicht", fr: "Aperçu", tr: "Genel bakış", tw: "概覽", ko: "개요", uk: "Огляд", pl: "Przegląd")
}

pub(crate) fn subtitle() -> String {
    let what = tr!("rust_settings.system_controls");
    DISP.with_borrow(|d| if d.name.is_empty() { what.into() } else { format!("{what} • {}", d.name) })
}

fn gb_unit() -> &'static str {
    winrust_common::t!("ГБ", "GB", ar: "GB", ja: "GB", pt: "GB", zh: "GB", cs: "GB", es: "GB", de: "GB", fr: "Go", tr: "GB", tw: "GB", ko: "GB", uk: "ГБ", pl: "GB")
}

/// "C: 338 of 476 ГБ used": how much of the drive is used, in one unit.
fn disk_text(letter: char, free: u64, total: u64) -> String {
    let gb = |b: u64| (b as f64 / (1u64 << 30) as f64).round() as u64;
    format!("{letter}: {}", drive_used_text(&gb(total.saturating_sub(free)).to_string(), &format!("{} {}", gb(total), gb_unit())))
}

fn format_check_date_with(iso: &str, today_iso: Option<&str>) -> String {
    if today_iso.is_some_and(|td| td == iso) {
        return winrust_common::t!("сегодня", "today", ar: "اليوم", ja: "今日", pt: "hoje", zh: "今天", cs: "dnes", es: "hoy", de: "heute", fr: "aujourd’hui", tr: "bugün", tw: "今天", ko: "오늘", uk: "сьогодні", pl: "dzisiaj").into();
    }
    let mut parts = iso.split('-');
    if let (Some(y), Some(m), Some(d), None) = (parts.next(), parts.next(), parts.next(), parts.next())
        && y.len() == 4 && m.len() == 2 && d.len() == 2
    {
        return format!("{d}.{m}.{y}");
    }
    iso.to_string()
}

fn format_check_date(iso: &str) -> String {
    let mut st = unsafe { std::mem::zeroed::<windows_sys::Win32::Foundation::SYSTEMTIME>() };
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut st) };
    let today = format!("{:04}-{:02}-{:02}", st.wYear, st.wMonth, st.wDay);
    format_check_date_with(iso, Some(&today))
}

pub(crate) unsafe fn paint(mem: HDC, a: &App, t: &Theme, cw: i32, ch: i32, scroll: i32, ink: &mut Ink) {
    let p = |v: i32| v * a.dpi / 96;
    let rd = |v: i32| if t.square { 0 } else { p(v) };
    let lay = geometry(cw, a.dpi);
    let (snap, d) = (SNAP.with_borrow(Arc::clone), DISP.with_borrow(Disp::clone));
    let (level, bt, wu) = (bright::level(), bt::state(), wu::state());
    let lit_k = fx::FX.with_borrow_mut(|f| f.row_hover(a.hover));
    let night = d.night.map(|on| fx::FX.with_borrow_mut(|f| f.knob(usize::MAX, on)));
    let on = |r: &RECT| place(r, cw, a.dpi, scroll);
    let visible = |r: &RECT| r.bottom > p(HEAD) && r.top < ch;
    let label = |page: usize, want: &dyn Fn(&Row) -> bool| {
        a.pages[page].rows.iter().find(|r| want(match r { Row::Hint(row, _) => row, _ => r })).and_then(find::label).unwrap_or_default()
    };
    let above = |r: RECT, dy: i32| RECT { top: r.top - p(dy), bottom: r.top - p(dy) + p(20), ..r };
    let icon = |_page: usize| if t.square { t.accent } else { mix(t.dim, t.fg, 0.72) };
    unsafe {
        glass::with_canvas(mem, |g| {
            for c in lay.cards.iter().map(on).filter(visible) {
                glass::card(g, c, t, rd(24));
            }
            for (i, (part, r)) in lay.parts.iter().enumerate() {
                let r = on(r);
                if !visible(&r) {
                    continue;
                }
                let lit = if a.hover == Some(i) { lit_k } else { 0.0 };
                let box_text = RECT { left: r.left + p(12), right: r.right - p(12), ..r };
                let row = above(r, 20);
                match *part {
                    Part::Title(page) => {
                        let name = match page {
                            NET_PAGE => tr!("rust_settings.network_devices"),
                            _ => &a.pages[page].title,
                        };
                        ink.icon(16.0, ICONS[page].0, RECT { right: r.left + p(18), ..r }, icon(page), DT_LEFT);
                        ink.bold(14.5, name, RECT { left: r.left + p(26), right: r.right - p(20), ..r }, t.fg, DT_LEFT);
                        ink.icon(11.0, "\u{E76C}", r, mix(t.dim, t.accent, lit), DT_RIGHT);
                    }
                    Part::Bright => {
                        glass::slider(g, r.left, r.right, (r.top + r.bottom) / 2, level, glass::blue(t), t, a.dpi);
                        ink.body(13.5, brightness_text(), row, mix(t.dim, t.fg, 0.6), DT_LEFT);
                        ink.bold(13.5, &percent_text(level), row, t.fg, DT_RIGHT);
                    }
                    Part::Vol => {
                        glass::slider(g, r.left, r.right, (r.top + r.bottom) / 2, snap.volume, glass::sound(t), t, a.dpi);
                        ink.body(13.5, label(1, &|r| matches!(r, Row::Slider(_, Dial::Sound(audio::Src::Out), ..))), row, mix(t.dim, t.fg, 0.6), DT_LEFT);
                        ink.bold(13.5, &percent_text(snap.volume), row, t.fg, DT_RIGHT);
                    }
                    Part::Scale | Part::Out => {
                        glass::field(g, r, t, rd(16), lit);
                        let (value, name) = if *part == Part::Out {
                            (snap.out.as_str(), label(1, &|r| matches!(r, Row::Cycle(_, _, Op::OutDev))))
                        } else {
                            (d.scale.as_str(), label(0, &|r| matches!(r, Row::Cycle(_, _, Op::Scale))))
                        };
                        ink.body(13.5, value, RECT { right: box_text.right - p(18), ..box_text }, t.fg, DT_LEFT);
                        ink.icon(11.0, "\u{E70D}", box_text, t.dim, DT_RIGHT);
                        let name_at = if *part == Part::Out { above(r, 24) } else { RECT { left: 2 * r.left - r.right, right: r.left - p(8), ..r } };
                        ink.body(13.5, name, name_at, mix(t.dim, t.fg, 0.6), DT_LEFT);
                    }
                    Part::Hz(k) => {
                        let hz = d.rates[d.segs[k]];
                        if k == 0 {
                            let band = RECT { right: r.left + p(lay.cards[lay.display_card].right - lay.cards[lay.display_card].left - 2 * PAD), ..r };
                            glass::field(g, band, t, rd(16), 0.0);
                            ink.body(13.5, label(0, &|r| matches!(r, Row::Cycle(_, _, Op::Hz))), above(band, 24), mix(t.dim, t.fg, 0.6), DT_LEFT);
                        } else {
                            glass::fill_rounded_on(g, RECT { left: r.left, right: r.left + 1, top: r.top + p(8), bottom: r.bottom - p(8) }, t.fg, 0.16, 0);
                        }
                        let cur = d.cur.is_some_and(|c| c.hz == hz);
                        let cell = RECT { left: r.left + p(2), top: r.top + p(2), right: r.right - p(2), bottom: r.bottom - p(2) };
                        if cur && t.themed {
                            glass::chosen(g, cell, t, rd(13));
                        } else if cur {
                            glass::field(g, cell, t, rd(13), 1.0);
                        } else {
                            glass::fill_rounded_on(g, cell, t.fg, 0.07 * lit, rd(13));
                        }
                        let s = format!("{hz} Hz");
                        if cur { ink.bold(13.5, &s, r, t.fg, DT_CENTER) } else { ink.body(13.5, &s, r, mix(t.dim, t.fg, 0.4), DT_CENTER) }
                    }
                    Part::Night => {
                        ink.body(13.5, label(0, &|r| matches!(r, Row::Switch(_, _, Op::Night))), r, t.fg, DT_LEFT);
                        glass::switch(g, r.right, (r.top + r.bottom) / 2, night, t, a.dpi, false);
                        glass::fill_rounded_on(g, RECT { top: r.bottom + p(8), bottom: r.bottom + p(8) + 1, ..r }, t.fg, 0.12, 0);
                    }
                    Part::Res => {
                        glass::fill_rounded_on(g, r, t.fg, 0.07 * lit, rd(16));
                        let text = d.cur.map_or("?".into(), |c| {
                            let best = d.best == Some((c.w, c.h));
                            format!("{} × {}{}", c.w, c.h, if best { tr!("rust_settings.recommended") } else { "" })
                        });
                        ink.body(13.5, &text, RECT { right: box_text.right - p(18), ..box_text }, t.fg, DT_LEFT);
                        ink.icon(11.0, "\u{E70D}", box_text, t.dim, DT_RIGHT);
                    }
                    Part::Disk => {
                        glass::field(g, r, t, rd(16), lit);
                        if let Some((letter, free, total)) = snap.disk.filter(|d| d.2 > 0) {
                            let used = (1.0 - free as f32 / total as f32).clamp(0.0, 1.0);
                            let pct = (used * 100.0).round() as u32;
                            let bar_col = if used >= 0.95 { rgb(239, 68, 68) } else if used >= 0.85 { rgb(245, 158, 11) } else { t.accent };
                            let pct_str = format!("{pct}%");
                            let pw = text_width(mem, a.fonts[3], &pct_str) + p(4);
                            let row_r = RECT { left: r.left + p(8), top: r.top + p(4), right: r.right - p(8) - pw, bottom: r.bottom - p(11) };
                            let pct_r = RECT { left: r.right - p(8) - pw, top: r.top + p(4), right: r.right - p(8), bottom: r.bottom - p(11) };
                            ink.body(11.5, &disk_text(letter, free, total), row_r, t.fg, DT_LEFT);
                            ink.body(11.5, &pct_str, pct_r, if used >= 0.85 { bar_col } else { t.dim }, DT_RIGHT);
                            let bar_r = RECT { left: r.left + p(8), top: r.bottom - p(9), right: r.right - p(8), bottom: r.bottom - p(4) };
                            let bh = bar_r.bottom - bar_r.top;
                            glass::fill_rounded_on(g, bar_r, t.fg, 0.12, rd(bh));
                            let fill_w = ((bar_r.right - bar_r.left) as f32 * used).round() as i32;
                            if fill_w > 0 {
                                glass::fill_rounded_on(g, RECT { right: bar_r.left + fill_w.max(bh), ..bar_r }, bar_col, 1.0, rd(bh));
                            }
                        }
                    }
                    Part::Power => {
                        glass::field(g, r, t, rd(16), lit);
                        ink.body(12.0, &snap.power, RECT { left: r.left + p(8), right: r.right - p(4), ..r }, mix(t.dim, t.fg, 0.6), DT_LEFT);
                    }
                    Part::Net | Part::Bt => {
                        let net = *part == Part::Net;
                        let no_bt = !net && bt.bt.is_none();
                        if no_bt {
                            glass::fill_rounded_on(g, r, mix(t.bg, t.fg, 0.04), 0.75 + 0.15 * lit, rd(16));
                            glass::outline(g, r, t.sep, 0.55 + 0.25 * lit, 1.0, rd(16));
                        } else {
                            glass::field(g, r, t, rd(16), lit);
                        }
                        let (glyph, text, dot) = if net {
                            match &snap.net {
                                Some(n) => (if n.wifi { "\u{E701}" } else { "\u{E839}" }, format!("{}: {}", if n.wifi { "Wi-Fi" } else { "Ethernet" }, n.name), Some(if n.good { t.online.unwrap_or(t.good) } else { sidebar::warn(t) })),
                                None => ("\u{E774}", tr!("rust_settings.not_connected_3").into(), Some(t.off)),
                            }
                        } else {
                            let on: Vec<&str> = bt.paired.iter().filter(|d| d.connected).map(|d| d.name.as_str()).collect();
                            let s = match bt.bt {
                                None => tr!("rust_settings.no_adapter").into(),
                                Some(true) if !on.is_empty() => on.join(", "),
                                Some(b) => security::on_label(b),
                            };
                            let dot = (!on.is_empty()).then_some(t.online.unwrap_or(t.good));
                            ("\u{E702}", format!("Bluetooth: {s}"), dot)
                        };
                        ink.icon(14.0, glyph, RECT { right: r.left + p(34), ..r }, if no_bt { t.dim } else { icon(if net { NET_PAGE } else { BT_PAGE }) }, DT_CENTER);
                        ink.body(13.5, &text, RECT { left: r.left + p(36), right: r.right - p(28), ..r }, if no_bt { t.dim } else { t.fg }, DT_LEFT);
                        if let Some(c) = dot {
                            let (x, y) = (r.right - p(18), (r.top + r.bottom) / 2);
                            glass::fill_rounded_on(g, RECT { left: x - p(4), top: y - p(4), right: x + p(4), bottom: y + p(4) }, c, 1.0, rd(8));
                        }
                    }
                    Part::Update => {
                        let none = wu.busy.is_none() && wu.found.as_ref().is_some_and(|f| wu::available(f) == 0);
                        let text = match (&wu.busy, &wu.found, &snap.checked) {
                            (None, None, Some(day)) => trf!("rust_settings.last_checked", format_check_date(day)),
                            _ => wu_status(&wu),
                        };
                        let r = RECT { right: (r.left + p(48) + text_width(mem, a.fonts[0], &text)).min(r.right), ..r };
                        glass::field(g, r, t, rd(16), lit);
                        ink.icon(14.0, if none { "\u{E73E}" } else { "\u{E895}" }, RECT { right: r.left + p(34), ..r }, icon(WU_PAGE), DT_CENTER);
                        ink.body(13.5, &text, RECT { left: r.left + p(36), right: r.right - p(4), ..r }, t.fg, DT_LEFT);
                    }
                    Part::Check => {
                        let s = tr!("rust_settings.check_now");
                        let r = RECT { left: (r.right - p(32) - text_width(mem, a.fonts[0], s)).max(r.left), ..r };
                        glass::field(g, r, t, rd(16), lit);
                        ink.body(13.5, s, r, if wu.busy.is_some() { t.dim } else { t.fg }, DT_CENTER);
                    }
                    Part::OpenSecurity => {
                        let s = winrust_common::t!("Открыть", "Open", ar: "فتح", ja: "開く", pt: "Abrir", zh: "打开", cs: "Otevřít", es: "Abrir", de: "Öffnen", fr: "Ouvrir", tr: "Aç", tw: "開啟", ko: "열기", uk: "Відкрити", pl: "Otwórz");
                        glass::field(g, r, t, rd(16), lit);
                        ink.body(13.0, s, r, t.fg, DT_CENTER);
                    }
                    Part::DismissNew => {
                        let s = whats_new::dismiss_label();
                        let btn = RECT { left: (r.right - p(24) - text_width(mem, a.fonts[0], s)).max(r.left), ..r };
                        glass::field(g, btn, t, rd(14), lit);
                        ink.body(12.5, s, btn, if lit > 0.0 { t.fg } else { t.dim }, DT_CENTER);
                    }
                    Part::NewItem(k) => {
                        if let Some(entry) = whats_new::active_entry(k) {
                            glass::field(g, r, t, rd(14), lit);
                            ink.icon(15.0, ICONS[entry.page].0, RECT { right: r.left + p(34), ..r }, icon(entry.page), DT_CENTER);
                            let chip = whats_new::new_chip_label();
                            let cw_chip = (text_width(mem, a.fonts[3], chip) + p(14)).min(p(72));
                            let chip_r = RECT { left: r.right - p(24) - cw_chip, top: r.top + p(9), right: r.right - p(24), bottom: r.bottom - p(9) };
                            let title_r = RECT { left: r.left + p(36), right: (chip_r.left - p(8)).max(r.left + p(36)), ..r };
                            ink.body(13.0, whats_new::entry_title(entry.target), title_r, t.fg, DT_LEFT);
                            if chip_r.left > r.left + p(52) {
                                glass::fill_rounded_on(g, chip_r, t.accent, if t.light { 0.16 } else { 0.24 }, rd(10));
                                ink.bold(11.0, chip, chip_r, t.accent, DT_CENTER);
                            }
                            ink.icon(11.0, "\u{E76C}", RECT { right: r.right - p(10), ..r }, mix(t.dim, t.accent, lit), DT_RIGHT);
                        }
                    }
                }
            }
            if let Some(c) = lay.sec_card.as_ref().map(on).filter(visible) {
                let wc = sidebar::warn(t);
                glass::fill_rounded_on(g, c, wc, 0.08, rd(24));
                glass::outline(g, c, wc, 0.35, 1.0, rd(24));
                ink.icon(16.0, "\u{E7BA}", RECT { left: c.left + p(PAD), right: c.left + p(PAD + 20), ..c }, wc, DT_LEFT);
                let bw = p(104).min((c.right - c.left - p(2 * PAD)) / 3).max(p(72));
                let text = snap.security_issue.as_deref().unwrap_or(tr!("rust_settings.action_needed"));
                ink.body(13.0, text, RECT { left: c.left + p(PAD + 28), right: c.right - p(PAD) - bw - p(10), ..c }, t.fg, DT_LEFT);
            }
            if let Some(c) = lay.new_card.as_ref().map(on).filter(visible) {
                let dw = p(128).min((c.right - c.left - p(2 * PAD)) / 3).max(p(48));
                let hr = RECT { left: c.left + p(PAD), top: c.top + p(8), right: c.right - p(PAD) - dw, bottom: c.top + p(36) };
                ink.icon(15.0, "\u{E734}", RECT { right: hr.left + p(18), ..hr }, t.accent, DT_LEFT);
                ink.bold(14.5, &whats_new::card_title(), RECT { left: hr.left + p(24), ..hr }, t.fg, DT_LEFT);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disk_text_includes_drive_letter_and_used_of_total() {
        let u = gb_unit();
        assert_eq!(disk_text('C', 190 << 30, 1862 << 30), format!("C: {}", drive_used_text("1672", &format!("1862 {u}"))));
        assert_eq!(disk_text('D', 600 << 30, 500 << 30), format!("D: {}", drive_used_text("0", &format!("500 {u}"))));
    }

    #[test]
    fn check_date_formats_today_or_dd_mm_yyyy() {
        assert_eq!(format_check_date_with("2026-12-31", Some("2026-12-31")), winrust_common::t!("сегодня", "today"));
        assert_eq!(format_check_date_with("2026-12-22", Some("2026-12-31")), "22.12.2026");
        assert_eq!(format_check_date_with("2026-01-05", None), "05.01.2026");
    }
}
