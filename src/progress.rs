use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use crate::model::Progress;

/// What was read at startup, plus anything the learner needs to know about it.
pub struct Loaded {
    pub progress: Progress,
    pub notice: Option<String>,
    /// False when an unreadable file could not be moved aside. Saving would destroy it.
    pub can_save: bool,
}

pub fn progress_path() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("AzureCoach").join("progress.json")
}

pub fn load_from(path: &Path) -> Loaded {
    let reason = match fs::read(path) {
        Ok(bytes) => match serde_json::from_slice(&bytes) {
            Ok(progress) => {
                return Loaded {
                    progress,
                    notice: None,
                    can_save: true,
                }
            }
            Err(e) => format!("progress.json could not be read ({e})."),
        },
        Err(e) if e.kind() == ErrorKind::NotFound => {
            return match read_progress(&backup_path(path)) {
                Some(progress) => Loaded {
                    progress,
                    notice: Some("progress.json was missing, so the last backup was loaded.".into()),
                    can_save: true,
                },
                None => Loaded {
                    progress: Progress::default(),
                    notice: None,
                    can_save: true,
                },
            };
        }
        Err(e) => format!("progress.json could not be opened ({e})."),
    };

    let aside = aside_path(path);
    let moved = fs::rename(path, &aside).is_ok();
    let kept = if moved {
        format!("The damaged file was kept as {}.", file_name(&aside))
    } else {
        "It could not be moved aside, so nothing will be saved until you close the app and fix or move that file."
            .into()
    };
    let (progress, source) = match read_progress(&backup_path(path)) {
        Some(progress) => (progress, "The last backup was loaded."),
        None => (Progress::default(), "No usable backup was found, so this is a fresh start."),
    };
    Loaded {
        progress,
        notice: Some(format!("{reason} {source} {kept}")),
        can_save: moved,
    }
}

pub fn save_to(path: &Path, progress: &Progress) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(progress).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    let mut file = File::create(&tmp).map_err(|e| e.to_string())?;
    file.write_all(json.as_bytes()).map_err(|e| e.to_string())?;
    file.sync_all().map_err(|e| e.to_string())?;
    drop(file);
    // Only a readable file may replace the backup.
    if read_progress(path).is_some() {
        fs::copy(path, backup_path(path)).map_err(|e| e.to_string())?;
    }
    // rename replaces the old file in one step, so there is never a moment without one.
    fs::rename(&tmp, path).map_err(|e| e.to_string())
}

fn read_progress(path: &Path) -> Option<Progress> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

fn backup_path(path: &Path) -> PathBuf {
    path.with_extension("json.bak")
}

fn aside_path(path: &Path) -> PathBuf {
    path.with_extension(format!("json.damaged-{}", unix_seconds()))
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn unix_seconds() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// UTC day count since the Unix epoch, the same clock the streak uses.
pub fn unix_day() -> u64 {
    unix_seconds() / 86400
}

pub fn today() -> String {
    // Local date without extra crates: YYYY-MM-DD from Windows via PowerShell is heavy.
    // Use UTC date from system time; streak still works day to day.
    let days = unix_day();
    // Civil date from Unix day count (Howard Hinnant).
    let z = days as i64 + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}

pub fn bump_streak(progress: &mut Progress) {
    let today = today();
    if progress.last_study == today {
        return;
    }
    if progress.last_study.is_empty() {
        progress.streak = 1;
    } else if is_yesterday(&progress.last_study, &today) {
        progress.streak = progress.streak.saturating_add(1);
    } else {
        progress.streak = 1;
    }
    progress.last_study = today;
}

fn is_yesterday(prev: &str, today: &str) -> bool {
    parse_day(today)
        .zip(parse_day(prev))
        .map(|(t, p)| t == p + 1)
        .unwrap_or(false)
}

fn parse_day(s: &str) -> Option<i64> {
    let mut p = s.split('-');
    let y: i64 = p.next()?.parse().ok()?;
    let m: i64 = p.next()?.parse().ok()?;
    let d: i64 = p.next()?.parse().ok()?;
    Some(days_from_civil(y, m, d))
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let mp = if m > 2 { m - 3 } else { m + 9 } as u64;
    let doy = (153 * mp + 2) / 5 + d as u64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe as i64 - 719468
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh folder under the system temp dir, so tests never touch real progress.
    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("azure-coach-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir.join("progress.json")
    }

    fn with_xp(xp: u32) -> Progress {
        Progress {
            xp,
            ..Progress::default()
        }
    }

    #[test]
    fn first_run_starts_fresh_without_a_warning() {
        let loaded = load_from(&scratch("first-run"));
        assert!(loaded.notice.is_none());
        assert!(loaded.can_save);
        assert_eq!(loaded.progress.xp, 0);
    }

    #[test]
    fn save_replaces_the_file_and_keeps_the_previous_one() {
        let path = scratch("save");
        save_to(&path, &with_xp(10)).unwrap();
        save_to(&path, &with_xp(20)).unwrap();
        assert_eq!(load_from(&path).progress.xp, 20);
        assert_eq!(read_progress(&backup_path(&path)).unwrap().xp, 10);
    }

    #[test]
    fn damaged_file_falls_back_to_the_backup_and_is_kept() {
        let path = scratch("damaged");
        save_to(&path, &with_xp(10)).unwrap();
        save_to(&path, &with_xp(20)).unwrap();
        fs::write(&path, "{ not json").unwrap();

        let loaded = load_from(&path);
        assert_eq!(loaded.progress.xp, 10);
        assert!(loaded.can_save);
        assert!(loaded.notice.unwrap().contains("backup was loaded"));
        let kept = fs::read_dir(path.parent().unwrap())
            .unwrap()
            .filter_map(|e| e.ok())
            .any(|e| e.file_name().to_string_lossy().contains("damaged"));
        assert!(kept);

        save_to(&path, &loaded.progress).unwrap();
        assert_eq!(read_progress(&backup_path(&path)).unwrap().xp, 10);
    }

    #[test]
    fn damaged_file_without_a_backup_is_reported() {
        let path = scratch("no-backup");
        fs::write(&path, "").unwrap();
        let loaded = load_from(&path);
        assert!(loaded.notice.unwrap().contains("fresh start"));
    }

    #[test]
    fn a_damaged_file_never_replaces_the_backup() {
        let path = scratch("bad-current");
        save_to(&path, &with_xp(10)).unwrap();
        save_to(&path, &with_xp(20)).unwrap();
        fs::write(&path, "garbage").unwrap();
        save_to(&path, &with_xp(30)).unwrap();
        assert_eq!(read_progress(&backup_path(&path)).unwrap().xp, 10);
        assert_eq!(load_from(&path).progress.xp, 30);
    }

    #[test]
    fn an_old_progress_file_without_reviews_still_loads() {
        let path = scratch("old-reviews");
        fs::write(
            &path,
            r#"{
              "pass": 1,
              "current_lesson": "0.1",
              "current_step": 0,
              "completed": [],
              "xp": 40,
              "streak": 2,
              "last_study": "2026-01-01",
              "notes": [],
              "hints_used": 0,
              "badges": []
            }"#,
        )
        .unwrap();
        let loaded = load_from(&path);
        assert!(loaded.notice.is_none());
        assert_eq!(loaded.progress.xp, 40);
        assert!(loaded.progress.reviews.is_empty());
    }
}
