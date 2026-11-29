// In-memory Virtual Filesystem for WASM and headless test environments.
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

static VFS: Mutex<Option<HashMap<String, Vec<u8>>>> = Mutex::new(None);
static VFS_DIRS: Mutex<Option<Vec<String>>> = Mutex::new(None);
static DIRTY_USER: Mutex<Vec<String>> = Mutex::new(Vec::new());
static DOWNLOADS: Mutex<Vec<String>> = Mutex::new(Vec::new());

const USER_PREFIX: &str = "/user/";

fn norm(p: &Path) -> String {
    let raw = p.to_string_lossy().replace('\\', "/");
    let abs = raw.starts_with('/');
    let mut parts: Vec<&str> = Vec::new();
    for seg in raw.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    if abs {
        format!("/{}", parts.join("/"))
    } else {
        parts.join("/")
    }
}

fn mark_dirty(key: &str) {
    if key.starts_with(USER_PREFIX) {
        if let Ok(mut q) = DIRTY_USER.lock() {
            if !q.iter().any(|k| k == key) {
                q.push(key.to_string());
            }
        }
    }
}

pub fn write(path: impl AsRef<Path>, data: Vec<u8>) {
    let key = norm(path.as_ref());
    {
        let mut guard = VFS.lock().unwrap();
        let map = guard.get_or_insert_with(HashMap::new);
        map.insert(key.clone(), data);
    }
    mark_dirty(&key);
}

pub fn write_silent(path: impl AsRef<Path>, data: Vec<u8>) {
    let key = norm(path.as_ref());
    let mut guard = VFS.lock().unwrap();
    let map = guard.get_or_insert_with(HashMap::new);
    map.insert(key, data);
}

pub fn read_exact(path: impl AsRef<Path>) -> Option<Vec<u8>> {
    let key = norm(path.as_ref());
    let guard = VFS.lock().unwrap();
    let map = guard.as_ref()?;
    map.get(&key).cloned()
}

pub fn len_exact(path: impl AsRef<Path>) -> Option<u64> {
    let key = norm(path.as_ref());
    let guard = VFS.lock().unwrap();
    let map = guard.as_ref()?;
    map.get(&key).map(|v| v.len() as u64)
}

pub fn exists_exact(path: impl AsRef<Path>) -> bool {
    len_exact(path).is_some()
}

pub fn read(path: impl AsRef<Path>) -> Option<Vec<u8>> {
    let p = path.as_ref();
    let key = norm(p);
    let guard = VFS.lock().unwrap();
    let map = guard.as_ref()?;
    if let Some(data) = map.get(&key) {
        return Some(data.clone());
    }
    let key_lower = key.to_ascii_lowercase();
    for (k, v) in map.iter() {
        if k.to_ascii_lowercase() == key_lower {
            return Some(v.clone());
        }
    }
    if let Some(file_name) = p.file_name().and_then(|n| n.to_str()) {
        let fn_lower = file_name.to_ascii_lowercase();
        for (k, v) in map.iter() {
            if Path::new(k)
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.to_ascii_lowercase() == fn_lower)
            {
                return Some(v.clone());
            }
        }
    }
    None
}

pub fn len(path: impl AsRef<Path>) -> Option<u64> {
    let p = path.as_ref();
    let key = norm(p);
    let guard = VFS.lock().unwrap();
    let map = guard.as_ref()?;
    if let Some(data) = map.get(&key) {
        return Some(data.len() as u64);
    }
    let key_lower = key.to_ascii_lowercase();
    for (k, v) in map.iter() {
        if k.to_ascii_lowercase() == key_lower {
            return Some(v.len() as u64);
        }
    }
    if let Some(file_name) = p.file_name().and_then(|n| n.to_str()) {
        let fn_lower = file_name.to_ascii_lowercase();
        for (k, v) in map.iter() {
            if Path::new(k)
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.to_ascii_lowercase() == fn_lower)
            {
                return Some(v.len() as u64);
            }
        }
    }
    None
}

pub fn exists(path: impl AsRef<Path>) -> bool {
    len(path).is_some()
}

pub fn remove(path: impl AsRef<Path>) -> Option<Vec<u8>> {
    let key = norm(path.as_ref());
    let removed = {
        let mut guard = VFS.lock().unwrap();
        guard.as_mut()?.remove(&key)
    };
    if removed.is_some() {
        mark_dirty(&key);
    }
    removed
}

pub fn list() -> Vec<PathBuf> {
    let guard = VFS.lock().unwrap();
    guard.as_ref().map(|m| m.keys().map(PathBuf::from).collect()).unwrap_or_default()
}

pub fn take_dirty_user() -> Vec<String> {
    DIRTY_USER.lock().map(|mut q| std::mem::take(&mut *q)).unwrap_or_default()
}

pub fn queue_download(path: impl AsRef<Path>) {
    let key = norm(path.as_ref());
    if let Ok(mut q) = DOWNLOADS.lock() {
        q.push(key);
    }
}

pub fn take_downloads() -> Vec<String> {
    DOWNLOADS.lock().map(|mut q| std::mem::take(&mut *q)).unwrap_or_default()
}

fn dir_prefix(key: &str) -> String {
    if key.is_empty() {
        String::new()
    } else if key == "/" {
        "/".to_string()
    } else {
        format!("{}/", key.trim_end_matches('/'))
    }
}

fn default_dir(key: &str) -> bool {
    matches!(
        key,
        "" | "/" | "/user" | "/user/Lemon Studio" | "/user/Lemon Studio/Projects" | "/exports"
    )
}

pub fn is_dir(path: impl AsRef<Path>) -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    {
        path.as_ref().is_dir()
    }
    #[cfg(target_arch = "wasm32")]
    {
        let key = norm(path.as_ref());
        if default_dir(&key) {
            return true;
        }
        if let Ok(dirs) = VFS_DIRS.lock() {
            if dirs.as_ref().is_some_and(|v| v.iter().any(|d| d == &key)) {
                return true;
            }
        }
        let prefix = dir_prefix(&key);
        let guard = VFS.lock().unwrap();
        guard.as_ref().is_some_and(|m| {
            m.keys().any(|k| {
                if prefix.is_empty() {
                    !k.starts_with('/')
                } else {
                    k.starts_with(&prefix)
                }
            })
        })
    }
}

pub fn list_dir(dir: impl AsRef<Path>) -> Vec<(String, bool, u64)> {
    let key = norm(dir.as_ref());
    let prefix = dir_prefix(&key);
    let mut out: BTreeMap<String, (bool, u64)> = BTreeMap::new();
    let add_rel = |out: &mut BTreeMap<String, (bool, u64)>, rel: &str, force_dir: bool, size: u64| {
        if rel.is_empty() {
            return;
        }
        if let Some((sub, _)) = rel.split_once('/') {
            if !sub.is_empty() {
                out.insert(sub.to_string(), (true, 0));
            }
        } else if force_dir {
            out.insert(rel.to_string(), (true, 0));
        } else {
            out.entry(rel.to_string()).or_insert((false, size));
        }
    };
    if !prefix.is_empty() {
        for d in ["/user", "/user/Lemon Studio", "/user/Lemon Studio/Projects", "/exports"] {
            if let Some(rel) = d.strip_prefix(&prefix) {
                add_rel(&mut out, rel, true, 0);
            }
        }
        if let Ok(dirs) = VFS_DIRS.lock() {
            for d in dirs.iter().flatten() {
                if let Some(rel) = d.strip_prefix(&prefix) {
                    add_rel(&mut out, rel, true, 0);
                }
            }
        }
    }
    if let Ok(guard) = VFS.lock() {
        if let Some(map) = guard.as_ref() {
            for (k, v) in map {
                let rel = if prefix.is_empty() {
                    if k.starts_with('/') { continue; } else { k.as_str() }
                } else if let Some(r) = k.strip_prefix(&prefix) {
                    r
                } else {
                    continue;
                };
                add_rel(&mut out, rel, false, v.len() as u64);
            }
        }
    }
    out.into_iter().map(|(n, (d, s))| (n, d, s)).collect()
}

pub fn read_file(path: impl AsRef<Path>) -> std::io::Result<Vec<u8>> {
    #[cfg(target_arch = "wasm32")]
    {
        read(path.as_ref()).ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "not found in VFS"))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::fs::read(path)
    }
}

pub fn read_to_string(path: impl AsRef<Path>) -> std::io::Result<String> {
    #[cfg(target_arch = "wasm32")]
    {
        let b = read_exact(path.as_ref())
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "not found in VFS"))?;
        String::from_utf8(b).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::fs::read_to_string(path)
    }
}

pub fn write_file(path: impl AsRef<Path>, data: &[u8]) -> std::io::Result<()> {
    #[cfg(target_arch = "wasm32")]
    {
        write(path, data.to_vec());
        Ok(())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::fs::write(path, data)
    }
}

pub fn remove_file(path: impl AsRef<Path>) -> std::io::Result<()> {
    #[cfg(target_arch = "wasm32")]
    {
        remove(path)
            .map(|_| ())
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "not found in VFS"))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::fs::remove_file(path)
    }
}

pub fn create_dir_all(path: impl AsRef<Path>) -> std::io::Result<()> {
    #[cfg(target_arch = "wasm32")]
    {
        let key = norm(path.as_ref());
        if !key.is_empty() {
            if let Ok(mut dirs) = VFS_DIRS.lock() {
                let v = dirs.get_or_insert_with(Vec::new);
                if !v.iter().any(|d| d == &key) {
                    v.push(key);
                }
            }
        }
        Ok(())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::fs::create_dir_all(path)
    }
}
