//! PLAN-1135: ordered window queries over one listed directory.
//!
//! The gallery used to pull a whole directory (`list_directory`) and filter,
//! sort and slice it in the front end. This module keeps each directory
//! listing as an index and answers bounded windows from it: the authorization
//! and listing rules of [`super::list_directory`], then filter, then sort
//! (mtime with the listing's natural order as the tie-break), then the range.
//!
//! A snapshot is an opaque token binding one registration, one query and one
//! dataset version. The dataset version is the directory's modification time,
//! so a window request costs one `metadata` call and never a listing. A
//! snapshot from another registration, another query or an older version is
//! reported as `stale_snapshot`, and the caller re-reads without one.

use super::{PhotoEntry, display_title, list_directory, natural_key, sanitize_rel_dir};
use std::borrow::Cow;
use std::cmp::Reverse;
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};

/// Largest window one response carries.
pub const WINDOW_LIMIT_MAX: i64 = 64;
/// Longest accepted search text, in characters.
pub const SEARCH_MAX_CHARS: usize = 256;
/// Longest accepted snapshot token, in bytes.
pub const SNAPSHOT_MAX_BYTES: usize = 128;
/// Largest accepted absolute start.
pub const START_MAX: i64 = 10_000_000;
/// Directories whose index is remembered per registration.
pub const INDEX_CACHE_DIRECTORIES: usize = 8;
/// Search match lists remembered per directory index; the oldest goes first.
const MATCH_CACHE_ENTRIES: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    MtimeDesc,
    MtimeAsc,
}

impl Sort {
    /// `None` for anything but the two supported keys.
    pub fn parse(text: &str) -> Option<Sort> {
        match text {
            "mtime_desc" => Some(Sort::MtimeDesc),
            "mtime_asc" => Some(Sort::MtimeAsc),
            _ => None,
        }
    }

    fn tag(self) -> &'static str {
        match self {
            Sort::MtimeDesc => "desc",
            Sort::MtimeAsc => "asc",
        }
    }
}

/// Named outcome of a read. Every value but `Ok` comes back without items, so
/// a refusal never turns into a larger response.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowStatus {
    Ok,
    InvalidRange,
    Unauthorized,
    StaleSnapshot,
    Unavailable,
    NotFound,
}

impl WindowStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            WindowStatus::Ok => "ok",
            WindowStatus::InvalidRange => "invalid_range",
            WindowStatus::Unauthorized => "unauthorized",
            WindowStatus::StaleSnapshot => "stale_snapshot",
            WindowStatus::Unavailable => "unavailable",
            WindowStatus::NotFound => "not_found",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Query {
    /// Root-relative directory, `/`-separated; `""` is the root.
    pub dir: String,
    /// Case-insensitive substring of the display title; `""` matches all.
    pub search: String,
    pub sort: Sort,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowRequest {
    pub query: Query,
    /// Absolute position of the first item wanted.
    pub start: i64,
    pub limit: i64,
    /// Snapshot of an adopted dataset version; `None` reads the current one.
    pub snapshot: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhotoWindow {
    pub status: WindowStatus,
    /// Position of `items[0]`; the requested start when there are no items.
    pub start: usize,
    pub items: Vec<PhotoEntry>,
    /// Exact size of the filtered and sorted result.
    pub total: usize,
    pub has_more: bool,
    /// Empty unless `status` is `Ok`.
    pub snapshot: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhotoNeighbors {
    pub status: WindowStatus,
    /// Ids of the adjacent items; `None` at either end of the result.
    pub prev: Option<String>,
    pub next: Option<String>,
    /// Absolute position of `id` in the same ordered result.
    pub position: Option<usize>,
    pub total: usize,
    /// Empty unless `status` is `Ok` or `NotFound`.
    pub snapshot: String,
}

/// How many listings a service built and how many reads were answered from a
/// remembered index.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QueryStats {
    pub listings_built: u64,
    pub index_hits: u64,
}

/// One directory listing with its sorted positions.
struct PhotoIndex {
    version: String,
    /// In listing order.
    entries: Vec<PhotoEntry>,
    /// Positions into `entries`: mtime ascending, then mtime descending.
    order: [Vec<u32>; 2],
    by_id: HashMap<String, u32>,
    /// `(lower-cased search, ascending positions, descending positions)`,
    /// most recently used last.
    matches: Vec<(String, Vec<u32>, Vec<u32>)>,
}

impl PhotoIndex {
    fn build(root: &Path, dir: &str, version: String) -> io::Result<PhotoIndex> {
        let listing = list_directory(root, dir)?;
        let mut ascending: Vec<u32> = (0..listing.images.len() as u32).collect();
        // Stable on purpose: equal mtimes keep the listing order.
        ascending.sort_by_key(|&position| {
            let entry = &listing.images[position as usize];
            (entry.mtime, natural_key(&entry.relative_path))
        });
        let mut descending = ascending.clone();
        descending.sort_by_key(|&position| {
            let entry = &listing.images[position as usize];
            Reverse(entry.mtime)
        });
        let by_id = listing
            .images
            .iter()
            .enumerate()
            .map(|(position, entry)| (entry.id.clone(), position as u32))
            .collect();
        Ok(PhotoIndex {
            version,
            entries: listing.images,
            order: [ascending, descending],
            by_id,
            matches: Vec::new(),
        })
    }

    /// Positions of the items whose title contains `search`, in the order the
    /// query asks for. Each direction filters its own sorted positions, so
    /// equal mtimes keep the listing order in both.
    fn positions(&mut self, query: &Query) -> Cow<'_, [u32]> {
        let direction = match query.sort {
            Sort::MtimeAsc => 0,
            Sort::MtimeDesc => 1,
        };
        if query.search.is_empty() {
            return Cow::Borrowed(&self.order[direction]);
        }
        let lower = query.search.to_lowercase();
        if let Some(position) = self
            .matches
            .iter()
            .position(|(cached, _, _)| *cached == lower)
        {
            let cached = self.matches.remove(position);
            self.matches.push(cached);
        } else {
            let matches = |positions: &[u32]| {
                positions
                    .iter()
                    .copied()
                    .filter(|&position| {
                        display_title(&self.entries[position as usize].name)
                            .to_lowercase()
                            .contains(&lower)
                    })
                    .collect::<Vec<u32>>()
            };
            let (ascending, descending) = (matches(&self.order[0]), matches(&self.order[1]));
            if self.matches.len() == MATCH_CACHE_ENTRIES {
                self.matches.remove(0);
            }
            self.matches.push((lower, ascending, descending));
        }
        let (_, ascending, descending) = &self.matches.last().expect("just pushed");
        Cow::Borrowed(match direction {
            0 => ascending,
            _ => descending,
        })
    }
}

/// Directory indexes of one authorized root, least recently used first.
#[derive(Default)]
struct IndexCache {
    slots: Vec<(String, PhotoIndex)>,
}

impl IndexCache {
    fn get(&mut self, dir: &str) -> Option<&mut PhotoIndex> {
        let position = self.slots.iter().position(|(cached, _)| cached == dir)?;
        let slot = self.slots.remove(position);
        self.slots.push(slot);
        self.slots.last_mut().map(|(_, index)| index)
    }

    /// A rebuilt directory replaces its stale entry instead of queuing behind it.
    fn insert(&mut self, dir: String, index: PhotoIndex) -> &mut PhotoIndex {
        self.slots.retain(|(cached, _)| *cached != dir);
        if self.slots.len() >= INDEX_CACHE_DIRECTORIES {
            self.slots.remove(0);
        }
        self.slots.push((dir, index));
        &mut self.slots.last_mut().expect("just pushed").1
    }
}

/// Dataset version of a directory: its modification time. One `metadata`
/// call; adding, removing or renaming a direct child changes it. Rewriting a
/// file's bytes in place does not.
fn directory_version(dir: &Path) -> io::Result<String> {
    let modified = std::fs::metadata(dir)?.modified()?;
    let nanos = modified
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| since.as_nanos())
        .unwrap_or(0);
    Ok(format!("{nanos}"))
}

/// Window and neighbor reads for one authorized root.
pub struct PhotoQueryService {
    root: Option<PathBuf>,
    /// Tells this registration from any other in the process.
    nonce: [u8; 16],
    indexes: IndexCache,
    stats: QueryStats,
}

impl PhotoQueryService {
    /// `root` follows `resolve_root` semantics. `None` is an honest empty
    /// source and reads as `unavailable`.
    pub fn new(root: Option<PathBuf>) -> PhotoQueryService {
        PhotoQueryService {
            root,
            nonce: fastrand::u128(..).to_ne_bytes(),
            indexes: IndexCache::default(),
            stats: QueryStats::default(),
        }
    }

    pub fn stats(&self) -> QueryStats {
        self.stats
    }

    /// Forget every remembered index; the next read lists again.
    pub fn invalidate(&mut self) {
        self.indexes.slots.clear();
    }

    pub fn window(&mut self, request: &WindowRequest) -> PhotoWindow {
        let mut window = PhotoWindow {
            status: WindowStatus::Ok,
            start: request.start as usize,
            items: Vec::new(),
            total: 0,
            has_more: false,
            snapshot: String::new(),
        };
        if !(0..=START_MAX).contains(&request.start)
            || !(1..=WINDOW_LIMIT_MAX).contains(&request.limit)
        {
            window.status = WindowStatus::InvalidRange;
            return window;
        }
        let read = match self.read(&request.query) {
            Ok(read) => read,
            Err(status) => {
                window.status = status;
                return window;
            }
        };
        // An empty snapshot means the caller has not adopted a version yet.
        if request
            .snapshot
            .as_deref()
            .is_some_and(|snapshot| !snapshot.is_empty() && snapshot != read.snapshot)
        {
            window.status = WindowStatus::StaleSnapshot;
            return window;
        }
        let wanted: Vec<u32> = {
            let positions = read.index.positions(&request.query);
            window.total = positions.len();
            let start = window.start.min(window.total);
            let end = start
                .saturating_add(request.limit as usize)
                .min(window.total);
            window.has_more = end < window.total;
            positions[start..end].to_vec()
        };
        window.items = wanted
            .into_iter()
            .map(|position| read.index.entries[position as usize].clone())
            .collect();
        window.snapshot = read.snapshot;
        window
    }

    /// The items adjacent to `id` in the ordered result of `query`.
    pub fn neighbors(&mut self, query: &Query, id: &str) -> PhotoNeighbors {
        let mut neighbors = PhotoNeighbors {
            status: WindowStatus::Ok,
            prev: None,
            next: None,
            position: None,
            total: 0,
            snapshot: String::new(),
        };
        let read = match self.read(query) {
            Ok(read) => read,
            Err(status) => {
                neighbors.status = status;
                return neighbors;
            }
        };
        neighbors.snapshot = read.snapshot.clone();
        let Some(&entry) = read.index.by_id.get(id) else {
            neighbors.status = WindowStatus::NotFound;
            return neighbors;
        };
        // `(position, entry before, entry after)`; `None` when the filter removes `id`.
        let found = {
            let positions = read.index.positions(query);
            neighbors.total = positions.len();
            positions
                .iter()
                .position(|&candidate| candidate == entry)
                .map(|position| {
                    (
                        position,
                        position.checked_sub(1).map(|at| positions[at]),
                        Some(position + 1)
                            .filter(|&at| at < positions.len())
                            .map(|at| positions[at]),
                    )
                })
        };
        let Some((position, previous, following)) = found else {
            neighbors.status = WindowStatus::NotFound;
            return neighbors;
        };
        let entries = &read.index.entries;
        neighbors.prev = previous.map(|at| entries[at as usize].id.clone());
        neighbors.next = following.map(|at| entries[at as usize].id.clone());
        neighbors.position = Some(position);
        neighbors
    }

    /// Snapshot of `query` at `version` under this registration.
    fn snapshot(&self, query: &Query, version: &str) -> String {
        let mut hasher = blake3::Hasher::new();
        hasher.update(&self.nonce);
        if let Some(root) = &self.root {
            hasher.update(root.to_string_lossy().as_bytes());
        }
        for part in [
            query.dir.as_str(),
            &query.search.to_lowercase(),
            query.sort.tag(),
            version,
        ] {
            hasher.update(&[0]);
            hasher.update(part.as_bytes());
        }
        format!("v{version}.{}", &hasher.finalize().to_hex()[..32])
    }

    /// The index for the query's directory and the snapshot of the dataset
    /// version it was read at.
    fn read(&mut self, query: &Query) -> Result<Read<'_>, WindowStatus> {
        if let Some(status) = validate(query) {
            return Err(status);
        }
        let Some(root) = self.root.clone() else {
            return Err(WindowStatus::Unavailable);
        };
        let dir = sanitize_rel_dir(&query.dir).ok_or(WindowStatus::Unauthorized)?;
        let version =
            directory_version(&rel_to_dir(&root, &dir)).map_err(|error| refusal(error.kind()))?;
        let snapshot = self.snapshot(query, &version);
        let remembered = self
            .indexes
            .get(&dir)
            .is_some_and(|index| index.version == version);
        if remembered {
            self.stats.index_hits += 1;
            let index = self.indexes.get(&dir).expect("remembered above");
            return Ok(Read { index, snapshot });
        }
        // `list_directory` checks every segment and the canonical root again;
        // a directory that passed `metadata` but leaves the root stops here.
        let index =
            PhotoIndex::build(&root, &dir, version).map_err(|error| refusal(error.kind()))?;
        self.stats.listings_built += 1;
        let index = self.indexes.insert(dir, index);
        Ok(Read { index, snapshot })
    }
}

struct Read<'a> {
    index: &'a mut PhotoIndex,
    snapshot: String,
}

fn rel_to_dir(root: &Path, dir: &str) -> PathBuf {
    let mut path = root.to_path_buf();
    for part in dir.split('/').filter(|part| !part.is_empty()) {
        path.push(part);
    }
    path
}

fn refusal(kind: io::ErrorKind) -> WindowStatus {
    match kind {
        io::ErrorKind::NotFound
        | io::ErrorKind::PermissionDenied
        | io::ErrorKind::NotADirectory
        | io::ErrorKind::InvalidInput => WindowStatus::Unauthorized,
        _ => WindowStatus::Unavailable,
    }
}

/// Text limit shared by both reads. The range limits apply to windows only.
fn validate(query: &Query) -> Option<WindowStatus> {
    if query.search.chars().count() > SEARCH_MAX_CHARS {
        return Some(WindowStatus::InvalidRange);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG_1PX: &[u8] = &[
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F,
        0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00,
        0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49,
        0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];
    const BASE: u64 = 1_790_000_000;

    fn tmp_root(tag: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "p1135_{tag}_{}_{:016x}",
            std::process::id(),
            fastrand::u64(..)
        ));
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    /// Writes a 1x1 PNG with the given mtime, in seconds past the epoch.
    fn photo(path: &Path, mtime: u64) {
        std::fs::write(path, PNG_1PX).unwrap();
        let file = std::fs::OpenOptions::new().write(true).open(path).unwrap();
        file.set_times(
            std::fs::FileTimes::new()
                .set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(mtime)),
        )
        .unwrap();
    }

    /// NTFS updates a directory's modification time a little after a child
    /// is added; reads before that would see one more dataset version.
    fn settle(dir: &Path) {
        let mut previous = directory_version(dir).unwrap();
        for _ in 0..100 {
            std::thread::sleep(std::time::Duration::from_millis(20));
            let current = directory_version(dir).unwrap();
            if current == previous {
                return;
            }
            previous = current;
        }
        panic!("directory time never settled for {}", dir.display());
    }

    fn query(dir: &str, search: &str, sort: Sort) -> Query {
        Query {
            dir: dir.to_string(),
            search: search.to_string(),
            sort,
        }
    }

    fn window(
        service: &mut PhotoQueryService,
        query: Query,
        start: i64,
        limit: i64,
    ) -> PhotoWindow {
        service.window(&WindowRequest {
            query,
            start,
            limit,
            snapshot: None,
        })
    }

    fn names(window: &PhotoWindow) -> Vec<&str> {
        window
            .items
            .iter()
            .map(|entry| entry.name.as_str())
            .collect()
    }

    /// PLAN-1135 V-04, the service's own scale: what one directory of `count`
    /// photos costs on the first window (the listing and its index) and on
    /// every later one, and that the hot path does not depend on the size.
    /// Run with `--ignored`; the sizes are the acceptance sizes.
    fn scale(count: i64) {
        let root = tmp_root(&format!("scale{count}"));
        let built = std::time::Instant::now();
        for number in 1..=count {
            photo(
                &root.join(format!("img_{number:05}.png")),
                BASE + (number % 37) as u64,
            );
        }
        let fixture = built.elapsed();
        settle(&root);
        let mut service = PhotoQueryService::new(Some(root.clone()));
        let query = query("", "", Sort::MtimeDesc);

        // The first window: one listing, one index, then the range.
        let started = std::time::Instant::now();
        let first = window(&mut service, query.clone(), 0, 24);
        let cold = started.elapsed();
        assert_eq!(first.status, WindowStatus::Ok);
        assert_eq!(first.total, count as usize);
        assert_eq!(service.stats().listings_built, 1);

        // The same requests at every size: 50 windows that walk the whole
        // result (the first few, a jump far down, the tail) and 20 lookups of
        // neighbours, all under the adopted version.
        let mut fetched = Vec::new();
        let mut slowest = std::time::Duration::ZERO;
        let started = std::time::Instant::now();
        for step in 0..50 {
            let start = if step < 3 {
                step as i64 * 7
            } else {
                ((step as i64 - 3) * (count - 64) / 47).max(0)
            };
            let read = std::time::Instant::now();
            let page = service.window(&WindowRequest {
                query: query.clone(),
                start,
                limit: if step % 2 == 0 { 24 } else { 64 },
                snapshot: Some(first.snapshot.clone()),
            });
            slowest = slowest.max(read.elapsed());
            assert_eq!(page.status, WindowStatus::Ok, "window at {start}");
            assert_eq!(page.start, start as usize);
            fetched.push((start, page.items.len()));
        }
        let mut neighbours = Vec::new();
        for step in 0..20 {
            // A photo of the first window, read under the current version.
            let read = std::time::Instant::now();
            let around = service.neighbors(&query, &first.items[step % first.items.len()].id);
            slowest = slowest.max(read.elapsed());
            assert_eq!(around.status, WindowStatus::Ok);
            neighbours.push((around.position, around.total));
        }
        let hot = started.elapsed();

        // No later read listed the directory again, and every one was served
        // from the index.
        // The hot path does not walk the directory: seventy reads cost a
        // small share of the one cold read.
        assert!(
            hot * 20 < cold,
            "seventy hot reads {hot:?} vs the cold read {cold:?}"
        );
        let stats = service.stats();
        assert_eq!(
            stats.listings_built, 1,
            "one listing for the whole walk: {stats:?}"
        );
        assert_eq!(
            stats.index_hits, 70,
            "each later read hit the index: {stats:?}"
        );
        // A response never carries more than its limit asks for.
        assert!(fetched.iter().all(|(_, items)| *items <= 64));
        // The step-0 window asks 24, the step-1 window 64: each gets what it asks.
        assert_eq!((fetched[0].1, fetched[1].1), (24, 64));
        eprintln!(
            "P1135_SCALE count={count} fixture={fixture:?} cold_first_window={cold:?} \
             hot_70_reads={hot:?} slowest_single_read={slowest:?} fetched={fetched:?} \
             neighbours={neighbours:?}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    #[ignore = "scale run (PLAN-1135 V-04): 1,000 photos; run with --ignored"]
    fn scale_one_thousand_photos() {
        scale(1_000);
    }

    #[test]
    #[ignore = "scale run (PLAN-1135 V-04): 10,000 photos; run with --ignored"]
    fn scale_ten_thousand_photos() {
        scale(10_000);
    }

    #[test]
    fn window_filters_sorts_then_slices() {
        let root = tmp_root("window");
        // 70 files: even numbers are "shot_", odd numbers "Trip_"; mtime grows with the number.
        for number in 1..=70 {
            let name = if number % 2 == 0 {
                format!("shot_{number:03}.png")
            } else {
                format!("Trip_{number:03}.PNG")
            };
            photo(&root.join(name), BASE + number);
        }
        let mut service = PhotoQueryService::new(Some(root.clone()));

        // Descending: the newest 64, one page short of the end.
        let page = window(&mut service, query("", "", Sort::MtimeDesc), 0, 64);
        assert_eq!(page.status, WindowStatus::Ok);
        assert_eq!(page.total, 70);
        assert!(page.has_more);
        assert_eq!(
            names(&page)[..4],
            [
                "shot_070.png",
                "Trip_069.PNG",
                "shot_068.png",
                "Trip_067.PNG"
            ]
        );
        assert_eq!(names(&page)[62..], ["shot_008.png", "Trip_007.PNG"]);

        // Ascending tail: the oldest ten, starting past the newest.
        let page = window(&mut service, query("", "", Sort::MtimeAsc), 60, 64);
        assert_eq!((page.total, page.has_more, page.start), (70, false, 60));
        assert_eq!(
            names(&page),
            [
                "Trip_061.PNG",
                "shot_062.png",
                "Trip_063.PNG",
                "shot_064.png",
                "Trip_065.PNG",
                "shot_066.png",
                "Trip_067.PNG",
                "shot_068.png",
                "Trip_069.PNG",
                "shot_070.png"
            ]
        );

        // The filter runs before the range: only the 35 "shot_" titles, newest first.
        let page = window(&mut service, query("", "SHOT", Sort::MtimeDesc), 0, 10);
        assert_eq!(
            (page.status, page.total, page.has_more),
            (WindowStatus::Ok, 35, true)
        );
        assert_eq!(
            names(&page),
            [
                "shot_070.png",
                "shot_068.png",
                "shot_066.png",
                "shot_064.png",
                "shot_062.png",
                "shot_060.png",
                "shot_058.png",
                "shot_056.png",
                "shot_054.png",
                "shot_052.png"
            ]
        );

        // A filter nothing matches is an empty, exact result.
        let page = window(
            &mut service,
            query("", "no such photo", Sort::MtimeAsc),
            0,
            12,
        );
        assert_eq!(
            (page.status, page.total, page.items.len()),
            (WindowStatus::Ok, 0, 0)
        );

        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn equal_mtimes_keep_the_listing_order_in_both_directions() {
        let root = tmp_root("ties");
        for name in ["s10.png", "s2.png", "s1.png", "b & (1).png"] {
            photo(&root.join(name), BASE);
        }
        let mut service = PhotoQueryService::new(Some(root.clone()));
        // Listing order is natural: "b & (1)", "s1", "s2", "s10".
        for sort in [Sort::MtimeAsc, Sort::MtimeDesc] {
            let page = window(&mut service, query("", "", sort), 0, 12);
            assert_eq!(
                names(&page),
                ["b & (1).png", "s1.png", "s2.png", "s10.png"],
                "{sort:?}"
            );
        }
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn refusals_are_named_and_carry_no_items() {
        let root = tmp_root("refuse");
        photo(&root.join("a.png"), BASE);
        let mut service = PhotoQueryService::new(Some(root.clone()));
        for (start, limit) in [(-1, 12), (0, 0), (0, 65), (10_000_001, 12)] {
            let page = window(&mut service, query("", "", Sort::MtimeDesc), start, limit);
            assert_eq!(
                (page.status, page.items.len()),
                (WindowStatus::InvalidRange, 0),
                "start={start} limit={limit}"
            );
        }
        let long = "x".repeat(SEARCH_MAX_CHARS + 1);
        let page = window(&mut service, query("", &long, Sort::MtimeDesc), 0, 12);
        assert_eq!(page.status, WindowStatus::InvalidRange);
        for dir in ["..", "a/../b", "C:/Windows", "missing", "/absolute"] {
            let page = window(&mut service, query(dir, "", Sort::MtimeDesc), 0, 12);
            assert_eq!(
                (page.status, page.items.len()),
                (WindowStatus::Unauthorized, 0),
                "dir={dir:?}"
            );
            let neighbors = service.neighbors(&query(dir, "", Sort::MtimeDesc), "");
            assert_eq!(neighbors.status, WindowStatus::Unauthorized, "dir={dir:?}");
        }
        // No authorized root is an honest empty source.
        let mut rootless = PhotoQueryService::new(None);
        let page = window(&mut rootless, query("", "", Sort::MtimeDesc), 0, 12);
        assert_eq!((page.status, page.total), (WindowStatus::Unavailable, 0));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn snapshot_binds_registration_query_and_version() {
        let root = tmp_root("snapshot");
        photo(&root.join("a.png"), BASE);
        photo(&root.join("b.png"), BASE + 1);
        settle(&root);
        let mut service = PhotoQueryService::new(Some(root.clone()));
        let first = window(&mut service, query("", "", Sort::MtimeDesc), 0, 1);
        let snapshot = first.snapshot.clone();
        assert!(snapshot.starts_with('v') && snapshot.len() <= SNAPSHOT_MAX_BYTES);

        // The same snapshot reads on: no refusal, no second listing.
        let next = service.window(&WindowRequest {
            query: query("", "", Sort::MtimeDesc),
            start: 1,
            limit: 1,
            snapshot: Some(snapshot.clone()),
        });
        assert_eq!(next.status, WindowStatus::Ok);
        assert_eq!(names(&next), ["a.png"]);
        assert_eq!(service.stats().listings_built, 1);

        // Another query, another sort, another registration, a malformed token.
        for (other, token) in [
            (query("", "a", Sort::MtimeDesc), snapshot.clone()),
            (query("", "", Sort::MtimeAsc), snapshot.clone()),
            (
                query("", "", Sort::MtimeDesc),
                "v1.not-a-snapshot".to_string(),
            ),
            (
                query("", "", Sort::MtimeDesc),
                "x".repeat(SNAPSHOT_MAX_BYTES + 1),
            ),
        ] {
            let page = service.window(&WindowRequest {
                query: other,
                start: 0,
                limit: 1,
                snapshot: Some(token),
            });
            assert_eq!(
                (page.status, page.items.len()),
                (WindowStatus::StaleSnapshot, 0)
            );
        }
        let mut other_registration = PhotoQueryService::new(Some(root.clone()));
        let page = other_registration.window(&WindowRequest {
            query: query("", "", Sort::MtimeDesc),
            start: 0,
            limit: 1,
            snapshot: Some(snapshot.clone()),
        });
        assert_eq!(
            page.status,
            WindowStatus::StaleSnapshot,
            "a snapshot never crosses registrations"
        );

        // A changed directory retires the snapshot; reading without one adopts the new version.
        photo(&root.join("c.png"), BASE + 2);
        settle(&root);
        let page = service.window(&WindowRequest {
            query: query("", "", Sort::MtimeDesc),
            start: 0,
            limit: 1,
            snapshot: Some(snapshot),
        });
        assert_eq!(page.status, WindowStatus::StaleSnapshot);
        let fresh = window(&mut service, query("", "", Sort::MtimeDesc), 0, 12);
        assert_eq!(
            (fresh.status, fresh.total, names(&fresh)[0]),
            (WindowStatus::Ok, 3, "c.png")
        );
        assert_eq!(service.stats().listings_built, 2);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn hot_reads_never_relist_and_old_directories_are_evicted() {
        let root = tmp_root("hot");
        for number in 1..=20 {
            photo(&root.join(format!("p{number:02}.png")), BASE + number);
        }
        let mut service = PhotoQueryService::new(Some(root.clone()));
        for start in [0, 7, 14, 19, 3, 40] {
            window(&mut service, query("", "", Sort::MtimeDesc), start, 6);
            window(&mut service, query("", "p1", Sort::MtimeAsc), start, 6);
            let id = window(
                &mut service,
                query("", "", Sort::MtimeAsc),
                start.min(19),
                1,
            )
            .items[0]
                .id
                .clone();
            service.neighbors(&query("", "", Sort::MtimeAsc), &id);
        }
        let stats = service.stats();
        assert_eq!(
            stats.listings_built, 1,
            "one listing serves every later read"
        );
        assert_eq!(
            stats.index_hits, 23,
            "the first read builds, the other 23 hit"
        );

        // Nine directories, eight slots: the first directory lists again.
        for directory in 0..9 {
            let dir = root.join(format!("d{directory}"));
            std::fs::create_dir(&dir).unwrap();
            photo(&dir.join("only.png"), BASE + directory as u64);
        }
        let before = service.stats().listings_built;
        for directory in 0..9 {
            window(
                &mut service,
                query(&format!("d{directory}"), "", Sort::MtimeDesc),
                0,
                1,
            );
        }
        assert_eq!(service.stats().listings_built, before + 9);
        window(&mut service, query("d0", "", Sort::MtimeDesc), 0, 1);
        window(&mut service, query("d8", "", Sort::MtimeDesc), 0, 1);
        assert_eq!(
            service.stats().listings_built,
            before + 10,
            "d0 was evicted, d8 was not"
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn neighbors_walk_the_ordered_result() {
        let root = tmp_root("neighbors");
        for (name, mtime) in [
            ("one.png", 3),
            ("two.png", 1),
            ("three.png", 2),
            ("other.png", 9),
        ] {
            photo(&root.join(name), BASE + mtime);
        }
        let mut service = PhotoQueryService::new(Some(root.clone()));
        let ids: Vec<String> = window(&mut service, query("", "", Sort::MtimeAsc), 0, 12)
            .items
            .iter()
            .map(|entry| entry.id.clone())
            .collect();
        // Ascending: two(1), three(2), one(3), other(9).
        for (at, (prev, next)) in [
            (0usize, (None, Some(1usize))),
            (2, (Some(1), Some(3))),
            (3, (Some(2), None)),
        ] {
            let neighbors = service.neighbors(&query("", "", Sort::MtimeAsc), &ids[at]);
            assert_eq!(
                (neighbors.status, neighbors.position, neighbors.total),
                (WindowStatus::Ok, Some(at), 4)
            );
            assert_eq!(
                (neighbors.prev.as_deref(), neighbors.next.as_deref()),
                (
                    prev.map(|at| ids[at].as_str()),
                    next.map(|at| ids[at].as_str())
                )
            );
        }
        // Unknown ids and ids the filter removes are not found; the total still counts the result.
        assert_eq!(
            service
                .neighbors(&query("", "", Sort::MtimeAsc), "deadbeef")
                .status,
            WindowStatus::NotFound
        );
        let filtered = service.neighbors(&query("", "t", Sort::MtimeAsc), &ids[2]);
        assert_eq!(
            (filtered.status, filtered.total),
            (WindowStatus::NotFound, 3)
        );
        std::fs::remove_dir_all(&root).unwrap();
    }
}
