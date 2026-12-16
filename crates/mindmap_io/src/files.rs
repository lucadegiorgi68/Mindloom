//! Files on this computer: safe writing, recent files and recovery copies.
use mindmap_core::MindMap;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// How many recent files are remembered.
pub const RECENT_MAX: usize = 10;

/// Writes a file completely next to the old one, then puts it in its place:
/// whatever goes wrong, the old file is never left half written.
pub fn write_file(path: &Path, contents: &str) -> Result<(), String> {
    let failed = |e: std::io::Error| format!("could not write {}: {e}", path.display());
    // A link keeps pointing to the file it names.
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let old = fs::metadata(&target).ok();
    if old.as_ref().is_some_and(|m| m.permissions().readonly()) {
        return Err(format!(
            "could not write {}: it is read only",
            path.display()
        ));
    }
    let temp = target.with_file_name(format!(".{}.{}.tmp", file_name(&target), unique()));
    let write = || -> std::io::Result<()> {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        f.write_all(contents.as_bytes())?;
        #[cfg(unix)]
        if let Some(m) = &old {
            f.set_permissions(m.permissions())?;
        }
        f.sync_all()?;
        drop(f);
        fs::rename(&temp, &target)
    };
    write().map_err(|e| {
        let _ = fs::remove_file(&temp);
        failed(e)
    })
}

/// A name no other running copy of the app uses.
fn unique() -> String {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let n = COUNT.fetch_add(1, Ordering::Relaxed);
    format!("{}-{nanos}-{n}", std::process::id())
}

/// Fingerprint of a file's contents (FNV 1a).
pub fn fingerprint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

pub fn file_name(path: &Path) -> String {
    path.file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

#[derive(Serialize, Deserialize)]
struct CopyFile {
    format: String,
    /// The user's file the map came from, with its fingerprint at that time.
    file: Option<PathBuf>,
    print: Option<u64>,
    title: String,
    /// Seconds since 1970.
    time: u64,
    /// The map, as it would be saved.
    map: String,
}

/// A map recovered after a crash.
pub struct Recovered {
    pub map: MindMap,
    pub file: Option<PathBuf>,
    pub print: Option<u64>,
}

/// What the user is told about a recovery copy.
pub struct CopyInfo {
    pub id: String,
    pub name: String,
    pub time: u64,
}

/// The app's own data folder. Each run has its recovery copy, and holds a lock
/// next to it for as long as it lives: the system drops the lock even after a
/// crash, so a copy whose lock is free belongs to nobody.
pub struct Store {
    dir: PathBuf,
    run: String,
    lock: Option<File>,
    /// Copies left by runs that are gone, with the lock that reserves them.
    claimed: BTreeMap<String, File>,
}

impl Store {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            run: unique(),
            lock: None,
            claimed: BTreeMap::new(),
        }
    }

    fn copies(&self) -> PathBuf {
        self.dir.join("recovery")
    }
    fn copy_path(&self, id: &str) -> PathBuf {
        self.copies().join(format!("{id}.json"))
    }
    fn lock_path(&self, id: &str) -> PathBuf {
        self.copies().join(format!("{id}.lock"))
    }

    /// Takes the lock of a run, unless that run is still alive.
    fn try_claim(&self, id: &str) -> Option<File> {
        let f = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.lock_path(id))
            .ok()?;
        f.try_lock().is_ok().then_some(f)
    }

    pub fn write_copy(
        &mut self,
        map: &MindMap,
        file: Option<&Path>,
        print: Option<u64>,
    ) -> Result<(), String> {
        fs::create_dir_all(self.copies())
            .map_err(|e| format!("could not write the recovery copy: {e}"))?;
        if self.lock.is_none() {
            let lock = self.try_claim(&self.run);
            self.lock = Some(lock.ok_or("could not write the recovery copy: no lock")?);
        }
        let copy = CopyFile {
            format: "mindloom-recovery".into(),
            file: file.map(Path::to_path_buf),
            print,
            title: map.nodes[&map.root].text.clone(),
            time: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_secs()),
            map: crate::to_json(map),
        };
        let data = serde_json::to_string(&copy).map_err(|e| e.to_string())?;
        write_file(&self.copy_path(&self.run), &data)
    }

    /// Removes the copy of this run, if there is one.
    pub fn drop_copy(&self) {
        let _ = fs::remove_file(self.copy_path(&self.run));
    }

    fn read_copy(&self, id: &str) -> Result<CopyFile, String> {
        let data = fs::read_to_string(self.copy_path(id)).map_err(|e| e.to_string())?;
        let copy: CopyFile = serde_json::from_str(&data).map_err(|e| e.to_string())?;
        if copy.format != "mindloom-recovery" {
            return Err("not a recovery copy".into());
        }
        Ok(copy)
    }

    /// The copies left by runs that are gone, newest first. They are reserved
    /// for this run from now on.
    pub fn orphans(&mut self) -> Vec<CopyInfo> {
        let Ok(entries) = fs::read_dir(self.copies()) else {
            return vec![];
        };
        let mut out = vec![];
        for path in entries.flatten().map(|e| e.path()) {
            let Some(id) = path.file_stem().map(|s| s.to_string_lossy().into_owned()) else {
                continue;
            };
            if id == self.run {
                continue;
            }
            match path.extension().and_then(|e| e.to_str()) {
                Some("json") => {
                    if !self.claimed.contains_key(&id) {
                        let Some(lock) = self.try_claim(&id) else {
                            continue;
                        };
                        self.claimed.insert(id.clone(), lock);
                    }
                    if let Ok(copy) = self.read_copy(&id) {
                        let title = copy.title.lines().next().unwrap_or("").to_string();
                        out.push(CopyInfo {
                            name: copy.file.as_deref().map_or(title, file_name),
                            time: copy.time,
                            id,
                        });
                    }
                }
                Some("lock") => self.sweep_lock(&id, &path),
                _ => {}
            }
        }
        out.sort_by(|a, b| b.time.cmp(&a.time).then_with(|| a.id.cmp(&b.id)));
        out
    }

    /// Removes the lock of a run that ended without leaving a copy. A recent
    /// one may belong to a run that is just starting.
    fn sweep_lock(&self, id: &str, path: &Path) {
        let old = fs::metadata(path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age > Duration::from_secs(60));
        if !old || self.claimed.contains_key(id) || self.copy_path(id).exists() {
            return;
        }
        if let Some(lock) = self.try_claim(id) {
            drop(lock);
            let _ = fs::remove_file(path);
        }
    }

    /// Reads a copy that `orphans` listed. It stays until `discard`.
    pub fn recover(&self, id: &str) -> Result<Recovered, String> {
        if !self.claimed.contains_key(id) {
            return Err("no such recovery copy".into());
        }
        let copy = self.read_copy(id)?;
        Ok(Recovered {
            map: crate::from_json(&copy.map)?,
            file: copy.file,
            print: copy.print,
        })
    }

    /// Removes a copy that `orphans` listed.
    pub fn discard(&mut self, id: &str) -> Result<(), String> {
        let lock = self.claimed.remove(id).ok_or("no such recovery copy")?;
        if let Err(e) = fs::remove_file(self.copy_path(id)) {
            self.claimed.insert(id.to_string(), lock);
            return Err(format!("could not remove the recovery copy: {e}"));
        }
        drop(lock);
        let _ = fs::remove_file(self.lock_path(id));
        Ok(())
    }

    fn recent_path(&self) -> PathBuf {
        self.dir.join("recent.json")
    }

    /// The files opened or saved last, newest first.
    pub fn recent(&self) -> Vec<PathBuf> {
        fs::read_to_string(self.recent_path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    /// The list is a convenience: a failure to write it is not reported.
    fn set_recent(&self, list: &[PathBuf]) {
        if fs::create_dir_all(&self.dir).is_ok() {
            if let Ok(data) = serde_json::to_string(list) {
                let _ = write_file(&self.recent_path(), &data);
            }
        }
    }

    pub fn add_recent(&self, path: &Path) {
        let mut list = self.recent();
        list.retain(|p| p != path);
        list.insert(0, path.to_path_buf());
        list.truncate(RECENT_MAX);
        self.set_recent(&list);
    }

    pub fn remove_recent(&self, path: &Path) {
        let mut list = self.recent();
        list.retain(|p| p != path);
        self.set_recent(&list);
    }

    pub fn clear_recent(&self) {
        self.set_recent(&[]);
    }
}
