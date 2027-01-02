//! Native Node bindings for agikit-core: a proof of concept beside the wasm bindings.
//! The JavaScript API mirrors the wasm one, so that a loader can use either.

use std::{
    io::{self, Cursor},
    path::PathBuf,
};

use agikit_core::{
    logic::logic_script::format::format_logic_script,
    project::Project,
    resources::file_provider::{FileProvider, ReadSeek, WritableFileProvider},
};
use napi::{
    Env,
    bindgen_prelude::{
        FnArgs, FromNapiValue, Function, JsObjectValue, JsValuesTupleIntoVec, Object, ObjectRef,
        Uint8Array, Unknown,
    },
    sys,
};
use napi_derive::napi;

/// A `FileProvider` over a JavaScript `FileSystem`. The calls into JavaScript are synchronous and
/// only valid on the thread that called us, so this must not outlive that call.
struct NativeFileProvider {
    env: Env,
    /// Only ever `None` while being dropped
    file_system: Option<ObjectRef<false>>,
    base_path: PathBuf,
}

impl NativeFileProvider {
    fn new(env: Env, file_system: Object, base_path: &str) -> napi::Result<Self> {
        Ok(Self {
            env,
            file_system: Some(file_system.create_ref()?),
            base_path: PathBuf::from(base_path),
        })
    }

    fn full_path(&self, path: &str) -> String {
        let full_path = self.base_path.join(path).to_string_lossy().into_owned();
        if full_path.is_empty() {
            ".".to_string()
        } else {
            full_path
        }
    }

    /// Calls a method of the file system, with the file system as `this`
    fn call<Args, Return>(&self, method: &str, args: Args) -> Result<Return, io::Error>
    where
        Args: JsValuesTupleIntoVec,
        Return: FromNapiValue,
    {
        let call = || -> napi::Result<Return> {
            let reference = self
                .file_system
                .as_ref()
                .expect("file system already released");
            let file_system = reference.get_value(&self.env)?;
            let function: Function<Args, Return> = file_system.get_named_property(method)?;
            function.apply(file_system, args)
        };

        call().map_err(|error| self.io_error(error))
    }

    /// Converts a failed call into an I/O error. An exception thrown by JavaScript stays pending
    /// until it is taken, and would otherwise be thrown to our caller even if we handle the error.
    fn io_error(&self, error: napi::Error) -> io::Error {
        let env = self.env.raw();
        let mut is_pending = false;
        let mut exception = std::ptr::null_mut();
        // SAFETY: `env` belongs to the call from JavaScript that we are still inside
        let thrown = unsafe {
            sys::napi_is_exception_pending(env, &mut is_pending) == sys::Status::napi_ok
                && is_pending
                && sys::napi_get_and_clear_last_exception(env, &mut exception)
                    == sys::Status::napi_ok
        };

        let property = |name: &str| {
            // SAFETY: as above, and `exception` was just filled in
            let exception = unsafe { Object::from_napi_value(env, exception) }.ok()?;
            exception.get_named_property::<String>(name).ok()
        };
        let (code, message) = if thrown {
            (property("code"), property("message"))
        } else {
            (None, None)
        };
        let kind = match code.as_deref() {
            Some("ENOENT") => io::ErrorKind::NotFound,
            _ => io::ErrorKind::Other,
        };

        io::Error::new(kind, message.unwrap_or_else(|| error.reason.to_string()))
    }
}

impl Drop for NativeFileProvider {
    fn drop(&mut self) {
        // nothing useful can be done if releasing the reference fails
        if let Some(file_system) = self.file_system.take() {
            let _ = file_system.unref(&self.env);
        }
    }
}

impl FileProvider for NativeFileProvider {
    fn base_path(&self) -> String {
        self.base_path.to_string_lossy().into_owned()
    }

    fn exists(&self, path: &str) -> bool {
        self.call("existsSync", FnArgs::from((self.full_path(path),)))
            .unwrap_or(false)
    }

    fn open_file<'a>(&'a self, path: &str) -> Result<Box<dyn ReadSeek + 'a>, io::Error> {
        Ok(Box::new(Cursor::new(self.read_file_bytes(path)?)))
    }

    fn read_file_bytes(&self, path: &str) -> Result<Vec<u8>, io::Error> {
        let data: Uint8Array = self.call("readFileSync", FnArgs::from((self.full_path(path),)))?;
        Ok(data.to_vec())
    }

    fn list_files(&self, path: Option<&str>) -> Result<Vec<String>, io::Error> {
        self.call(
            "readdirSync",
            FnArgs::from((self.full_path(path.unwrap_or("")),)),
        )
    }
}

impl WritableFileProvider for NativeFileProvider {
    fn write_file(&self, path: &str, data: &[u8]) -> Result<(), io::Error> {
        let data = Uint8Array::from(data.to_vec());
        self.call::<_, Unknown>("writeFileSync", FnArgs::from((self.full_path(path), data)))?;
        Ok(())
    }

    fn create_dir_all(&self, path: &str) -> Result<(), io::Error> {
        let mut options = Object::new(&self.env).map_err(|error| self.io_error(error))?;
        options
            .set("recursive", true)
            .map_err(|error| self.io_error(error))?;
        self.call::<_, Unknown>("mkdirSync", FnArgs::from((self.full_path(path), options)))?;
        Ok(())
    }
}

#[napi(js_name = "formatLogicScript")]
pub fn js_format_logic_script(source: String) -> napi::Result<String> {
    format_logic_script(&source).map_err(|error| napi::Error::from_reason(error.to_string()))
}

#[napi(js_name = "buildProject")]
pub fn js_build_project(env: Env, file_system: Object, base_path: String) -> napi::Result<()> {
    let file_provider = NativeFileProvider::new(env, file_system, &base_path)?;
    Project::new(file_provider, None)
        .build()
        .map_err(|error| napi::Error::from_reason(error.to_string()))
}
