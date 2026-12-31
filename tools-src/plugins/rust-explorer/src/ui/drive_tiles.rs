//! This PC in the icon views: a drive is a tile with its icon, name, usage bar and free space, in every size Ctrl+wheel steps
//! through, as in Explorer. The list view knows a tile as one big (empty) picture plus the label's line, so its own hit
//! test, keyboard and scrolling work on whole tiles; the tile itself is painted here.
#![allow(unsafe_op_in_unsafe_fn)]
use super::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetFocus;

const PAD: i32 = 14; // from the card's edge to what is on it, and between the icon and the text
const TEXT_W: i32 = 240; // large card text and usage bar width
const TITLE_H: i32 = 22;
const BAR_H: i32 = 6;
const NOTE_H: i32 = 18;
const BAR_GAP: i32 = 5; // above and below the bar
const TEXT_H: i32 = TITLE_H + BAR_GAP + BAR_H + BAR_GAP + NOTE_H;
const DRIVE_CARD_H: i32 = 90;

/// The size of a tile with its margins, in logical pixels, and whether the text stands beside the icon or under it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Tile { pub(crate) w: i32, pub(crate) h: i32, pub(crate) icon: i32, pub(crate) beside: bool }

/// The tile for a picture size of the icon views (one of THUMB_SIZES).
pub(crate) fn tile(icon: i32) -> Tile {
    let beside = icon <= 96;
    let (w, h) = if beside { (icon + PAD + TEXT_W, icon.max(TEXT_H)) } else { (icon.max(TEXT_W), icon + PAD + TEXT_H) };
    Tile { w: w + 2 * (PAD + GRID_CARD_X), h: h + 2 * PAD + GRID_CARD_TOP + GRID_CARD_BOTTOM, icon, beside }
}

thread_local! {
    static IMAGES: Cell<isize> = const { Cell::new(0) }; // the empty image list that gives the tiles their size
    static DRIVE_CARDS: RefCell<Vec<(RECT, String)>> = const { RefCell::new(Vec::new()) };
    static DRIVE_HOT: Cell<isize> = const { Cell::new(-1) };
    static FREQ_CARDS: RefCell<Vec<(RECT, PathBuf)>> = const { RefCell::new(Vec::new()) };
    static FREQ_HOT: Cell<isize> = const { Cell::new(-1) };
}

fn freq_heading() -> &'static str {
    t!("Частые папки", "Frequent folders", uk: "Часті теки", de: "Häufige Ordner", fr: "Dossiers fréquents", es: "Carpetas frecuentes", pt: "Pastas frequentes", pl: "Częste foldery", ja: "よく使うフォルダー", zh: "常用文件夹", ko: "자주 쓰는 폴더", tr: "Sık kullanılan klasörler")
}

/// Returns `(index, root)` if `pt` (list client coordinates) lies on a Drive card.
pub(crate) fn drive_at(pt: POINT) -> Option<(usize, String)> {
    DRIVE_CARDS.with_borrow(|cards| {
        cards.iter().enumerate().find(|(_, (r, _))| inside(r, pt.x, pt.y)).map(|(i, (_, p))| (i, p.clone()))
    })
}

/// Returns `(index, path)` if `pt` (list client coordinates) lies on a Frequent folder card.
pub(crate) fn freq_at(pt: POINT) -> Option<(usize, PathBuf)> {
    FREQ_CARDS.with_borrow(|cards| {
        cards.iter().enumerate().find(|(_, (r, _))| inside(r, pt.x, pt.y)).map(|(i, (_, p))| (i, p.clone()))
    })
}

pub(crate) unsafe fn update_hot(list: HWND, pt: POINT) -> bool {
    let next_drive = drive_at(pt).map_or(-1, |(i, _)| i as isize);
    let old_drive = DRIVE_HOT.replace(next_drive);
    let next_freq = if next_drive >= 0 { -1 } else { freq_at(pt).map_or(-1, |(i, _)| i as isize) };
    let old_freq = FREQ_HOT.replace(next_freq);

    let mut changed = false;
    if old_drive != next_drive {
        changed = true;
        DRIVE_CARDS.with_borrow(|cards| {
            for idx in [old_drive, next_drive] {
                if idx >= 0 {
                    if let Some((r, _)) = cards.get(idx as usize) { InvalidateRect(list, r, 0); }
                }
            }
        });
    }
    if old_freq != next_freq {
        changed = true;
        FREQ_CARDS.with_borrow(|cards| {
            for idx in [old_freq, next_freq] {
                if idx >= 0 {
                    if let Some((r, _)) = cards.get(idx as usize) { InvalidateRect(list, r, 0); }
                }
            }
        });
    }
    changed
}

pub(crate) unsafe fn clear_hot(list: HWND) {
    let old_drive = DRIVE_HOT.replace(-1);
    if old_drive >= 0 {
        DRIVE_CARDS.with_borrow(|cards| {
            if let Some((r, _)) = cards.get(old_drive as usize) { InvalidateRect(list, r, 0); }
        });
    }
    let old_freq = FREQ_HOT.replace(-1);
    if old_freq >= 0 {
        FREQ_CARDS.with_borrow(|cards| {
            if let Some((r, _)) = cards.get(old_freq as usize) { InvalidateRect(list, r, 0); }
        });
    }
}

/// `list` shows This PC as tiles now.
pub(crate) fn on(list: HWND) -> bool {
    ST.with(|c| c.try_borrow().is_ok_and(|s| s.thumbs && s.main_list == list && this_pc(&s.dir))) && !searching()
}

/// Gives `list` cells sized so scrolling works smoothly while `draw()` aligns cards to the exact client width.
pub(crate) unsafe fn lay_out(list: HWND, line_h: i32) {
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(list, &mut cr);
    let g = pc_grid(cr.right.max(sc(600)));
    let new = ImageList_Create(g.drive_w.max(sc(200)), (g.drive_h - line_h).max(1), ILC_COLOR32, 1, 1) as isize;
    if new == 0 { return; }
    put(list, LVM_SETIMAGELIST, LVSIL_NORMAL as usize, new);
    let old = IMAGES.replace(new);
    if old != 0 { ImageList_Destroy(old as _); }
    put(list, LVM_SETICONSPACING, 0, (((g.drive_h + g.gap) as isize) << 16) | (g.drive_w + g.gap) as isize);
}

/// `list` shows something else again: it gets the pictures' image list back.
pub(crate) unsafe fn leave(list: HWND) {
    DRIVE_CARDS.with_borrow_mut(Vec::clear);
    DRIVE_HOT.set(-1);
    FREQ_CARDS.with_borrow_mut(Vec::clear);
    FREQ_HOT.set(-1);
    let il = IMAGES.replace(0);
    if il == 0 { return; }
    if put(list, LVM_GETIMAGELIST, LVSIL_NORMAL as usize, 0) == il {
        put(list, LVM_SETIMAGELIST, LVSIL_NORMAL as usize, ST.with_borrow(|s| s.himl));
    }
    ImageList_Destroy(il as _);
}

/// Usage bar colour: accent below 85 %, warm amber at 85–95 %, warm red-orange above 95 %.
fn bar_color(used: f32) -> u32 {
    if used >= 0.95 {
        winrust_common::style::rgb(239, 68, 68)
    } else if used >= 0.85 {
        winrust_common::style::rgb(245, 158, 11)
    } else {
        pal().accent
    }
}

/// The usage bar of a drive: accent normally, warm amber/coral once the drive nears full.
pub(crate) unsafe fn usage_bar(dc: HDC, bar: RECT, back: u32, (free, total): (u64, u64)) {
    let (h, used) = (bar.bottom - bar.top, 1.0 - free as f32 / total.max(1) as f32);
    fill(dc, bar, mix(back, pal().text, 0.12), h);
    let w = ((bar.right - bar.left) as f32 * used) as i32;
    fill(dc, rc(bar.left, bar.top, bar.left + w.max(h), bar.bottom), bar_color(used), h);
}

/// "56 GB free of 238 GB"
pub(crate) fn free_text((free, total): (u64, u64)) -> String {
    let gb = |b: u64| b as f64 / 1_073_741_824.0;
    // whole gigabytes would read "0 GB", or a number of four digits
    if free < 1 << 30 || !(10 << 30..1 << 40).contains(&total) {
        tf!("{} свободно из {}", "{} free of {}", ar: "{} حرة من {}", ja: "{} 空き / {}", pt: "{} livres de {}", zh: "{} 可用，共 {}", es: "{} libres de {}", de: "{} frei von {}", fr: "{} libres sur {}", tr: "{} boş / {}", tw: "可用 {}，共 {}", uk: "{} вільно з {}", pl: "{} wolne z {}", size_text(free), size_text(total))
    } else {
        tf!("Свободно {} ГБ из {} ГБ", "{} GB free of {} GB", ar: "{} GB حرة من {} GB", ja: "空き {} GB / {} GB", pt: "{} GB livres de {} GB", zh: "可用 {} GB，共 {} GB", es: "{} GB libres de {} GB", de: "{} GB frei von {} GB", fr: "{} Go libres sur {} Go", tr: "{} GB boş / {} GB", tw: "可用 {} GB，共 {} GB", uk: "Вільно {} ГБ із {} ГБ", pl: "{} GB wolne z {} GB", format!("{:.0}", gb(free)), format!("{:.0}", gb(total)))
    }
}

struct PcGrid {
    margin: i32,
    gap: i32,
    freq_cols: i32,
    col_w: i32,
    drive_cols: i32,
    drive_w: i32,
    drive_h: i32,
}

fn pc_grid(client_w: i32) -> PcGrid {
    let margin = sc(22);
    let gap = sc(12);
    let avail_w = (client_w - margin * 2).max(sc(200));
    let freq_cols = ((avail_w + gap) / (sc(215) + gap)).clamp(1, 4);
    let col_w = ((avail_w - gap * (freq_cols - 1)) / freq_cols).max(sc(150));
    let (drive_cols, drive_w) = if freq_cols >= 2 {
        (freq_cols / 2, col_w * 2 + gap)
    } else {
        (1, col_w)
    };
    PcGrid { margin, gap, freq_cols, col_w, drive_cols, drive_w, drive_h: sc(DRIVE_CARD_H) }
}

/// NM_CUSTOMDRAW of the list while it shows This PC cards.
pub(crate) unsafe fn draw(cd: &NMLVCUSTOMDRAW) -> LRESULT {
    let (dc, list) = (cd.nmcd.hdc, cd.nmcd.hdr.hwndFrom);
    match cd.nmcd.dwDrawStage {
        CDDS_PREPAINT => {
            let mut cr: RECT = std::mem::zeroed();
            GetClientRect(list, &mut cr);
            fill_rect_solid(dc, &cr, listbg());
            (CDRF_NOTIFYITEMDRAW | CDRF_NOTIFYPOSTPAINT) as isize
        }
        CDDS_ITEMPREPAINT => CDRF_SKIPDEFAULT as isize,
        CDDS_POSTPAINT => {
            let mut cr: RECT = std::mem::zeroed();
            GetClientRect(list, &mut cr);
            fill_rect_solid(dc, &cr, listbg());
            let mut origin = POINT::default();
            SendMessageW(list, LVM_GETORIGIN, 0, &mut origin as *mut _ as isize);
            let scroll_y = origin.y.max(0);
            let g = pc_grid(cr.right);
            let drives_bottom = draw_drives_grid(dc, list, cr, &g, scroll_y);
            draw_frequent_folders(dc, list, cr, &g, drives_bottom);
            if let Some(mr) = marquee_rect_for(list) { draw_marquee(dc, cr, mr); }
            CDRF_DODEFAULT as isize
        }
        _ => CDRF_DODEFAULT as isize,
    }
}

unsafe fn draw_drives_grid(dc: HDC, list: HWND, cr: RECT, g: &PcGrid, scroll_y: i32) -> i32 {
    let roots: Vec<String> = ST.with(|c| {
        c.try_borrow().ok().map_or_else(Vec::new, |st| {
            st.rows.iter().filter(|r| !r.hdr).map(|r| r.name.clone()).collect()
        })
    });
    if roots.is_empty() {
        DRIVE_CARDS.with_borrow_mut(Vec::clear);
        return g.margin - scroll_y;
    }
    let focus = GetFocus() == list;
    let hot = DRIVE_HOT.get();
    let mut cards = Vec::with_capacity(roots.len());
    let mut max_bottom = g.margin - scroll_y;

    for (idx, root) in roots.into_iter().enumerate() {
        let col = idx as i32 % g.drive_cols;
        let row = idx as i32 / g.drive_cols;
        let x = g.margin + col * (g.drive_w + g.gap);
        let y = g.margin - scroll_y + row * (g.drive_h + g.gap);
        let card = rc(x, y, x + g.drive_w, y + g.drive_h);
        max_bottom = max_bottom.max(card.bottom);
        if card.bottom > 0 && card.top < cr.bottom {
            let sel = SendMessageW(list, LVM_GETITEMSTATE, idx, (LVIS_SELECTED | LVIS_DROPHILITED) as isize) != 0;
            draw_drive_card(dc, card, &root, sel, hot == idx as isize, focus);
        }
        cards.push((card, root));
    }
    DRIVE_CARDS.with_borrow_mut(|dst| *dst = cards);
    max_bottom
}

unsafe fn draw_drive_card(dc: HDC, card: RECT, root: &str, sel: bool, hot: bool, focus: bool) {
    let Some((title, kind, cap)) = drive_info(root) else { return };
    let dkind = DRIVES.with_borrow(|d| d.iter().find(|d| d.root.eq_ignore_ascii_case(root)).map_or(SIID_DRIVEFIXED, |d| d.icon));
    let bg = if sel || hot { card_bg(sel, hot, focus) } else { mix(listbg(), pal().text, 0.045) };
    let border = if sel { pal().accent } else if hot { mix(pal().line, pal().accent, 0.55) } else { pal().line };
    fill(dc, card, border, sc(12));
    fill(dc, rc(card.left + 1, card.top + 1, card.right - 1, card.bottom - 1), bg, sc(11));
    if !sel {
        fill(dc, rc(card.left + sc(10), card.top + 1, card.right - sc(10), card.top + 2), mix(bg, pal().text, 0.07), 0);
    }

    let pad = sc(PAD);
    let px = sc(44);
    let mid = (card.top + card.bottom) / 2;
    draw_flat_drive(dc, card.left + pad, mid - px / 2, px, dkind, cap);

    let left = card.left + pad + px + sc(14);
    let right = card.right - pad;
    let text_h = sc(if cap.is_some() { TEXT_H } else { TITLE_H + NOTE_H });
    let mut y = mid - text_h / 2;
    let (f_name, f_note) = list_fonts();
    SetBkMode(dc, TRANSPARENT as i32);

    let old = SelectObject(dc, f_name as HFONT);
    let title_right = if let Some((free, total)) = cap {
        let used = (1.0 - free as f32 / total.max(1) as f32).clamp(0.0, 1.0);
        let pct = format!("{:.0}%", used * 100.0);
        SelectObject(dc, f_note as HFONT);
        let pw = label_width(dc, &pct) + sc(8);
        let pct_col = if used >= 0.85 { bar_color(used) } else { pal().dim };
        text(dc, &pct, rc(right - pw, y, right, y + sc(TITLE_H)), pct_col, DT_RIGHT);
        SelectObject(dc, f_name as HFONT);
        (right - pw).max(left)
    } else {
        right
    };
    text(dc, &title, rc(left, y, title_right, y + sc(TITLE_H)), pal().text, DT_LEFT);
    y += sc(TITLE_H);
    if let Some(cap) = cap {
        y += sc(BAR_GAP);
        usage_bar(dc, rc(left, y, right, y + sc(BAR_H)), bg, cap);
        y += sc(BAR_H + BAR_GAP);
    }
    SelectObject(dc, f_note as HFONT);
    text(dc, &cap.map_or_else(|| kind.to_string(), free_text), rc(left, y, right, y + sc(NOTE_H)), pal().dim, DT_LEFT);
    SelectObject(dc, old);
}

unsafe fn draw_frequent_folders(dc: HDC, _list: HWND, cr: RECT, g: &PcGrid, drives_bottom: i32) {
    let y0 = drives_bottom + sc(26);
    if y0 >= cr.bottom {
        FREQ_CARDS.with_borrow_mut(Vec::clear);
        return;
    }
    let folders = crate::folders::frequent(8);
    if folders.is_empty() {
        FREQ_CARDS.with_borrow_mut(Vec::clear);
        return;
    }
    let (f_head, f_note) = (kept_font(text_size::dip(12), 600, ui_face()) as HFONT, list_fonts().1 as HFONT);
    let f_name = list_fonts().0 as HFONT;
    SetBkMode(dc, TRANSPARENT as i32);
    let old = SelectObject(dc, f_head as HGDIOBJ);
    text(dc, &freq_heading().to_uppercase(), rc(g.margin, y0, cr.right - g.margin, y0 + sc(20)), pal().dim, DT_LEFT);

    let card_h = sc(58);
    let grid_y = y0 + sc(28);
    let hot = FREQ_HOT.get();
    let mut cards = Vec::with_capacity(folders.len());

    for (idx, path) in folders.into_iter().enumerate() {
        let col = idx as i32 % g.freq_cols;
        let row = idx as i32 / g.freq_cols;
        let x = g.margin + col * (g.col_w + g.gap);
        let y = grid_y + row * (card_h + g.gap);
        let card = rc(x, y, x + g.col_w, y + card_h);
        if y < cr.bottom && card.bottom > 0 {
            let is_hot = hot == idx as isize;
            let border = if is_hot { pal().accent } else { pal().line };
            let fill_c = mix(listbg(), pal().text, if is_hot { 0.095 } else { 0.045 });
            fill(dc, card, border, sc(10));
            fill(dc, rc(card.left + 1, card.top + 1, card.right - 1, card.bottom - 1), fill_c, sc(9));

            let icon_px = sc(30);
            draw_flat_folder(dc, card.left + sc(12), (card.top + card.bottom - icon_px) / 2, icon_px, labels::color(&path), false);

            let tx = card.left + sc(12) + icon_px + sc(12);
            let tr_right = card.right - sc(10);
            let name = nav_pins::localized_title(&path);
            let sub = path.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
            SelectObject(dc, f_name as HGDIOBJ);
            text(dc, &name, rc(tx, card.top + sc(9), tr_right, card.top + sc(30)), pal().text, DT_LEFT);
            SelectObject(dc, f_note as HGDIOBJ);
            text(dc, &sub, rc(tx, card.top + sc(30), tr_right, card.bottom - sc(8)), pal().dim, DT_LEFT | DT_PATH_ELLIPSIS);
        }
        cards.push((card, path));
    }
    SelectObject(dc, old);
    FREQ_CARDS.with_borrow_mut(|dst| *dst = cards);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_view_size_has_a_tile_that_holds_its_icon_and_text() {
        for size in THUMB_SIZES {
            let t = tile(size);
            let (w, h) = (t.w - 2 * (PAD + GRID_CARD_X), t.h - 2 * PAD - GRID_CARD_TOP - GRID_CARD_BOTTOM);
            let (need_w, need_h) = if t.beside { (size + PAD + TEXT_W, size.max(TEXT_H)) } else { (size.max(TEXT_W), size + PAD + TEXT_H) };
            assert!(w >= need_w && h >= need_h, "{size}: {t:?}");
        }
    }

    #[test]
    fn a_bigger_view_never_has_a_lower_tile() {
        assert!(THUMB_SIZES.windows(2).all(|s| tile(s[0]).h <= tile(s[1]).h));
        assert!(tile(96).beside && !tile(128).beside);
    }

    #[test]
    fn free_space_is_told_in_whole_gigabytes() {
        assert_eq!(free_text((60 << 30, 238 << 30)), "Свободно 60 ГБ из 238 ГБ");
        assert_eq!(free_text((300 << 30, 2 << 40)), "300.00 GB свободно из 2.00 TB");
    }
}
