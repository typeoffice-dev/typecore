//! What a product keeps in a document folder ([`DocumentFolder`]): the folder that holds the
//! write lock, the watch's socket and the history, the hidden files a document reads, and the
//! app data folder's name, whose lower case starts the names a browser keeps a document under.

use typecore_doc::OwnFolder;

/// What a product keeps in a document folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DocumentFolder {
    /// The folder inside a document folder that holds the write lock, the socket and the
    /// history.
    pub document_dir: &'static str,
    /// The names earlier versions of the product gave that folder, newest first: one is read
    /// while the folder is absent, and the first writing open moves it to the folder's name.
    pub earlier_dirs: &'static [&'static str],
    /// The hidden files a document reads, by document path; every other hidden entry is left
    /// out of its files.
    pub kept: &'static [&'static str],
    /// The app data folder's name of the product's apps (their identity's `data_folder`), which
    /// the names a browser keeps a document under start with ([`DocumentFolder::storage_prefix`]).
    pub data_folder: &'static str,
    /// The app data folders' names of earlier versions of the product's apps, newest first: a
    /// browser reads the private folder of the first one it holds while it holds none under
    /// [`data_folder`](Self::data_folder), and a writer takes their locks too while a tab of an
    /// earlier version may still hold one.
    pub earlier_data_folders: &'static [&'static str],
}

impl DocumentFolder {
    /// The write lock's file, by its path under the document folder.
    #[must_use]
    pub fn lock_file(&self) -> String {
        format!("{}/lock", self.document_dir)
    }

    /// The lock files of the earlier folders, which a writer holds too while a document may
    /// still be opened by an app of an earlier version.
    #[must_use]
    pub fn earlier_lock_files(&self) -> Vec<String> {
        self.earlier_dirs
            .iter()
            .map(|dir| format!("{dir}/lock"))
            .collect()
    }

    /// The folder and its earlier names, as the folder's reading takes them.
    #[must_use]
    pub fn own(&self) -> OwnFolder {
        OwnFolder {
            name: self.document_dir,
            earlier: self.earlier_dirs,
        }
    }

    /// What the names a browser keeps a document under start with: the app data folder's name
    /// in ASCII lower case. It names the private folder of the origin private file system
    /// itself, and starts the folder's lock names and their holders' keys
    /// ([`DocumentFolder::lock_names`]).
    #[must_use]
    pub fn storage_prefix(&self) -> String {
        self.data_folder.to_ascii_lowercase()
    }

    /// The storage prefixes of the earlier app data folders, newest first, as
    /// [`storage_prefix`](Self::storage_prefix) gives the folder's own.
    #[must_use]
    pub fn earlier_storage_prefixes(&self) -> Vec<String> {
        self.earlier_data_folders
            .iter()
            .map(|folder| folder.to_ascii_lowercase())
            .collect()
    }

    /// The Web Locks names of the folder `name` of `kind` (`local` or `private`), each with the local storage key its
    /// holder is recorded under: the folder's own first, then the earlier versions' names.
    #[cfg(any(target_arch = "wasm32", test))]
    pub(crate) fn lock_names(&self, kind: &str, name: &str) -> Vec<(String, String)> {
        std::iter::once(self.storage_prefix())
            .chain(self.earlier_storage_prefixes())
            .map(|prefix| {
                let lock = lock_name(&prefix, kind, name);
                let key = holder_key(&prefix, &lock);
                (lock, key)
            })
            .collect()
    }
}

/// The Web Locks name of the folder `name` of `kind` under the storage prefix `prefix`.
#[cfg(any(target_arch = "wasm32", test))]
fn lock_name(prefix: &str, kind: &str, name: &str) -> String {
    format!("{prefix}-deck:{kind}:{name}")
}

/// The local storage key the holder of the lock named `lock` is recorded under, with the lock's
/// storage prefix `prefix`.
#[cfg(any(target_arch = "wasm32", test))]
fn holder_key(prefix: &str, lock: &str) -> String {
    format!("{prefix}-lock-holder:{lock}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names a browser keeps a document under, each from the app data folder's name.
    #[test]
    fn the_browser_names_start_with_the_lower_case_app_data_folder() {
        let folder = DocumentFolder {
            document_dir: ".type-app",
            earlier_dirs: &[],
            kept: &[],
            data_folder: "TypeApp",
            earlier_data_folders: &["OldApp"],
        };
        assert_eq!(folder.storage_prefix(), "typeapp");
        assert_eq!(folder.earlier_storage_prefixes(), ["oldapp"]);
        assert_eq!(
            folder.lock_names("private", "q3")[0].0,
            "typeapp-deck:private:q3"
        );
        assert_eq!(
            folder.lock_names("local", "q3"),
            [
                (
                    "typeapp-deck:local:q3".to_string(),
                    "typeapp-lock-holder:typeapp-deck:local:q3".to_string()
                ),
                (
                    "oldapp-deck:local:q3".to_string(),
                    "oldapp-lock-holder:oldapp-deck:local:q3".to_string()
                ),
            ]
        );
        assert_eq!(folder.lock_file(), ".type-app/lock");
    }
}
