//! Fast in-memory file index across user folders and fixed drives (no admin or external indexer needed).
use super::{home, words, Hit};
use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{OnceLock, RwLock};
use std::time::Duration;

#[derive(Clone)]
struct Entry {
    name_lower: String,
    name: String,
    path: String,
    folder: bool,
    depth: u8,
}

static INDEX: OnceLock<RwLock<Vec<Entry>>> = OnceLock::new();
static STARTED: AtomicBool = AtomicBool::new(false);
static READY: AtomicBool = AtomicBool::new(false);

const MAX_ENTRIES: usize = 200_000;
const MAX_DEPTH: u8 = 8;

const SKIP_DIRS: [&str; 13] = [
    "windows",
    "programdata",
    "appdata",
    "$recycle.bin",
    "system volume information",
    "recovery",
    "node_modules",
    ".git",
    "__pycache__",
    "target",
    ".cargo",
    ".rustup",
    ".cache",
];

fn store() -> &'static RwLock<Vec<Entry>> {
    INDEX.get_or_init(|| RwLock::new(Vec::new()))
}

pub fn ready() -> bool {
    READY.load(Ordering::Relaxed)
}

pub fn warm() {
    if STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    let _ = store();
    crate::util::thread("file-index", move || loop {
        unsafe {
            let _ = windows::Win32::System::Threading::SetThreadPriority(
                windows::Win32::System::Threading::GetCurrentThread(),
                windows::Win32::System::Threading::THREAD_PRIORITY_BELOW_NORMAL,
            );
        }
        let mut entries = Vec::with_capacity(16_384);
        let user_home = home().map(|h| h.to_lowercase());
        if let Some(h) = home() {
            walk_bfs(Path::new(&h), &mut entries, None);
            if let Ok(mut w) = store().write() {
                *w = entries.clone();
            }
        }
        for disk in crate::stats::fixed() {
            if entries.len() >= MAX_ENTRIES {
                break;
            }
            let root = PathBuf::from(format!("{disk}:\\"));
            walk_bfs(&root, &mut entries, user_home.as_deref());
        }
        if let Ok(mut w) = store().write() {
            *w = entries;
        }
        READY.store(true, Ordering::Release);
        std::thread::sleep(Duration::from_secs(300));
    });
}

fn should_skip(name_lower: &str) -> bool {
    if name_lower.is_empty() || name_lower.starts_with('$') {
        return true;
    }
    SKIP_DIRS.contains(&name_lower)
}

fn walk_bfs(root: &Path, out: &mut Vec<Entry>, skip_prefix: Option<&str>) {
    let mut queue = VecDeque::new();
    queue.push_back((root.to_path_buf(), 0u8));
    while let Some((dir, depth)) = queue.pop_front() {
        if out.len() >= MAX_ENTRIES || depth > MAX_DEPTH {
            continue;
        }
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for item in rd.flatten() {
            if out.len() >= MAX_ENTRIES {
                break;
            }
            let name = item.file_name().to_string_lossy().into_owned();
            let name_lower = name.to_lowercase();
            let path = item.path();
            let path_str = path.to_string_lossy().into_owned();
            if let Some(prefix) = skip_prefix {
                if path_str.to_lowercase().starts_with(prefix) {
                    continue;
                }
            }
            let folder = item.file_type().map(|t| t.is_dir()).unwrap_or(false);
            if folder && should_skip(&name_lower) {
                continue;
            }
            out.push(Entry { name_lower, name, path: path_str, folder, depth });
            if folder && depth < MAX_DEPTH {
                queue.push_back((path, depth + 1));
            }
        }
    }
}

pub fn search(query: &str, max: usize) -> Vec<Hit> {
    warm();
    let terms: Vec<String> = words(query).map(|w| w.to_lowercase()).collect();
    if terms.is_empty() {
        return vec![];
    }
    let Ok(guard) = store().read() else { return vec![] };
    if guard.is_empty() {
        return vec![];
    }
    let first = &terms[0];
    let mut scored: Vec<(i32, usize)> = Vec::new();
    for (idx, e) in guard.iter().enumerate() {
        if !terms.iter().all(|t| e.name_lower.contains(t.as_str())) {
            continue;
        }
        let mut score = 20 - (e.depth as i32 * 2);
        if e.name_lower == *first {
            score += 100;
        } else if e.name_lower.starts_with(first.as_str()) {
            score += 50;
        }
        if e.folder {
            score += 5;
        }
        score -= (e.name_lower.len() as i32).min(40) / 4;
        scored.push((score, idx));
    }
    scored.sort_unstable_by(|a, b| b.0.cmp(&a.0).then_with(|| guard[a.1].name_lower.len().cmp(&guard[b.1].name_lower.len())));
    scored
        .into_iter()
        .take(max)
        .map(|(_, idx)| {
            let e = &guard[idx];
            Hit { name: e.name.clone(), path: e.path.clone(), folder: e.folder }
        })
        .collect()
}
