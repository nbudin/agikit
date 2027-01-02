use std::collections::HashSet;

use serde::{Deserialize, Serialize};
#[cfg(feature = "js")]
use wasm_bindgen::prelude::wasm_bindgen;

use crate::{
    agi_version::{AGIMajorVersion, AGIPlatform, AGIVersion},
    resources::file_provider::FileProvider,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "js", wasm_bindgen)]
#[serde(rename_all = "camelCase")]
pub struct ProjectConfig {
    #[cfg_attr(
        feature = "js",
        wasm_bindgen(getter_with_clone, js_name = "agiVersion")
    )]
    pub agi_version: AGIVersion,
    /// Only AGI version 3 games have a game ID, so AGI 2 projects may leave it out
    #[cfg_attr(feature = "js", wasm_bindgen(getter_with_clone, js_name = "gameId"))]
    #[serde(default = "default_game_id")]
    pub game_id: String,
}

fn default_game_id() -> String {
    String::from("AGI")
}

#[cfg_attr(feature = "js", wasm_bindgen)]
impl ProjectConfig {
    #[cfg_attr(feature = "js", wasm_bindgen(constructor))]
    pub fn new(agi_version: AGIVersion, game_id: String) -> Self {
        Self {
            agi_version,
            game_id,
        }
    }
}

impl ProjectConfig {
    pub fn detect_with_version<FP: FileProvider>(
        file_provider: &FP,
        mut version: AGIVersion,
    ) -> Option<Self> {
        // the instrument samples that only the Apple IIgs releases of AGI games come with
        if file_provider.exists("SIERRASTANDARD") {
            version.platform = AGIPlatform::Apple2GS;
        }

        match &version.major {
            AGIMajorVersion::AGI2 => Some(Self {
                agi_version: version,
                game_id: "AGI".to_string(),
            }),
            AGIMajorVersion::AGI3 => {
                let Ok(filenames) = file_provider.list_files(None) else {
                    return None;
                };
                let filenames = filenames
                    .iter()
                    .map(|filename| filename.to_uppercase())
                    .collect::<HashSet<_>>();

                let game_id = filenames.iter().find_map(|filename| {
                    if filename.ends_with("DIR") {
                        let game_id = &filename[0..(filename.len() - 3)];
                        if filenames.contains(format!("{}VOL.0", game_id).as_str()) {
                            Some(game_id)
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                });

                game_id.map(|game_id| Self {
                    agi_version: version,
                    game_id: game_id.to_string(),
                })
            }
        }
    }

    pub fn detect_from_filenames<FP: FileProvider>(file_provider: &FP) -> Option<Self> {
        if !file_provider.exists("WORDS.TOK") || !file_provider.exists("OBJECT") {
            return None;
        }

        if file_provider.exists("VOL.0")
            && file_provider.exists("LOGDIR")
            && file_provider.exists("PICDIR")
            && file_provider.exists("SNDDIR")
            && file_provider.exists("VIEWDIR")
        {
            Self::detect_with_version(file_provider, AGIVersion::default_v2())
        } else {
            Self::detect_with_version(file_provider, AGIVersion::default_v3())
        }
    }
}

impl Default for ProjectConfig {
    fn default() -> Self {
        Self {
            agi_version: AGIVersion::default_v2(),
            game_id: default_game_id(),
        }
    }
}

#[cfg(feature = "js")]
mod js {
    use wasm_bindgen::{JsValue, prelude::wasm_bindgen};
    use web_sys::js_sys::Uint8Array;

    use crate::{buffer::Buffer, project::config::ProjectConfig};

    #[wasm_bindgen(js_name = "getDefaultProjectConfig")]
    pub fn get_default_project_config() -> ProjectConfig {
        ProjectConfig::default()
    }

    #[wasm_bindgen(js_name = "readProjectConfig")]
    pub fn read_project_config(data: Buffer) -> Result<ProjectConfig, JsValue> {
        let data_array = Uint8Array::new(&data);
        let config: ProjectConfig = serde_json::from_slice(&data_array.to_vec())
            .map_err(|e| format!("Failed to read project config: {}", e))?;
        Ok(config)
    }

    #[wasm_bindgen(js_name = "encodeProjectConfig")]
    pub fn encode_project_config(config: ProjectConfig) -> Result<Buffer, JsValue> {
        let json = serde_json::to_string(&config)
            .map_err(|e| format!("Failed to write project config: {}", e))?;
        let data_array = Uint8Array::from(json.as_bytes());
        Ok(Buffer::from(data_array.buffer()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_apple2gs_games_by_their_instrument_samples() {
        let directory = std::env::temp_dir().join(format!("agikit-iigs-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let detect = || {
            ProjectConfig::detect_with_version(&directory, AGIVersion::default_v2())
                .unwrap()
                .agi_version
                .platform
        };

        assert_eq!(detect(), AGIPlatform::Dos);
        std::fs::write(directory.join("SIERRASTANDARD"), []).unwrap();
        assert_eq!(detect(), AGIPlatform::Apple2GS);

        std::fs::remove_dir_all(&directory).unwrap();
    }

    #[test]
    fn only_records_the_platform_in_project_files_when_it_is_not_dos() {
        let dos = r#"{"agiVersion":{"major":3,"minor":2149},"gameId":"GR"}"#;
        let apple2gs =
            r#"{"agiVersion":{"major":3,"minor":2149,"platform":"apple2gs"},"gameId":"GR"}"#;

        for (json, platform) in [(dos, AGIPlatform::Dos), (apple2gs, AGIPlatform::Apple2GS)] {
            let config: ProjectConfig = serde_json::from_str(json).unwrap();
            assert_eq!(config.agi_version.platform, platform);
            assert_eq!(serde_json::to_string(&config).unwrap(), json);
        }
    }
}
