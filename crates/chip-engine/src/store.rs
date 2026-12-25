//! Projects on disk: `<root>/<id>/design.json`, numbered revisions beside it, and imported process files in `<root>/_pdk`.
use chip_core::sqc::{About, Sqc};
use chip_core::{valid_id, Design, Pdk};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug)]
pub enum StoreError {
    NotFound(String),
    Conflict(String),
    Bad(String),
    Io(String),
}
impl std::fmt::Display for StoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self { StoreError::NotFound(s) | StoreError::Conflict(s) | StoreError::Bad(s) | StoreError::Io(s) => write!(f, "{s}") }
    }
}
impl From<std::io::Error> for StoreError {
    fn from(e: std::io::Error) -> Self { StoreError::Io(e.to_string()) }
}
type R<T> = Result<T, StoreError>;

#[derive(Debug, Clone, Serialize)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub qubits: usize,
    pub components: usize,
    pub modified: u64,
    pub digest: String,
    pub revisions: usize,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Revision {
    pub number: usize,
    pub saved: u64,
    pub note: String,
    pub digest: String,
    pub design: Design,
}

pub struct Store {
    root: PathBuf,
    lock: Mutex<()>,
}
fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}
/// Write beside the target, then rename, so a crash never leaves half a file.
fn write(p: &Path, data: &[u8]) -> R<()> {
    let tmp = p.with_extension("tmp");
    let mut f = fs::File::create(&tmp)?;
    f.write_all(data)?;
    f.sync_all()?;
    drop(f);
    fs::rename(&tmp, p)?;
    Ok(())
}

impl Store {
    pub fn open(root: &Path) -> R<Store> {
        fs::create_dir_all(root.join("_pdk"))?;
        Ok(Store { root: root.into(), lock: Mutex::new(()) })
    }
    fn dir(&self, id: &str) -> R<PathBuf> {
        // ids become folder names, so nothing but the plain character set gets through
        if !valid_id(id) || id.starts_with('_') || id.starts_with('-') { return Err(StoreError::Bad(format!("'{id}' is not a valid project id"))); }
        Ok(self.root.join(id.to_lowercase()))
    }
    pub fn load(&self, id: &str) -> R<Design> {
        let s = fs::read_to_string(self.dir(id)?.join("design.json")).map_err(|_| StoreError::NotFound(format!("no project '{id}'")))?;
        Design::from_json(&s).map_err(|e| StoreError::Bad(e.to_string()))
    }
    /// `base` is the digest the caller started from; None means "create, must not exist yet".
    pub fn save(&self, d: &Design, base: Option<&str>) -> R<String> {
        d.validate().map_err(|e| StoreError::Bad(e.to_string()))?;
        let dir = self.dir(&d.project_id)?;
        let _g = self.lock.lock().unwrap();
        match (dir.join("design.json").exists(), base) {
            (true, None) => return Err(StoreError::Conflict(format!("a project named '{}' already exists", d.project_id))),
            (true, Some(b)) if self.load(&d.project_id)?.digest() != b => return Err(StoreError::Conflict("the project was changed in another window".into())),
            (false, Some(_)) => return Err(StoreError::NotFound(format!("no project '{}'", d.project_id))),
            _ => {}
        }
        fs::create_dir_all(&dir)?;
        write(&dir.join("design.json"), &serde_json::to_vec_pretty(d).unwrap())?;
        Ok(d.digest())
    }
    /// Background of a design, kept beside it so that it survives import and export.
    pub fn about(&self, id: &str) -> R<Option<About>> {
        Ok(fs::read(self.dir(id)?.join("about.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()))
    }
    pub fn set_about(&self, id: &str, a: &About) -> R<()> {
        self.load(id)?;
        write(&self.dir(id)?.join("about.json"), &serde_json::to_vec_pretty(a).unwrap())
    }
    /// The design as a self-contained file.
    pub fn file(&self, id: &str) -> R<Sqc> {
        let d = self.load(id)?;
        let p = self.process(&d.process.id, &d.process.revision)?;
        Ok(Sqc::new(d, Some(p), self.about(id)?))
    }
    /// Takes in a file: installs its process when it is new, and saves the design under a free name.
    pub fn import(&self, mut f: Sqc) -> R<String> {
        if let Some(p) = &f.process {
            match self.processes()?.iter().find(|x| x.id == p.id && x.revision == p.revision) {
                None => self.add_process(p)?,
                Some(x) if x.digest() != p.digest() => return Err(StoreError::Conflict(format!("the file brings a different version of process {} revision {} than the one installed here; give it a new revision", p.id, p.revision))),
                _ => {}
            }
        }
        self.process(&f.design.process.id, &f.design.process.revision)?;
        let stem: String = f.design.project_id.chars().take(56).collect();
        let mut n = 1;
        while self.dir(&f.design.project_id)?.exists() { n += 1; f.design.project_id = format!("{stem}-{n}"); }
        self.save(&f.design, None)?;
        if let Some(a) = &f.about { self.set_about(&f.design.project_id, a)?; }
        Ok(f.design.project_id)
    }
    pub fn revisions(&self, id: &str) -> R<Vec<Revision>> {
        let mut v: Vec<Revision> = match fs::read_dir(self.dir(id)?.join("revisions")) {
            Ok(r) => r.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "json")).filter_map(|e| serde_json::from_slice(&fs::read(e.path()).ok()?).ok()).collect(),
            Err(_) => vec![],
        };
        v.sort_by_key(|r| r.number);
        Ok(v)
    }
    pub fn commit(&self, id: &str, note: &str) -> R<Revision> {
        let design = self.load(id)?;
        let _g = self.lock.lock().unwrap();
        let old = self.revisions(id)?;
        if let Some(l) = old.last().filter(|l| l.digest == design.digest()) {
            return Err(StoreError::Conflict(format!("nothing changed since revision {}", l.number)));
        }
        let r = Revision { number: old.last().map_or(1, |l| l.number + 1), saved: now(), note: note.chars().take(200).collect(), digest: design.digest(), design };
        let dir = self.dir(id)?.join("revisions");
        fs::create_dir_all(&dir)?;
        write(&dir.join(format!("{:05}.json", r.number)), &serde_json::to_vec_pretty(&r).unwrap())?;
        Ok(r)
    }
    pub fn list(&self) -> R<Vec<Entry>> {
        let mut v: Vec<Entry> = fs::read_dir(&self.root)?.flatten().filter_map(|e| {
            let id = e.file_name().into_string().ok()?;
            let p = self.dir(&id).ok()?.join("design.json");
            let d = Design::from_json(&fs::read_to_string(&p).ok()?).ok()?;
            let modified = fs::metadata(&p).ok()?.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs();
            Some(Entry { name: d.name.clone(), qubits: d.components.iter().map(crate::devices::qubit_count).sum(), components: d.components.len(), modified, digest: d.digest(), revisions: fs::read_dir(self.root.join(&id).join("revisions")).map_or(0, |r| r.count()), id: d.project_id })
        }).collect();
        v.sort_by(|a, b| b.modified.cmp(&a.modified).then(a.id.cmp(&b.id)));
        Ok(v)
    }
    /// Deleted projects are moved to `_trash`, never erased.
    pub fn remove(&self, id: &str) -> R<()> {
        let dir = self.dir(id)?;
        if !dir.exists() { return Err(StoreError::NotFound(format!("no project '{id}'"))); }
        let _g = self.lock.lock().unwrap();
        let bin = self.root.join("_trash");
        fs::create_dir_all(&bin)?;
        let mut n = 0;
        let to = loop { let t = bin.join(format!("{}-{}-{n}", id.to_lowercase(), now())); if !t.exists() { break t; } n += 1; };
        fs::rename(dir, to)?;
        Ok(())
    }
    pub fn processes(&self) -> R<Vec<Pdk>> {
        let mut v = Pdk::bundled();
        v.extend(fs::read_dir(self.root.join("_pdk"))?.flatten().filter_map(|e| Pdk::from_json(&fs::read_to_string(e.path()).ok()?).ok()));
        Ok(v)
    }
    pub fn process(&self, id: &str, revision: &str) -> R<Pdk> {
        self.processes()?.into_iter().find(|p| p.id == id && p.revision == revision).ok_or_else(|| StoreError::NotFound(format!("process {id} revision {revision} is not installed")))
    }
    pub fn add_process(&self, p: &Pdk) -> R<()> {
        if self.processes()?.iter().any(|x| x.id == p.id && x.revision == p.revision) {
            return Err(StoreError::Conflict(format!("process {} revision {} is already installed; give changed files a new revision", p.id, p.revision)));
        }
        write(&self.root.join("_pdk").join(format!("{}@{}.json", p.id, p.revision)), &serde_json::to_vec_pretty(p).unwrap())
    }
}