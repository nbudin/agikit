use serde::{Deserialize, Serialize};
use strum_macros::{AsRefStr, Display, EnumString};
#[cfg(feature = "js")]
use wasm_bindgen::prelude::wasm_bindgen;

pub mod decode;
pub mod dirs;
pub mod encode;
pub mod file_provider;
#[cfg(feature = "js")]
pub mod js_file_provider;
pub mod pack;
pub mod resource_collection;

#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    EnumString,
    AsRefStr,
    Serialize,
    Deserialize,
    Hash,
    Display,
)]
#[cfg_attr(feature = "js", wasm_bindgen(skip_typescript))]
pub enum ResourceType {
    LOGIC,
    PIC,
    VIEW,
    SOUND,
}

pub type ResourceNumber = u16;

#[cfg(feature = "js")]
#[wasm_bindgen(typescript_custom_section)]
const TS_APPEND_CONTENT: &'static str = r#"
export const enum ResourceType {
  LOGIC = 'LOGIC',
  PIC = 'PIC',
  VIEW = 'VIEW',
  SOUND = 'SOUND',
}

export type ResourceNumber = number;
"#;
