//! Ruby's path arithmetic, on strings: symlinks are never resolved, because
//! patterns match the path as the user gave it.

/// Where the process runs. Explicit, so tests need no process-wide state.
#[derive(Clone, Debug, Default)]
pub(crate) struct Env {
    pub(crate) cwd: String,
    pub(crate) vars: std::collections::BTreeMap<String, String>,
}

impl Env {
    pub(crate) fn current() -> std::io::Result<Self> {
        Ok(Self {
            cwd: std::env::current_dir()?.to_string_lossy().into_owned(),
            vars: std::env::vars_os()
                .filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?)))
                .collect(),
        })
    }

    pub(crate) fn var(&self, name: &str) -> Option<&str> {
        self.vars.get(name).map(String::as_str)
    }

    pub(crate) fn home(&self) -> Option<&str> {
        self.var("HOME")
    }

    /// `File.expand_path(path)`.
    pub(crate) fn expand(&self, path: &str) -> String {
        if let Some(rest) = path.strip_prefix('~')
            && (rest.is_empty() || rest.starts_with('/'))
            && let Some(home) = self.home()
        {
            return normalize(&format!("{home}{rest}"));
        }
        expand_from(path, &self.cwd)
    }

    /// A path for messages: relative inside the working directory.
    pub(crate) fn smart(&self, path: &str) -> String {
        if path.starts_with(&self.cwd) {
            relative(path, &self.cwd)
        } else {
            path.into()
        }
    }
}

/// `File.expand_path(path, dir)` for an absolute `dir`.
pub(crate) fn expand_from(path: &str, dir: &str) -> String {
    if path.starts_with('/') {
        normalize(path)
    } else {
        normalize(&format!("{dir}/{path}"))
    }
}

fn normalize(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    format!("/{}", parts.join("/"))
}

pub(crate) fn dirname(path: &str) -> &str {
    match path.rfind('/') {
        Some(0) => "/",
        Some(i) => &path[..i],
        None => ".",
    }
}

pub(crate) fn basename(path: &str) -> &str {
    let path = path.trim_end_matches('/');
    path.rsplit('/').next().unwrap_or(path)
}

/// `File.extname`.
pub(crate) fn extname(path: &str) -> &str {
    let base = basename(path);
    let stem = base.trim_start_matches('.');
    match stem.rfind('.') {
        Some(i) => &stem[i..],
        _ => "",
    }
}

/// `File.join(dir, path)`.
pub(crate) fn join(dir: &str, path: &str) -> String {
    format!(
        "{}/{}",
        dir.trim_end_matches('/'),
        path.trim_start_matches('/')
    )
}

/// `PathUtil.relative_path`. A sibling that shares the base as a string prefix
/// (`/app` and `/app2/x`) loses a character, as it does in RuboCop.
pub(crate) fn relative(path: &str, base: &str) -> String {
    if let Some(rest) = path.strip_prefix(base) {
        return rest.chars().skip(1).collect();
    }
    let path = normalize(path);
    let from: Vec<&str> = base.split('/').filter(|p| !p.is_empty()).collect();
    let to: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    let shared = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    let mut parts = vec![".."; from.len() - shared];
    parts.extend(&to[shared..]);
    if parts.is_empty() {
        ".".into()
    } else {
        parts.join("/")
    }
}

pub(crate) fn is_absolute(path: &str) -> bool {
    path.starts_with('/')
}

pub(crate) fn is_remote(path: &str) -> bool {
    path.starts_with("http://") || path.starts_with("https://")
}

/// `start` and every directory above it, up to and including `stop`.
pub(crate) fn ascend<'a>(start: &'a str, stop: Option<&'a str>) -> impl Iterator<Item = &'a str> {
    let mut next = Some(start);
    std::iter::from_fn(move || {
        let dir = next?;
        next = (Some(dir) != stop && dir != "/").then(|| dirname(dir));
        Some(dir)
    })
}

/// The nearest file called `name` at or above `dir`.
pub(crate) fn find_upwards(name: &str, dir: &str, stop: Option<&str>) -> Option<String> {
    ascend(dir, stop)
        .map(|dir| join(dir, name))
        .find(|path| exists(path))
}

/// The topmost file called `name` at or above `dir`.
pub(crate) fn find_last_upwards(name: &str, dir: &str, stop: Option<&str>) -> Option<String> {
    ascend(dir, stop)
        .map(|dir| join(dir, name))
        .filter(|path| exists(path))
        .last()
}

pub(crate) fn exists(path: &str) -> bool {
    std::path::Path::new(path).exists()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_as_ruby_computes_them() {
        assert_eq!(expand_from("../b/./c", "/a/x"), "/a/b/c");
        assert_eq!(relative("/a/b/c.rb", "/a/b"), "c.rb");
        assert_eq!(relative("/a/c.rb", "/a/b"), "../c.rb");
        assert_eq!(relative("/app2/x.rb", "/app"), "/x.rb");
        assert_eq!(extname("a/.pryrc"), "");
        assert_eq!(extname("a/b.tar.gz"), ".gz");
        assert_eq!(extname("a/b."), ".");
        let up: Vec<_> = ascend("/a/b/c", Some("/a")).collect();
        assert_eq!(up, ["/a/b/c", "/a/b", "/a"]);
        assert_eq!(ascend("/a", None).last(), Some("/"));
    }
}
