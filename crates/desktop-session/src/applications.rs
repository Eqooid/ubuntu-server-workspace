//! Local Desktop Entry subset shared by discovery and supervisor revalidation.
use std::{
    collections::{BTreeMap, HashSet},
    env, fs,
    hash::{DefaultHasher, Hash, Hasher},
    io::Read,
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

pub const PATH: &str = "/usr/local/bin:/usr/bin:/bin";
pub const VARIABLES: [&str; 7] = [
    "HOME",
    "XDG_DATA_HOME",
    "XDG_DATA_DIRS",
    "XDG_CURRENT_DESKTOP",
    "LC_ALL",
    "LC_MESSAGES",
    "LANG",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Home,
    Terminal,
    Desktop(u64),
}

pub struct Item {
    pub action: Action,
    pub name: String,
    pub terms: String,
    pub icon: String,
}

pub struct Launch {
    pub program: PathBuf,
    pub args: Vec<String>,
}

pub struct Catalog {
    pub roots: Vec<PathBuf>,
    locales: Vec<String>,
    desktops: Vec<String>,
    uid: u32,
}

fn roots(home: Option<PathBuf>, data: Option<PathBuf>, dirs: &str) -> Vec<PathBuf> {
    let user = data.filter(|p| p.is_absolute()).or_else(|| {
        home.filter(|p| p.is_absolute())
            .map(|p| p.join(".local/share"))
    });
    let dirs = if dirs.is_empty() {
        "/usr/local/share:/usr/share"
    } else {
        dirs
    };
    user.into_iter()
        .chain(env::split_paths(dirs))
        .filter(|p| p.is_absolute() && p.as_os_str().len() <= 1024)
        .take(16)
        .collect()
}

fn locales(locale: &str) -> Vec<String> {
    let (locale, modifier) = locale.split_once('@').unwrap_or((locale, ""));
    let region = locale.split('.').next().unwrap_or("");
    let lang = region.split('_').next().unwrap_or("");
    let mut keys = Vec::new();
    for base in [region, lang] {
        if !modifier.is_empty() {
            keys.push(format!("{base}@{modifier}"))
        }
        keys.push(base.into());
    }
    keys.dedup();
    keys
}

impl Catalog {
    pub fn local() -> Self {
        let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
            .into_iter()
            .filter_map(|key| env::var(key).ok())
            .find(|v| !v.is_empty() && v.len() <= 128)
            .unwrap_or_default();
        let desktops = env::var("XDG_CURRENT_DESKTOP")
            .ok()
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "sway".into());
        Self {
            roots: roots(
                env::var_os("HOME").map(Into::into),
                env::var_os("XDG_DATA_HOME").map(Into::into),
                &env::var("XDG_DATA_DIRS").unwrap_or_default(),
            ),
            locales: locales(&locale),
            desktops: desktops
                .split(':')
                .filter(|s| !s.is_empty() && s.len() <= 64)
                .take(16)
                .map(str::to_owned)
                .collect(),
            uid: fs::metadata("/proc/self").map_or(0, |m| m.uid()),
        }
    }

    pub fn items(&self) -> Vec<Item> {
        let mut items = vec![Item {
            action: Action::Home,
            name: "Workspace Home".into(),
            terms: "desktop".into(),
            icon: String::new(),
        }];
        if foot_available() {
            items.push(Item {
                action: Action::Terminal,
                name: "Foot Terminal".into(),
                terms: "shell console".into(),
                icon: String::new(),
            });
        }
        self.scan(|item, _| {
            items.push(item);
            false
        });
        items
    }

    pub fn resolve(&self, key: u64) -> Option<Launch> {
        let mut found = None;
        self.scan(|item, launch| {
            if item.action == Action::Desktop(key) {
                found = Some(launch);
                true
            } else {
                false
            }
        });
        found
    }

    fn scan(&self, mut visit: impl FnMut(Item, Launch) -> bool) {
        let mut seen = HashSet::new();
        let mut budget = 4096;
        let mut remaining = 512;
        for root in &self.roots {
            let mut files = BTreeMap::new();
            // Fail closed at the traversal limit. Never expose lower priority
            // duplicates when a directory could only be partially indexed.
            if !collect(&root.join("applications"), "", 0, &mut budget, &mut files) {
                break;
            }
            for (id, path) in files {
                if !seen.insert(id) {
                    continue;
                }
                let Some((item, launch)) = self.entry(&path) else {
                    continue;
                };
                remaining -= 1;
                if visit(item, launch) || remaining == 0 {
                    return;
                }
            }
        }
    }

    fn trusted(&self, m: &fs::Metadata) -> bool {
        m.is_file() && (m.uid() == 0 || m.uid() == self.uid) && m.mode() & 0o6022 == 0
    }

    fn executable(&self, value: &str) -> Option<PathBuf> {
        if value.is_empty()
            || value.contains('=')
            || value.starts_with('-')
            || value.contains('/') && !value.starts_with('/')
        {
            return None;
        }
        env::split_paths(PATH)
            .map(|base| base.join(value))
            .find_map(|path| {
                let real = path.canonicalize().ok()?;
                let m = real.metadata().ok()?;
                let bit = if m.uid() == self.uid { 0o100 } else { 0o001 };
                (self.trusted(&m) && m.mode() & bit != 0).then_some(real)
            })
    }

    fn entry(&self, path: &Path) -> Option<(Item, Launch)> {
        const MAX: u64 = 65536;
        // Linux O_NONBLOCK | O_NOFOLLOW. Do not block on a substituted FIFO.
        let file = fs::OpenOptions::new()
            .read(true)
            .custom_flags(0o4000 | 0o400000)
            .open(path)
            .ok()?;
        let m = file.metadata().ok()?;
        if !self.trusted(&m) || m.len() > MAX {
            return None;
        }
        let mut text = String::new();
        file.take(MAX + 1).read_to_string(&mut text).ok()?;
        if text.len() > MAX as usize || text.contains('\0') {
            return None;
        }
        let mut lines = text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('#'));
        if lines.next()? != "[Desktop Entry]" {
            return None;
        }
        let mut fields = BTreeMap::new();
        for line in lines {
            if line.starts_with('[') {
                if !line.ends_with(']') || line == "[Desktop Entry]" {
                    return None;
                }
                break;
            }
            let (key, value) = line.split_once('=')?;
            let key = key.trim();
            if key.is_empty() || fields.len() >= 512 || fields.insert(key, value.trim()).is_some() {
                return None;
            }
        }
        let get = |key: &str| fields.get(key).copied();
        let flag = |key: &str| get(key).is_some_and(|s| s != "false");
        if get("Type")? != "Application"
            || flag("Hidden")
            || flag("NoDisplay")
            || flag("Terminal")
            || get("Path").is_some()
        {
            return None;
        }
        let applies = |list: &str| {
            list.split(';')
                .any(|id| self.desktops.iter().any(|d| d == id))
        };
        if get("OnlyShowIn").is_some_and(|v| !applies(v))
            || get("NotShowIn").is_some_and(applies)
            || get("OnlyShowIn").is_some() && get("NotShowIn").is_some()
        {
            return None;
        }
        if let Some(value) = get("TryExec") {
            self.executable(&unescape(value)?)?;
        }
        let localized = |key: &str| {
            let base = get(key).unwrap_or("");
            let raw = self
                .locales
                .iter()
                .find_map(|l| get(&format!("{key}[{l}]")))
                .unwrap_or(base);
            if base.is_empty() && !raw.is_empty() {
                return None;
            }
            unescape(raw)
        };
        let name = localized("Name")?;
        if name.trim().is_empty() || name.len() > 256 {
            return None;
        }
        let icon = localized("Icon")?;
        if icon.len() > 512 {
            return None;
        }
        let terms = format!(
            "{} {} {}",
            localized("GenericName")?,
            localized("Keywords")?,
            localized("Comment")?
        );
        let terms = terms.chars().take(384).collect();
        let (program, args) = exec(get("Exec")?, &name, &icon, path.to_str()?)?;
        let program = self.executable(&program)?;
        if matches!(
            program.file_name()?.to_str()?,
            "foot"
                | "footclient"
                | "workspace-home"
                | "workspace-shell"
                | "desktop-session"
                | "sh"
                | "bash"
                | "dash"
                | "zsh"
                | "env"
                | "sudo"
                | "pkexec"
        ) {
            return None;
        }
        // Stale-selection check only. Authorization comes from a complete new
        // discovery pass, never from the shell's hash or any supplied path.
        let mut hash = DefaultHasher::new();
        (path, &text, &program, &args, &name).hash(&mut hash);
        let action = Action::Desktop(hash.finish());
        let name =
            if ["workspace home", "foot terminal"].contains(&name.trim().to_lowercase().as_str()) {
                format!("External: {name}")
            } else {
                name
            };
        Some((
            Item {
                action,
                name,
                terms,
                icon,
            },
            Launch { program, args },
        ))
    }
}

pub fn foot_available() -> bool {
    trusted_foot(Path::new("/usr/bin/foot"))
}

pub fn trusted_foot(path: &Path) -> bool {
    path.symlink_metadata()
        .is_ok_and(|m| m.is_file() && m.uid() == 0 && m.mode() & 0o6022 == 0 && m.mode() & 1 != 0)
}

fn collect(
    dir: &Path,
    prefix: &str,
    depth: u8,
    budget: &mut usize,
    files: &mut BTreeMap<String, PathBuf>,
) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return true;
    };
    for entry in entries {
        if *budget == 0 {
            return false;
        }
        *budget -= 1;
        let Ok(entry) = entry else { return false };
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let id = format!("{prefix}{name}");
        let path = entry.path();
        if name.ends_with(".desktop") {
            files
                .entry(id)
                .and_modify(|old| {
                    if path < *old {
                        *old = path.clone()
                    }
                })
                .or_insert(path);
        } else if depth < 4
            && entry.file_type().is_ok_and(|ty| ty.is_dir())
            && !collect(&path, &format!("{id}-"), depth + 1, budget, files)
        {
            return false;
        }
    }
    true
}

fn unescape(raw: &str) -> Option<String> {
    let mut chars = raw.chars();
    let mut out = String::new();
    while let Some(c) = chars.next() {
        out.push(match c {
            '\\' => match chars.next()? {
                's' => ' ',
                '\\' => '\\',
                ';' => ';',
                _ => return None,
            },
            '\u{061c}'
            | '\u{200b}'..='\u{200f}'
            | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}'
            | '\u{feff}' => return None,
            c if c.is_control() => return None,
            c => c,
        })
    }
    Some(out)
}

fn exec(raw: &str, name: &str, icon: &str, file: &str) -> Option<(String, Vec<String>)> {
    if raw.len() > 4096 {
        return None;
    }
    let value = unescape(raw)?;
    let mut input = value.chars().peekable();
    let mut args = Vec::new();
    let mut input_code = false;
    while let Some(first) = input.peek().copied() {
        if first == ' ' {
            input.next();
            continue;
        }
        if args.len() >= 64 {
            return None;
        }
        let quoted = first == '"';
        if quoted {
            input.next();
        }
        let mut word = String::new();
        loop {
            match input.next() {
                None if !quoted => break,
                Some(' ') if !quoted => break,
                Some('"') if quoted => {
                    if input.peek().is_some_and(|c| *c != ' ') {
                        return None;
                    }
                    break;
                }
                Some('\\') if quoted => match input.next()? {
                    c @ ('"' | '\\' | '$' | '\x60') => word.push(c),
                    _ => return None,
                },
                Some(c)
                    if (if quoted {
                        "$\x60"
                    } else {
                        "\"'\\><~|&;$*?#()\x60"
                    })
                    .contains(c) =>
                {
                    return None;
                }
                Some(c) => word.push(c),
                None => return None,
            }
        }
        if !quoted && !args.is_empty() {
            match word.as_str() {
                "%f" | "%F" | "%u" | "%U" if !input_code => {
                    input_code = true;
                    continue;
                }
                "%i" => {
                    if !icon.is_empty() {
                        args.extend(["--icon".into(), icon.into()])
                    }
                    continue;
                }
                "%c" => {
                    args.push(name.into());
                    continue;
                }
                "%k" => {
                    args.push(file.into());
                    continue;
                }
                _ => {}
            }
        }
        if word.replace("%%", "").contains('%') {
            return None;
        }
        args.push(word.replace("%%", "%"));
    }
    if args.len() > 64
        || args.is_empty()
        || args[0].is_empty()
        || args.iter().map(String::len).sum::<usize>() > 8192
    {
        return None;
    }
    Some((args.remove(0), args))
}

#[cfg(test)]
mod tests;
