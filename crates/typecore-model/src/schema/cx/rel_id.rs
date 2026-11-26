//! Schema types `RelId` to `ExtensionDropMode`.

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_RelId")]
pub struct RelId {
    #[ooxml(attr = "r:id", required)]
    pub r_id: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(ExtensionDropMode, "cx:ST_ExtensionDropMode", { Never => "never", OnModelChange => "onModelChange", OnDataChange => "onDataChange", Always => "always" });
