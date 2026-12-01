//! The server's own requests (`docs/design/agent-authoring.md`, custom requests): drawing a
//! part on the build thread, and the document a request names.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use lsp_server::ErrorCode;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::worker::{RenderJob, Work};
use super::{Deck, LspProduct, RenderFormat, Server, invalid};

/// The document `root` names among `decks`, or the only document when no root is named.
pub(crate) fn deck_in<'d, P: LspProduct>(
    decks: &'d BTreeMap<PathBuf, Deck<P>>,
    root: Option<&str>,
) -> Result<&'d Deck<P>, (ErrorCode, String)> {
    match root {
        Some(r) => {
            let path = Path::new(r);
            decks
                .values()
                .find(|d| d.root == path || path.starts_with(&d.root))
                .ok_or_else(|| invalid(format!("no document is open at {r}")))
        }
        None => {
            let mut all = decks.values();
            match (all.next(), all.next()) {
                (Some(d), None) => Ok(d),
                (None, _) => Err(invalid("no document is open")),
                (Some(_), Some(_)) => Err(invalid("several documents are open: name the root")),
            }
        }
    }
}

impl<P: LspProduct> Server<'_, P> {
    /// The document a request names by its root folder, or the only document the server holds.
    pub(crate) fn deck_named(&self, root: Option<&str>) -> Result<&Deck<P>, (ErrorCode, String)> {
        deck_in(&self.decks, root)
    }

    pub(super) fn render(
        &self,
        id: lsp_server::RequestId,
        params: Value,
    ) -> Result<(), (ErrorCode, String)> {
        let p: RenderParams = serde_json::from_value(params).map_err(|e| invalid(e.to_string()))?;
        let deck = self.deck_named(p.root.as_deref())?;
        deck.jobs
            .send(Work::Render(RenderJob {
                id,
                page: p.page,
                format: p.format,
                scale: p.scale.unwrap_or(1.0),
            }))
            .map_err(|_| {
                (
                    ErrorCode::InternalError,
                    "the document's build thread is gone".to_string(),
                )
            })
    }
}

/// Standard base64 of `bytes`, padded.
pub(crate) fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        let digits = [18, 12, 6, 0].map(|s| char::from(TABLE[((n >> s) & 63) as usize]));
        out.push(digits[0]);
        out.push(digits[1]);
        out.push(if chunk.len() > 1 { digits[2] } else { '=' });
        out.push(if chunk.len() > 2 { digits[3] } else { '=' });
    }
    out
}

/// The arguments of the request that draws a part.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderParams {
    pub root: Option<String>,
    /// The part's key; `slide` is read for one release.
    #[serde(alias = "slide")]
    pub page: String,
    pub format: RenderFormat,
    pub scale: Option<f64>,
}

/// A drawn part.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct RenderResult {
    pub format: RenderFormat,
    /// The bytes, in base64.
    pub data: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_pads_like_the_standard_alphabet() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(&[0xff, 0xfe]), "//4=");
    }
}
