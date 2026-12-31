//! File access for wasm builds, which have no filesystem of their own: JavaScript passes one in.

use std::{
    io::{self, Cursor},
    path::PathBuf,
};

use wasm_bindgen::{JsValue, prelude::wasm_bindgen};
use web_sys::js_sys::{Array, Object, Reflect, Uint8Array};

use crate::resources::file_provider::{FileProvider, ReadSeek, WritableFileProvider};

#[wasm_bindgen(typescript_custom_section)]
const FILE_SYSTEM_TYPE: &'static str = r#"
/**
 * The file access agikit needs. Node's `fs` module can be passed as it is; anything else, such as
 * an in-memory map, needs these methods. They have to be synchronous.
 */
export interface FileSystem {
  existsSync(path: string): boolean;
  readFileSync(path: string): Uint8Array;
  readdirSync(path: string): string[];
  writeFileSync(path: string, data: Uint8Array): void;
  mkdirSync(path: string, options: { recursive: true }): unknown;
}
"#;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(typescript_type = "FileSystem")]
    pub type JsFileSystem;

    #[wasm_bindgen(method, catch, js_name = "existsSync")]
    fn exists_sync(this: &JsFileSystem, path: &str) -> Result<bool, JsValue>;

    #[wasm_bindgen(method, catch, js_name = "readFileSync")]
    fn read_file_sync(this: &JsFileSystem, path: &str) -> Result<Uint8Array, JsValue>;

    #[wasm_bindgen(method, catch, js_name = "readdirSync")]
    fn readdir_sync(this: &JsFileSystem, path: &str) -> Result<Array, JsValue>;

    #[wasm_bindgen(method, catch, js_name = "writeFileSync")]
    fn write_file_sync(this: &JsFileSystem, path: &str, data: Uint8Array) -> Result<(), JsValue>;

    #[wasm_bindgen(method, catch, js_name = "mkdirSync")]
    fn mkdir_sync(this: &JsFileSystem, path: &str, options: &Object) -> Result<(), JsValue>;
}

/// A `FileProvider` for the files under `base_path` in a JavaScript `FileSystem`
pub struct JsFileProvider {
    file_system: JsValue,
    base_path: PathBuf,
}

impl JsFileProvider {
    pub fn new(file_system: &JsFileSystem, base_path: &str) -> Self {
        let file_system: &JsValue = file_system.as_ref();
        Self {
            file_system: file_system.clone(),
            base_path: PathBuf::from(base_path),
        }
    }

    /// The same file system, rooted somewhere else
    pub fn with_base_path(&self, base_path: &str) -> Self {
        Self {
            file_system: self.file_system.clone(),
            base_path: PathBuf::from(base_path),
        }
    }

    fn file_system(&self) -> &JsFileSystem {
        wasm_bindgen::JsCast::unchecked_ref(&self.file_system)
    }

    fn full_path(&self, path: &str) -> String {
        let full_path = self.base_path.join(path).to_string_lossy().into_owned();
        if full_path.is_empty() {
            ".".to_string()
        } else {
            full_path
        }
    }
}

fn io_error(error: JsValue) -> io::Error {
    let property = |name: &str| {
        Reflect::get(&error, &JsValue::from_str(name))
            .ok()
            .and_then(|value| value.as_string())
    };
    let kind = match property("code").as_deref() {
        Some("ENOENT") => io::ErrorKind::NotFound,
        _ => io::ErrorKind::Other,
    };
    let message = property("message").unwrap_or_else(|| format!("{error:?}"));

    io::Error::new(kind, message)
}

impl FileProvider for JsFileProvider {
    fn base_path(&self) -> String {
        self.base_path.to_string_lossy().into_owned()
    }

    fn exists(&self, path: &str) -> bool {
        self.file_system()
            .exists_sync(&self.full_path(path))
            .unwrap_or(false)
    }

    fn open_file<'a>(&'a self, path: &str) -> Result<Box<dyn ReadSeek + 'a>, io::Error> {
        Ok(Box::new(Cursor::new(self.read_file_bytes(path)?)))
    }

    fn read_file_bytes(&self, path: &str) -> Result<Vec<u8>, io::Error> {
        self.file_system()
            .read_file_sync(&self.full_path(path))
            .map(|data| data.to_vec())
            .map_err(io_error)
    }

    fn list_files(&self, path: Option<&str>) -> Result<Vec<String>, io::Error> {
        let filenames = self
            .file_system()
            .readdir_sync(&self.full_path(path.unwrap_or("")))
            .map_err(io_error)?;

        Ok(filenames
            .iter()
            .filter_map(|filename| filename.as_string())
            .collect())
    }
}

impl WritableFileProvider for JsFileProvider {
    fn write_file(&self, path: &str, data: &[u8]) -> Result<(), io::Error> {
        // a copy, so that the file system may keep it: a view of wasm memory would not survive
        self.file_system()
            .write_file_sync(&self.full_path(path), Uint8Array::from(data))
            .map_err(io_error)
    }

    fn create_dir_all(&self, path: &str) -> Result<(), io::Error> {
        let options = Object::new();
        Reflect::set(&options, &"recursive".into(), &true.into()).map_err(io_error)?;
        self.file_system()
            .mkdir_sync(&self.full_path(path), &options)
            .map_err(io_error)
    }
}
