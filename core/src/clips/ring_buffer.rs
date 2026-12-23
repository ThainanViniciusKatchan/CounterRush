use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering as AtomicOrdering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use windows_api::is_file_exclusively_unlocked;

use crate::clips::ClipError;

static STAGING_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SegmentMeta {
    pub path: PathBuf,
    pub index: u32,
    pub modified: SystemTime,
    pub size_bytes: u64,
    pub is_locked_for_write: bool,
}

pub fn parse_segment_index(file_name: &str) -> Option<u32> {
    let lower = file_name.to_ascii_lowercase();
    let stem = lower.strip_prefix("seg_")?.strip_suffix(".ts")?;
    if stem.is_empty() || !stem.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    stem.parse::<u32>().ok()
}

fn find_circular_oldest_rank(indices: &[u32], wrap_count: u32) -> Option<u32> {
    if indices.len() <= 1 || wrap_count == 0 {
        return None;
    }
    let mut sorted = indices.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    if sorted.len() <= 1 {
        return None;
    }

    let mut max_gap = 0u32;
    let mut oldest = sorted[0];

    for pair in sorted.windows(2) {
        let gap = pair[1].saturating_sub(pair[0]);
        if gap > max_gap {
            max_gap = gap;
            oldest = pair[1];
        }
    }

    let first = sorted[0];
    let last = *sorted.last()?;
    let wrap_gap = if wrap_count > last {
        (wrap_count - last).saturating_add(first)
    } else {
        1
    };
    if wrap_gap > max_gap {
        oldest = first;
    }

    Some(oldest)
}

fn compare_segments_chronological(
    a: &SegmentMeta,
    b: &SegmentMeta,
    wrap_oldest: Option<u32>,
    wrap_count: u32,
) -> Ordering {
    match a.modified.cmp(&b.modified) {
        Ordering::Equal => match wrap_oldest {
            Some(oldest) if wrap_count > 0 => {
                let rank = |idx: u32| {
                    if idx >= oldest {
                        idx - oldest
                    } else {
                        wrap_count.saturating_sub(oldest).saturating_add(idx)
                    }
                };
                rank(a.index).cmp(&rank(b.index))
            }
            _ => a.index.cmp(&b.index),
        },
        other => other,
    }
}

pub fn select_ordered_closed_segments(
    entries: &[SegmentMeta],
    now: SystemTime,
    settle_grace: Duration,
    recorder_active: bool,
    wrap_count: u32,
) -> Vec<SegmentMeta> {
    let any_entry_locked = entries.iter().any(|seg| seg.is_locked_for_write);
    let mut candidates: Vec<SegmentMeta> = entries
        .iter()
        .filter(|seg| seg.size_bytes > 0)
        .cloned()
        .collect();

    if candidates.is_empty() {
        return Vec::new();
    }

    let indices: Vec<u32> = candidates.iter().map(|s| s.index).collect();
    let wrap_oldest = find_circular_oldest_rank(&indices, wrap_count);
    candidates.sort_by(|a, b| compare_segments_chronological(a, b, wrap_oldest, wrap_count));

    let mut excluded_any_as_active = any_entry_locked;
    let mut ready = Vec::with_capacity(candidates.len());

    for seg in candidates {
        if seg.is_locked_for_write {
            excluded_any_as_active = true;
            continue;
        }
        if recorder_active {
            let is_too_fresh = match now.duration_since(seg.modified) {
                Ok(age) => age < settle_grace,
                Err(_) => true,
            };
            if is_too_fresh {
                excluded_any_as_active = true;
                continue;
            }
        }
        ready.push(seg);
    }

    if recorder_active && !excluded_any_as_active && !ready.is_empty() {
        ready.pop();
    }

    ready
}

pub fn select_segments_for_window(
    closed_ordered: &[SegmentMeta],
    window_start: SystemTime,
    window_end: SystemTime,
    segment_duration: Duration,
) -> Vec<SegmentMeta> {
    if closed_ordered.is_empty() {
        return Vec::new();
    }
    let seg_dur = segment_duration.max(Duration::from_secs(1));
    let filtered: Vec<SegmentMeta> = closed_ordered
        .iter()
        .filter(|seg| {
            let seg_end = seg.modified;
            let seg_start = seg_end.checked_sub(seg_dur).unwrap_or(UNIX_EPOCH);
            seg_end >= window_start && seg_start <= window_end
        })
        .cloned()
        .collect();

    if !filtered.is_empty() {
        return filtered;
    }

    let span = window_end
        .duration_since(window_start)
        .unwrap_or(seg_dur);
    let fallback_count = (span.as_secs_f64() / seg_dur.as_secs_f64()).ceil() as usize + 1;
    let start_idx = closed_ordered.len().saturating_sub(fallback_count.max(1));
    closed_ordered[start_idx..].to_vec()
}

#[derive(Debug)]
pub struct TempRemuxDir {
    path: PathBuf,
}

impl TempRemuxDir {
    pub fn create_inside(base_dir: &Path) -> Result<Self, ClipError> {
        std::fs::create_dir_all(base_dir)?;
        let epoch_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let seq = STAGING_SEQ.fetch_add(1, AtomicOrdering::Relaxed);
        let path = base_dir.join(format!(".remux_{epoch_ms}_{seq}"));
        std::fs::create_dir_all(&path)?;
        Ok(Self { path })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempRemuxDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

#[derive(Debug)]
pub struct StagedSegments {
    pub staging_dir: TempRemuxDir,
    pub ordered_segments: Vec<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct RingBuffer {
    buffer_dir: PathBuf,
    wrap_count: u32,
    settle_grace: Duration,
}

impl RingBuffer {
    pub fn new(buffer_dir: PathBuf, wrap_count: u32, settle_grace: Duration) -> Self {
        Self {
            buffer_dir,
            wrap_count,
            settle_grace,
        }
    }

    pub fn buffer_dir(&self) -> &Path {
        &self.buffer_dir
    }

    pub fn scan_segments(&self) -> Result<Vec<SegmentMeta>, ClipError> {
        if !self.buffer_dir.exists() {
            return Ok(Vec::new());
        }

        let mut segments = Vec::new();
        for entry in std::fs::read_dir(&self.buffer_dir)? {
            let entry = entry?;
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let file_name = entry.file_name();
            let Some(index) = parse_segment_index(&file_name.to_string_lossy()) else {
                continue;
            };
            let metadata = match entry.metadata() {
                Ok(m) => m,
                Err(_) => continue,
            };
            let modified = metadata.modified().unwrap_or(UNIX_EPOCH);
            let is_locked_for_write = !is_file_exclusively_unlocked(&path);
            segments.push(SegmentMeta {
                path,
                index,
                modified,
                size_bytes: metadata.len(),
                is_locked_for_write,
            });
        }

        Ok(segments)
    }

    pub fn wait_for_active_segment_close(&self, timeout: Duration, stop_flag: &AtomicBool) {
        let initial = match self.scan_segments() {
            Ok(segs) if !segs.is_empty() => segs,
            _ => return,
        };

        let wrap_oldest = {
            let indices: Vec<u32> = initial.iter().map(|s| s.index).collect();
            find_circular_oldest_rank(&indices, self.wrap_count)
        };
        let mut sorted = initial;
        sorted.sort_by(|a, b| compare_segments_chronological(a, b, wrap_oldest, self.wrap_count));
        let Some(target) = sorted.last().cloned() else {
            return;
        };

        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline && !stop_flag.load(AtomicOrdering::SeqCst) {
            let current = match self.scan_segments() {
                Ok(segs) => segs,
                Err(_) => break,
            };

            let rotated = current
                .iter()
                .any(|seg| seg.index != target.index && seg.modified > target.modified);
            if rotated {
                break;
            }

            if let Some(same) = current.iter().find(|seg| seg.index == target.index) {
                let age_ok = SystemTime::now()
                    .duration_since(same.modified)
                    .is_ok_and(|age| age >= self.settle_grace);
                if !same.is_locked_for_write && age_ok {
                    break;
                }
            }

            std::thread::sleep(Duration::from_millis(100));
        }
    }

    pub fn snapshot_ready_segments(&self, recorder_active: bool) -> Result<StagedSegments, ClipError> {
        self.snapshot_ready_segments_for_window(recorder_active, None, Duration::from_secs(5))
    }

    pub fn snapshot_ready_segments_for_window(
        &self,
        recorder_active: bool,
        window: Option<(SystemTime, SystemTime)>,
        segment_duration: Duration,
    ) -> Result<StagedSegments, ClipError> {
        let scanned = self.scan_segments()?;
        let closed = select_ordered_closed_segments(
            &scanned,
            SystemTime::now(),
            self.settle_grace,
            recorder_active,
            self.wrap_count,
        );

        let ordered = match window {
            Some((start, end)) => select_segments_for_window(&closed, start, end, segment_duration),
            None => closed,
        };

        if ordered.is_empty() {
            return Err(ClipError::NoReadySegments(self.buffer_dir.clone()));
        }

        let staging_dir = TempRemuxDir::create_inside(&self.buffer_dir)?;
        let mut staged_paths = Vec::with_capacity(ordered.len());

        for (order_idx, seg) in ordered.iter().enumerate() {
            let dst = staging_dir
                .path()
                .join(format!("{order_idx:03}_seg_{:03}.ts", seg.index));
            if std::fs::copy(&seg.path, &dst).is_ok() {
                staged_paths.push(dst);
            }
        }

        if staged_paths.is_empty() {
            return Err(ClipError::NoReadySegments(self.buffer_dir.clone()));
        }

        Ok(StagedSegments {
            staging_dir,
            ordered_segments: staged_paths,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn make_seg(index: u32, secs_ago: u64, size: u64, locked: bool, base: SystemTime) -> SegmentMeta {
        SegmentMeta {
            path: PathBuf::from(format!("seg_{index:03}.ts")),
            index,
            modified: base - Duration::from_secs(secs_ago),
            size_bytes: size,
            is_locked_for_write: locked,
        }
    }

    #[test]
    fn test_parse_segment_index() {
        assert_eq!(parse_segment_index("seg_000.ts"), Some(0));
        assert_eq!(parse_segment_index("seg_005.ts"), Some(5));
        assert_eq!(parse_segment_index("SEG_012.TS"), Some(12));
        assert_eq!(parse_segment_index("other.ts"), None);
        assert_eq!(parse_segment_index("seg_abc.ts"), None);
        assert_eq!(parse_segment_index("seg_001.mp4"), None);
    }

    #[test]
    fn test_circular_chronological_order_and_wrap_tiebreak() {
        let now = UNIX_EPOCH + Duration::from_secs(10_000);
        let entries = vec![
            make_seg(1, 10, 100, false, now),
            make_seg(4, 25, 100, false, now),
            make_seg(2, 5, 100, false, now),
            make_seg(0, 15, 100, false, now),
            make_seg(5, 20, 100, false, now),
        ];

        let ordered = select_ordered_closed_segments(
            &entries,
            now,
            Duration::from_millis(500),
            false,
            6,
        );
        let ids: Vec<u32> = ordered.iter().map(|s| s.index).collect();
        assert_eq!(ids, vec![4, 5, 0, 1, 2]);

        let tied = vec![
            make_seg(0, 10, 100, false, now),
            make_seg(1, 10, 100, false, now),
            make_seg(2, 10, 100, false, now),
            make_seg(4, 10, 100, false, now),
            make_seg(5, 10, 100, false, now),
        ];
        let tied_ordered = select_ordered_closed_segments(
            &tied,
            now,
            Duration::from_millis(500),
            false,
            6,
        );
        let tied_ids: Vec<u32> = tied_ordered.iter().map(|s| s.index).collect();
        assert_eq!(tied_ids, vec![4, 5, 0, 1, 2]);
    }

    #[test]
    fn test_select_segments_for_window_trims_to_pre_and_post_kill() {
        let now = UNIX_EPOCH + Duration::from_secs(10_000);
        let closed = vec![
            make_seg(0, 30, 100, false, now), // [now-35, now-30]
            make_seg(1, 25, 100, false, now), // [now-30, now-25]
            make_seg(2, 20, 100, false, now), // [now-25, now-20]
            make_seg(3, 15, 100, false, now), // [now-20, now-15]
            make_seg(4, 10, 100, false, now), // [now-15, now-10]
            make_seg(5, 5, 100, false, now),  // [now-10, now-5]
        ];

        let selected = select_segments_for_window(
            &closed,
            now - Duration::from_secs(18),
            now - Duration::from_secs(8),
            Duration::from_secs(5),
        );
        assert_eq!(selected.iter().map(|s| s.index).collect::<Vec<_>>(), vec![3, 4, 5]);
    }

    #[test]
    fn test_active_segment_protection_and_empty_filtering() {
        let now = UNIX_EPOCH + Duration::from_secs(10_000);
        let entries = vec![
            make_seg(0, 20, 0, false, now),
            make_seg(1, 15, 1024, false, now),
            make_seg(2, 10, 1024, false, now),
            make_seg(3, 1, 1024, true, now),
        ];

        let ready = select_ordered_closed_segments(
            &entries,
            now,
            Duration::from_millis(500),
            true,
            6,
        );
        assert_eq!(ready.iter().map(|s| s.index).collect::<Vec<_>>(), vec![1, 2]);

        let fresh_entries = vec![
            make_seg(1, 10, 1024, false, now),
            SegmentMeta {
                path: PathBuf::from("seg_002.ts"),
                index: 2,
                modified: now - Duration::from_millis(100),
                size_bytes: 1024,
                is_locked_for_write: false,
            },
        ];
        let ready_fresh = select_ordered_closed_segments(
            &fresh_entries,
            now,
            Duration::from_millis(500),
            true,
            6,
        );
        assert_eq!(ready_fresh.iter().map(|s| s.index).collect::<Vec<_>>(), vec![1]);

        let conservative = vec![
            make_seg(1, 15, 1024, false, now),
            make_seg(2, 10, 1024, false, now),
            make_seg(3, 5, 1024, false, now),
        ];
        let ready_conservative = select_ordered_closed_segments(
            &conservative,
            now,
            Duration::from_millis(500),
            true,
            6,
        );
        assert_eq!(
            ready_conservative.iter().map(|s| s.index).collect::<Vec<_>>(),
            vec![1, 2]
        );
    }

    #[test]
    fn test_snapshot_ignores_open_file_and_cleans_staging_on_drop() {
        let temp = tempfile::tempdir().unwrap();
        let buffer = RingBuffer::new(temp.path().to_path_buf(), 6, Duration::from_millis(10));

        std::fs::write(temp.path().join("seg_000.ts"), b"closed-segment-0").unwrap();
        std::fs::write(temp.path().join("seg_001.ts"), b"closed-segment-1").unwrap();
        std::thread::sleep(Duration::from_millis(25));

        let staging_path = {
            let mut active = std::fs::File::create(temp.path().join("seg_002.ts")).unwrap();
            active.write_all(b"still-writing").unwrap();
            active.flush().unwrap();

            let staged = buffer.snapshot_ready_segments(cfg!(windows)).unwrap();
            let path = staged.staging_dir.path().to_path_buf();
            assert!(path.exists());
            assert_eq!(staged.ordered_segments.len(), 2);
            assert!(staged
                .ordered_segments
                .iter()
                .all(|p| !p.to_string_lossy().contains("seg_002")));
            path
        };

        assert!(!staging_path.exists(), "TempRemuxDir deveria limpar pasta no Drop");
    }
}
