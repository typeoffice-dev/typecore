//! The folder inside a document folder where a product keeps the document's own hidden files
//! (its configuration, its lock, its history), and the names earlier versions of the product
//! gave that folder ([`OwnFolder`]). While the folder is absent and an earlier one is there, the
//! earlier folder is read in its place; the first writing open moves it to its name.

#[cfg(not(target_arch = "wasm32"))]
use std::io;
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;

/// The folder a product keeps a document's own hidden files in, by its name in the document
/// folder, and the names earlier versions of the product gave it, newest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OwnFolder {
    pub name: &'static str,
    pub earlier: &'static [&'static str],
}

impl OwnFolder {
    /// The folder of the document folder `root` the own files are read from: the folder itself
    /// when it is there, else the first earlier folder that is, else the folder itself.
    #[cfg(not(target_arch = "wasm32"))]
    #[must_use]
    pub fn read_from(&self, root: &Path) -> &'static str {
        if is_folder(&root.join(self.name)) {
            return self.name;
        }
        self.earlier
            .iter()
            .copied()
            .find(|earlier| is_folder(&root.join(earlier)))
            .unwrap_or(self.name)
    }

    /// The document path `path` is read from when the own files are read from `from`: a path
    /// inside the folder moved into `from`, any other path unchanged.
    #[must_use]
    pub fn read_path(&self, path: &str, from: &str) -> String {
        match path.strip_prefix(self.name) {
            Some(rest) if from != self.name && rest.starts_with('/') => format!("{from}{rest}"),
            _ => path.to_string(),
        }
    }

    /// Moves an earlier folder of the document folder `root` to the folder's name when the
    /// folder is absent, as a writing open does, and writes the earlier name in the folder's
    /// `.gitignore` lines as the new one. Answers whether it moved one. An earlier folder that
    /// is a link is not moved.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn move_earlier(&self, root: &Path) -> io::Result<bool> {
        let from = self.read_from(root);
        if from == self.name {
            return Ok(false);
        }
        std::fs::rename(root.join(from), root.join(self.name))?;
        let ignore = root.join(".gitignore");
        if let Ok(text) = std::fs::read_to_string(&ignore) {
            let moved: Vec<String> = text
                .split_inclusive('\n')
                .map(|line| self.read_path_back(line, from))
                .collect();
            let moved = moved.concat();
            if moved != text {
                std::fs::write(&ignore, moved)?;
            }
        }
        Ok(true)
    }

    /// `line` of a `.gitignore` with a leading `from/` written under the folder's name.
    #[cfg(not(target_arch = "wasm32"))]
    fn read_path_back(&self, line: &str, from: &str) -> String {
        let (lead, rest) = line.split_at(line.len() - line.trim_start_matches('/').len());
        match rest.strip_prefix(from) {
            Some(tail) if tail.starts_with('/') || tail.trim_end().is_empty() => {
                format!("{lead}{}{tail}", self.name)
            }
            _ => line.to_string(),
        }
    }
}

/// Whether `path` is a folder itself, not a link to one.
#[cfg(not(target_arch = "wasm32"))]
fn is_folder(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.is_dir())
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    const OWN: OwnFolder = OwnFolder {
        name: ".now",
        earlier: &[".before"],
    };

    fn folder(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("typecore-own-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_earlier_folder_is_read_while_the_folder_is_absent() {
        let root = folder("read");
        assert_eq!(OWN.read_from(&root), ".now");
        std::fs::create_dir_all(root.join(".before")).unwrap();
        assert_eq!(OWN.read_from(&root), ".before");
        assert_eq!(
            OWN.read_path(".now/config.json", ".before"),
            ".before/config.json"
        );
        assert_eq!(OWN.read_path("slides/a.tsx", ".before"), "slides/a.tsx");
        assert_eq!(OWN.read_path(".nowhere/a", ".before"), ".nowhere/a");
        std::fs::create_dir_all(root.join(".now")).unwrap();
        assert_eq!(OWN.read_from(&root), ".now");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_writing_open_moves_the_earlier_folder_and_its_ignore_lines() {
        let root = folder("move");
        std::fs::create_dir_all(root.join(".before")).unwrap();
        std::fs::write(root.join(".before/config.json"), b"{}").unwrap();
        std::fs::write(
            root.join(".gitignore"),
            "out/\n.before/measures.json\n/.before/cache/\n.beforehand\n",
        )
        .unwrap();
        assert!(OWN.move_earlier(&root).unwrap());
        assert!(!root.join(".before").exists());
        assert_eq!(std::fs::read(root.join(".now/config.json")).unwrap(), b"{}");
        assert_eq!(
            std::fs::read_to_string(root.join(".gitignore")).unwrap(),
            "out/\n.now/measures.json\n/.now/cache/\n.beforehand\n"
        );
        assert!(!OWN.move_earlier(&root).unwrap());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn an_earlier_folder_that_is_a_link_stays() {
        let root = folder("link");
        let elsewhere = folder("link-target");
        std::os::unix::fs::symlink(&elsewhere, root.join(".before")).unwrap();
        assert_eq!(OWN.read_from(&root), ".now");
        assert!(!OWN.move_earlier(&root).unwrap());
        std::fs::remove_dir_all(&root).unwrap();
        std::fs::remove_dir_all(&elsewhere).unwrap();
    }
}
