//! Node bindings for agikit-core with napi-rs, built both natively and as wasm. These are taking
//! over from the wasm-bindgen bindings in the core.

mod exception;
mod file_provider;
mod logger;
mod view;

use agikit_core::{
    logic::logic_script::format::format_logic_script,
    project::{
        Project,
        extract::{ExtractConfig, ResourceToExtract},
    },
    resources,
};
use napi::{Env, bindgen_prelude::Object};
use napi_derive::napi;

use crate::file_provider::NativeFileProvider;

#[napi(string_enum)]
pub enum ResourceType {
    LOGIC,
    PIC,
    VIEW,
    SOUND,
}

impl From<ResourceType> for resources::ResourceType {
    fn from(value: ResourceType) -> Self {
        match value {
            ResourceType::LOGIC => Self::LOGIC,
            ResourceType::PIC => Self::PIC,
            ResourceType::VIEW => Self::VIEW,
            ResourceType::SOUND => Self::SOUND,
        }
    }
}

#[napi(object, js_name = "ResourceToExtract")]
pub struct JsResourceToExtract {
    pub resource_type: ResourceType,
    pub resource_number: u32,
}

#[napi(object)]
pub struct ExtractOptions {
    /// Also write the disassembly of each logic script
    pub decompiler_debug: Option<bool>,
    /// Extract these resources instead of all of them
    pub only_resources: Option<Vec<JsResourceToExtract>>,
}

impl ExtractOptions {
    fn into_config(self) -> napi::Result<ExtractConfig> {
        let only_resources = self
            .only_resources
            .map(|resources| {
                resources
                    .into_iter()
                    .map(|resource| {
                        Ok(ResourceToExtract {
                            resource_type: resource.resource_type.into(),
                            resource_number: u8::try_from(resource.resource_number).map_err(
                                |_| {
                                    napi::Error::from_reason(format!(
                                        "Resource numbers go up to 255, not {}",
                                        resource.resource_number
                                    ))
                                },
                            )?,
                        })
                    })
                    .collect::<napi::Result<Vec<_>>>()
            })
            .transpose()?;

        Ok(ExtractConfig {
            decompiler_debug: self.decompiler_debug.unwrap_or_default(),
            only_resources,
        })
    }
}

// `catch_unwind` turns a panic in a native build into an exception, instead of ending the process

#[napi(js_name = "formatLogicScript", catch_unwind)]
pub fn js_format_logic_script(source: String) -> napi::Result<String> {
    format_logic_script(&source).map_err(|error| napi::Error::from_reason(error.to_string()))
}

#[napi(js_name = "buildProject", catch_unwind)]
pub fn js_build_project(env: Env, file_system: Object, base_path: String) -> napi::Result<()> {
    let file_provider = NativeFileProvider::new(env, file_system, &base_path)?;
    Project::new(file_provider, None)
        .build()
        .map_err(|error| napi::Error::from_reason(error.to_string()))
}

/// Detects the game in `source_path` and extracts it into a project in `destination_path`
#[napi(js_name = "extractGame", catch_unwind)]
pub fn js_extract_game(
    env: Env,
    file_system: Object,
    source_path: String,
    destination_path: String,
    options: Option<ExtractOptions>,
) -> napi::Result<()> {
    let source = || NativeFileProvider::new(env, file_system, &source_path);
    let project = match Project::detect(source()?) {
        Some(project) => project,
        None => Project::new(source()?, None),
    };
    let destination = NativeFileProvider::new(env, file_system, &destination_path)?;
    let mut output_project = Project::new(destination, Some(project.config.clone()));
    let config = options.map(ExtractOptions::into_config).transpose()?;

    project
        .extract(&mut output_project, config)
        .map_err(|error| napi::Error::from_reason(error.to_string()))
}
