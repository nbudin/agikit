use std::{fmt::Display, io::Cursor, path::PathBuf, str::FromStr};

use log::{info, warn};

use crate::{
    agi_version::{AGIMajorVersion, AGIVersion},
    logic::logic_script::compile::{compile::compile_logic_script, errors::CompilationError},
    object_list::ObjectList,
    picture::Picture,
    project::Project,
    resources::{
        ResourceType,
        decode::DecodingError,
        dirs::ResourceDirs,
        encode::{
            Encode, EncodingError, encode_v3_logic_resource, write_v2_resource, write_v3_resource,
        },
        file_provider::{FileProvider, WritableFileProvider},
        pack::{EncodedResource, EncodedResourceVolumeCollection, PackingError},
    },
    word_list::{WordList, words_txt},
};

pub enum BuildError {
    CompilationError(CompilationError),
    DecodingError(DecodingError),
    EncodingError(EncodingError),
    IoError(std::io::Error),
    PackingError(PackingError),
}

impl Display for BuildError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BuildError::CompilationError(error) => std::fmt::Display::fmt(error, f),
            BuildError::DecodingError(error) => std::fmt::Display::fmt(error, f),
            BuildError::EncodingError(error) => std::fmt::Display::fmt(error, f),
            BuildError::IoError(error) => std::fmt::Display::fmt(error, f),
            BuildError::PackingError(error) => std::fmt::Display::fmt(error, f),
        }
    }
}

impl From<DecodingError> for BuildError {
    fn from(value: DecodingError) -> Self {
        Self::DecodingError(value)
    }
}

impl From<EncodingError> for BuildError {
    fn from(value: EncodingError) -> Self {
        Self::EncodingError(value)
    }
}

impl From<std::io::Error> for BuildError {
    fn from(value: std::io::Error) -> Self {
        Self::IoError(value)
    }
}

impl From<PackingError> for BuildError {
    fn from(value: PackingError) -> Self {
        Self::PackingError(value)
    }
}

impl From<CompilationError> for BuildError {
    fn from(value: CompilationError) -> Self {
        Self::CompilationError(value)
    }
}

pub struct ProjectBuildContext {
    pub agi_version: AGIVersion,
    pub object_list: ObjectList,
    pub word_list: WordList,
}

pub enum ProjectBuildResourceInput {
    RawResourceData {
        resource_type: ResourceType,
        resource_number: u8,
        path: String,
    },
    LogicScript {
        resource_number: u8,
        path: String,
    },
    PicJSON {
        resource_number: u8,
        path: String,
    },
}

/// Prepends a resource header. The volume number is filled in after packing.
fn add_resource_header(
    agi_version: &AGIVersion,
    resource_type: ResourceType,
    data: &[u8],
) -> Result<Vec<u8>, EncodingError> {
    let mut resource = Vec::new();
    let out = Cursor::new(&mut resource);
    match agi_version.major {
        AGIMajorVersion::AGI2 => write_v2_resource(out, 0, data)?,
        AGIMajorVersion::AGI3 => {
            write_v3_resource(out, 0, resource_type, data)?;
        }
    }

    Ok(resource)
}

impl ProjectBuildResourceInput {
    /// Encodes the resource as it is stored in a volume, including its header.
    pub fn encode<FP: FileProvider>(
        &self,
        file_provider: &FP,
        context: &ProjectBuildContext,
    ) -> Result<EncodedResource, BuildError> {
        match self {
            ProjectBuildResourceInput::RawResourceData {
                resource_type,
                resource_number,
                path,
            } => {
                info!("Reading {}", path);
                Ok(EncodedResource {
                    data: add_resource_header(
                        &context.agi_version,
                        *resource_type,
                        &file_provider.read_file_bytes(path.as_str())?,
                    )?,
                    resource_number: *resource_number,
                    resource_type: *resource_type,
                })
            }
            ProjectBuildResourceInput::LogicScript {
                resource_number,
                path,
            } => {
                info!("Compiling {}", path);
                let source_code = file_provider.read_file_utf8(path.as_str())?;
                let (program, diagnostics) = compile_logic_script(
                    source_code.as_str(),
                    &path,
                    &context.word_list,
                    &context.object_list,
                    &context.agi_version,
                    file_provider,
                )?;
                for diagnostic in diagnostics {
                    warn!("{}", diagnostic);
                }

                Ok(EncodedResource {
                    resource_type: ResourceType::LOGIC,
                    resource_number: *resource_number,
                    data: match context.agi_version.major {
                        AGIMajorVersion::AGI2 => add_resource_header(
                            &context.agi_version,
                            ResourceType::LOGIC,
                            &program.encode_to_vec(true)?,
                        )?,
                        AGIMajorVersion::AGI3 => encode_v3_logic_resource(&program, 0)?,
                    },
                })
            }
            ProjectBuildResourceInput::PicJSON {
                resource_number,
                path,
            } => {
                info!("Compiling {}", path);
                let mut source = Vec::new();
                file_provider.open_file(&path)?.read_to_end(&mut source)?;
                let picture = Picture::from_source(
                    &source,
                    context.agi_version.major == AGIMajorVersion::AGI3,
                )?;
                Ok(EncodedResource {
                    resource_type: ResourceType::PIC,
                    resource_number: *resource_number,
                    data: add_resource_header(
                        &context.agi_version,
                        ResourceType::PIC,
                        &picture
                            .encode_to_vec(context.agi_version.major == AGIMajorVersion::AGI3)?,
                    )?,
                })
            }
        }
    }
}

fn scan_resource_src_dir<FP: FileProvider>(
    file_provider: &FP,
    path: &str,
    extension: &str,
) -> Result<impl Iterator<Item = (String, u8)>, std::io::Error> {
    let filenames = match file_provider.list_files(Some(path)) {
        // A project doesn't need a source directory for resource types it doesn't use
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        result => result?,
    };

    Ok(filenames.into_iter().filter_map(move |filename| {
        if filename.ends_with(extension)
            && let Ok(resource_number) = filename.strip_suffix(extension).unwrap().parse::<u8>()
        {
            Some((
                PathBuf::from_str(path)
                    .unwrap()
                    .join(filename)
                    .as_os_str()
                    .to_string_lossy()
                    .into_owned(),
                resource_number,
            ))
        } else {
            None
        }
    }))
}

impl<FP: FileProvider + WritableFileProvider + 'static> Project<FP> {
    pub fn scan_build_resource_inputs(
        &self,
    ) -> Result<impl Iterator<Item = ProjectBuildResourceInput>, std::io::Error> {
        Ok(
            scan_resource_src_dir(&self.file_provider, "src/logic", ".agilogic")?
                .map(
                    |(path, resource_number)| ProjectBuildResourceInput::LogicScript {
                        resource_number,
                        path,
                    },
                )
                .chain(
                    scan_resource_src_dir(&self.file_provider, "src/pic", ".agipic")?.map(
                        |(path, resource_number)| ProjectBuildResourceInput::PicJSON {
                            resource_number,
                            path,
                        },
                    ),
                )
                .chain(
                    scan_resource_src_dir(&self.file_provider, "src/sound", ".agisound")?.map(
                        |(path, resource_number)| ProjectBuildResourceInput::RawResourceData {
                            resource_type: ResourceType::SOUND,
                            resource_number,
                            path,
                        },
                    ),
                )
                .chain(
                    scan_resource_src_dir(&self.file_provider, "src/view", ".agiview")?.map(
                        |(path, resource_number)| ProjectBuildResourceInput::RawResourceData {
                            resource_type: ResourceType::VIEW,
                            resource_number,
                            path,
                        },
                    ),
                ),
        )
    }

    pub fn build(&self) -> Result<(), BuildError> {
        // Paths given to the file provider are relative to the project root
        self.file_provider.create_dir_all("build")?;

        let word_list = words_txt::parse_word_list(
            self.file_provider
                .read_file_utf8(&self.source_file("words.txt"))?
                .as_str(),
        )
        .map_err(DecodingError::WordListSyntaxError)?;
        let object_list: ObjectList = serde_json::from_reader(
            self.file_provider
                .open_file(&self.source_file("object.json"))?,
        )
        .map_err(DecodingError::SerdeJsonError)?;

        let context = ProjectBuildContext {
            agi_version: self.config.agi_version.clone(),
            object_list,
            word_list,
        };

        let encoded_resources = self
            .scan_build_resource_inputs()?
            .map(|input| input.encode(&self.file_provider, &context))
            .collect::<Result<Vec<_>, _>>()?;

        let mut volumes = EncodedResourceVolumeCollection::pack_resources(
            encoded_resources,
            self.read_explicit_volume_config()?,
            0xfffff,
        )?;
        volumes.set_header_volume_numbers();

        let output_project = Project::new(self.file_provider.clone(), Some(self.config.clone()));
        output_project.resource_collection().lock().unwrap().dirs =
            ResourceDirs::from_dir_entries(volumes.build_dir_entries());
        output_project.write_dir_files()?;
        output_project.write_volumes(&volumes)?;

        info!("Writing WORDS.TOK");
        output_project.write_words_tok(&context.word_list)?;
        info!("Writing OBJECT");
        output_project.write_object(&context.object_list)?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf};

    use similar_asserts::assert_eq;

    use crate::{
        agi_version::{AGIMajorVersion, AGIVersion},
        object_list::ObjectList,
        picture::Picture,
        project::{Project, ProjectConfig},
        resources::{ResourceType, encode::Encode},
    };

    /// Writes a project with sources but no directory or volume files.
    fn write_source_only_project(root: &PathBuf) {
        let _ = fs::remove_dir_all(root);
        fs::create_dir_all(root.join("src/logic")).unwrap();
        fs::create_dir_all(root.join("src/view")).unwrap();
        fs::write(root.join("words.txt"), "0: a the\n1: anyword\n2: look").unwrap();
        fs::write(
            root.join("object.json"),
            r#"{"objects":[{"name":"?","startingRoomNumber":0}],"maxAnimatedObjects":16}"#,
        )
        .unwrap();
        fs::write(root.join("src/logic/0.agilogic"), "return();\n").unwrap();
        fs::write(root.join("src/view/1.agiview"), [1, 2, 3, 4]).unwrap();
    }

    fn build_and_check(root: PathBuf) {
        write_source_only_project(&root);

        let result = Project::new(root.clone(), None).build();
        assert!(result.is_ok(), "{}", result.err().unwrap());

        let build = root.join("build");
        for filename in [
            "LOGDIR",
            "PICDIR",
            "SNDDIR",
            "VIEWDIR",
            "VOL.0",
            "WORDS.TOK",
            "OBJECT",
        ] {
            assert!(build.join(filename).is_file(), "missing {}", filename);
            assert!(!root.join(filename).exists(), "{} outside build/", filename);
        }
        // LOGIC.0 has one entry, VIEW.1 has an empty slot followed by one entry
        assert_eq!(fs::read(build.join("LOGDIR")).unwrap().len(), 3);
        assert_eq!(fs::read(build.join("VIEWDIR")).unwrap().len(), 6);

        let built = Project::new(build, None);
        assert_eq!(built.decode_word_list().unwrap().words.is_empty(), false);
        assert_eq!(
            built.decode_object_list().unwrap(),
            serde_json::from_str::<ObjectList>(
                &fs::read_to_string(root.join("object.json")).unwrap()
            )
            .unwrap()
        );

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn test_build_project_laid_out_by_the_typescript_version() {
        let root = std::env::temp_dir().join(format!("agikit-build-ts-{}", std::process::id()));
        write_source_only_project(&root);
        for filename in ["words.txt", "object.json"] {
            fs::rename(root.join(filename), root.join("src").join(filename)).unwrap();
        }
        fs::write(
            root.join("agikit-project.json"),
            r#"{"agiVersion": {"major": 2, "minor": 915}}"#,
        )
        .unwrap();

        let project = Project::new(root.clone(), None);
        assert!(project.word_list_source_path().ends_with("src/words.txt"));
        let result = project.build();
        assert!(result.is_ok(), "{}", result.err().unwrap());
        assert!(root.join("build/WORDS.TOK").is_file());
        assert!(root.join("build/OBJECT").is_file());

        fs::remove_dir_all(root).unwrap();
    }

    /// Builds every resource type into two volumes, then reads them all back.
    fn build_and_read_back(agi_version: AGIVersion, name: &str) {
        let root = std::env::temp_dir().join(format!("agikit-{}-{}", name, std::process::id()));
        write_source_only_project(&root);
        fs::create_dir_all(root.join("src/pic")).unwrap();
        fs::create_dir_all(root.join("src/sound")).unwrap();

        // Repetitive enough that AGI3 compresses them
        let message = "hello ".repeat(20);
        let view = [1, 2, 3, 4].repeat(100);
        let sound = [5, 6, 7];
        fs::write(
            root.join("src/logic/2.agilogic"),
            format!("print(\"{}\");\nreturn();\n", message),
        )
        .unwrap();
        fs::write(root.join("src/view/1.agiview"), &view).unwrap();
        fs::write(root.join("src/sound/3.agisound"), sound).unwrap();
        fs::write(root.join("src/pic/4.agipic"), r#"{"commands":[]}"#).unwrap();
        fs::write(
            root.join("resourceVolumes.json"),
            r#"[{"number":1,"resources":{"LOGIC":[2],"VIEW":[1],"SOUND":[],"PIC":[4]}}]"#,
        )
        .unwrap();

        let config = ProjectConfig::new(agi_version.clone(), "GAME".to_string());
        let result = Project::new(root.clone(), Some(config.clone())).build();
        assert!(result.is_ok(), "{}", result.err().unwrap());

        let built = Project::new(root.join("build"), Some(config));
        let read = |resource_type, resource_number| {
            built
                .read_resource_data(resource_type, resource_number)
                .map(|resource| resource.data)
                .map_err(|error| error.to_string())
                .unwrap()
        };

        assert_eq!(read(ResourceType::VIEW, 1), view);
        assert_eq!(read(ResourceType::SOUND, 3), sound);
        let picture: Picture = serde_json::from_str(r#"{"commands":[]}"#).unwrap();
        assert_eq!(
            read(ResourceType::PIC, 4),
            picture
                .encode_to_vec(agi_version.major == AGIMajorVersion::AGI3)
                .ok()
                .unwrap()
        );
        assert!(!read(ResourceType::LOGIC, 0).is_empty());
        let logic = built.decode_logic(2).ok().unwrap();
        assert!(logic.messages.values().any(|found| *found == message));

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn test_read_back_built_agi2_resources() {
        build_and_read_back(AGIVersion::default_v2(), "agi2");
    }

    #[test]
    fn test_read_back_built_agi3_resources() {
        build_and_read_back(AGIVersion::default_v3(), "agi3");
    }

    #[test]
    fn test_extract_with_relative_base_path() {
        let root = PathBuf::from(format!(
            "../../target/agikit-extract-relative-{}",
            std::process::id()
        ));
        write_source_only_project(&root);
        Project::new(root.clone(), None).build().ok().unwrap();

        let output = root.join("extracted");
        for dir in ["src/logic", "src/view"] {
            fs::create_dir_all(output.join(dir)).unwrap();
        }
        let mut output_project = Project::new(output.clone(), None);
        Project::new(root.join("build"), None)
            .extract(&mut output_project, None)
            .ok()
            .unwrap();

        for filename in ["words.txt", "object.json", "agikit-project.json"] {
            assert!(output.join(filename).is_file(), "missing {}", filename);
        }

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn test_build_source_only_project() {
        build_and_check(
            std::env::temp_dir().join(format!("agikit-build-absolute-{}", std::process::id())),
        );
    }

    #[test]
    fn test_build_with_relative_base_path() {
        // cargo runs tests from the package directory
        build_and_check(PathBuf::from(format!(
            "../../target/agikit-build-relative-{}",
            std::process::id()
        )));
    }
}
