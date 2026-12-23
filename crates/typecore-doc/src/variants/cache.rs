//! What a document's variant builds keep of its modules ([`VariantCache`]): each module's
//! structure index and translation units, by the module's content, so a variant build resolves
//! its keys again only against the modules an edit changed.
//!
//! Bound: one entry per module of the document, those of modules that left it released on
//! the next build.

use std::collections::BTreeMap;
use std::sync::Arc;

use sha2::{Digest, Sha256};
use typecore_author::{Product, StructureIndex, TextUnit, index, text_units};
use typecore_model::assets::DocumentFiles;

use crate::is_module;

/// One module's structure index and translation units, kept while its source stays.
pub struct ModuleKeys {
    hash: [u8; 32],
    pub source: Arc<str>,
    pub index: Option<StructureIndex>,
    pub units: Vec<TextUnit>,
}

/// The structure index and translation units of each module the variant builds read, by
/// document path, kept while the module's content stays; a copy shares them.
#[derive(Clone, Default)]
pub struct VariantCache {
    modules: BTreeMap<String, Arc<ModuleKeys>>,
    /// Modules indexed so far.
    pub indexed: u64,
}

impl VariantCache {
    /// The modules held.
    pub fn held(&self) -> usize {
        self.modules.len()
    }

    /// The index of `module` among `files` against `product`'s components, from the cache
    /// while its content stays.
    pub fn module(
        &mut self,
        files: &dyn DocumentFiles,
        module: &str,
        product: Product,
    ) -> Option<&ModuleKeys> {
        let bytes = files.read(module).ok()?;
        let hash: [u8; 32] = Sha256::digest(&*bytes).into();
        let fresh = self.modules.get(module).is_none_or(|m| m.hash != hash);
        if fresh {
            let text: Arc<str> = std::str::from_utf8(&bytes).ok()?.into();
            self.indexed += 1;
            let index = index(module, &text, product).ok();
            let units = index
                .as_ref()
                .map(|i| text_units(module, i, &text))
                .unwrap_or_default();
            self.modules.insert(
                module.to_string(),
                Arc::new(ModuleKeys {
                    hash,
                    source: text,
                    index,
                    units,
                }),
            );
        }
        self.modules.get(module).map(|m| &**m)
    }

    /// Lets go of the modules that are no longer among `files`.
    pub fn retain(&mut self, files: &dyn DocumentFiles) {
        self.modules
            .retain(|path, _| files.contains(path) && is_module(path));
    }
}
