// Ver: 5 File: crate/dos/src/bat/runner/resolve.rs

use std::path::PathBuf;

use super::util::find_ci;

impl super::Runner {
    pub(crate) fn path_entries(&self) -> Vec<(char, String)> {
        self.state
            .env
            .get("PATH")
            .map(|s| s.as_str())
            .unwrap_or("")
            .split(';')
            .filter_map(|e| {
                let e = e.trim();
                if e.len() >= 2 && e.chars().nth(1) == Some(':') {
                    Some((
                        e.chars().next().unwrap().to_ascii_uppercase(),
                        e[2..].trim_matches(['\\', '/']).to_string(),
                    ))
                } else {
                    None
                }
            })
            .collect()
    }

    pub(crate) fn host_parent_dos(&self, path: &std::path::Path) -> Option<(char, String)> {
        for d in &self.drivers {
            let root = PathBuf::from(&d.root_path);
            let (p, r) = match (path.canonicalize(), root.canonicalize()) {
                (Ok(cp), Ok(cr)) => (cp, cr),
                _ => (path.to_path_buf(), root.clone()),
            };
            if let Ok(rel) = p.strip_prefix(&r) {
                let parent = match rel.parent() {
                    Some(p) => p,
                    None => continue, // было rel.parent()?
                };
                let dos = match parent.to_str() {
                    Some(s) => s,
                    None => continue,
                }
                .replace('/', "\\")
                .trim_matches(['\\', '/'])
                .to_string();
                return Some((d.letter, dos));
            }
        }
        None
    }

    pub(crate) fn resolve_command(&self, token: &str) -> Option<(PathBuf, bool)> {
        use crate::filesystem::path::{LastComponent, split, walk};
        let clean = token.trim_matches('"');
        if clean.is_empty() {
            return None;
        }
        let p = split(clean);
        // последний компонент — имя, остальные — каталог
        let (dir_comps, namepart) = p.comps.split_last().map(|(l, d)| (d, *l))?;
        if namepart == ".." {
            return None;
        }
        let names: Vec<String> = if namepart.contains('.') {
            let r = vec![namepart.to_string()];
            r
        } else {
            let r = vec![
                format!("{}.COM", namepart),
                format!("{}.EXE", namepart),
                format!("{}.BAT", namepart),
            ];
            r
        };
        let cwd_of = |d: char| -> Vec<String> {
            self.state
                .cwd
                .get(&d)
                .map(|s| s.as_str())
                .unwrap_or("")
                .split(['\\', '/'])
                .filter(|c| !c.is_empty() && *c != ".")
                .map(|s| s.to_string())
                .collect()
        };
        let bases: Vec<(char, Vec<String>)> = match (p.drive, p.absolute) {
            (Some(d), true) => vec![(d, Vec::new())],
            // Б138: "C:foo" — относительно текущего каталога диска C, а не корня.
            (Some(d), false) => vec![(d, cwd_of(d))],
            (None, true) => vec![(self.state.current_drive, Vec::new())],
            (None, false) => {
                let mut v = vec![(self.state.current_drive, cwd_of(self.state.current_drive))];
                for (d, dir) in self.path_entries() {
                    let comps = dir
                        .split(['\\', '/'])
                        .filter(|c| !c.is_empty() && *c != ".")
                        .map(|s| s.to_string())
                        .collect();
                    v.push((d, comps));
                }
                v
            }
        };
        for (drive, base) in bases {
            let driver = match self.drivers.iter().find(|d| d.letter == drive) {
                Some(d) => d,
                None => continue,
            };
            let base_refs: Vec<&str> = base.iter().map(|s| s.as_str()).collect();
            let host_dir = match walk(
                &driver.root_path,
                &base_refs,
                dir_comps,
                LastComponent::MustExist,
            ) {
                Ok(h) => h,
                Err(_) => continue,
            };
            for n in &names {
                if let Some(path) = find_ci(&host_dir, n) {
                    let is_bat = path
                        .extension()
                        .map(|e| e.to_string_lossy().to_ascii_uppercase() == "BAT")
                        .unwrap_or(false);
                    return Some((path, is_bat));
                }
            }
        }
        None
    }

    pub(crate) fn shell_exists(&self, dos_path: &str) -> bool {
        use crate::filesystem::path::{LastComponent, split, walk};
        let p = split(dos_path);
        let drive = p.drive.unwrap_or(self.state.current_drive);
        let driver = match self.drivers.iter().find(|d| d.letter == drive) {
            Some(d) => d,
            None => return false,
        };
        let cwd = self.state.cwd.get(&drive).map(|s| s.as_str()).unwrap_or("");
        let base: Vec<&str> = if p.absolute {
            Vec::new()
        } else {
            cwd.split(['\\', '/'])
                .filter(|c| !c.is_empty() && *c != ".")
                .collect()
        };
        walk(&driver.root_path, &base, &p.comps, LastComponent::MustExist).is_ok()
    }
}
