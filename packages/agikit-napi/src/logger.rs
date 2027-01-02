//! Sends the core's log messages to a JavaScript logger, as the wasm build's `setLogger` does.

use std::cell::RefCell;

use log::Level;
use napi::{
    Env,
    bindgen_prelude::{FnArgs, Function, JsObjectValue, Object, ObjectRef, Unknown},
};
use napi_derive::napi;

use crate::exception::take_exception;

thread_local! {
    /// The logger belongs to one JavaScript environment, and so to one thread
    static LOGGER: RefCell<Option<(Env, ObjectRef<false>)>> = const { RefCell::new(None) };
}

struct JsLogger;

impl JsLogger {
    fn send(method: &str, message: String) -> Option<()> {
        let env = LOGGER.with_borrow(|logger| logger.as_ref().map(|(env, _)| *env))?;
        // the borrow ends before the call, so that the logger may call back into us
        let target: Object =
            LOGGER.with_borrow(|logger| logger.as_ref()?.1.get_value(&env).ok())?;
        let sent = target
            .get_named_property::<Function<FnArgs<(String,)>, Unknown>>(method)
            .and_then(|function| function.apply(target, FnArgs::from((message,))).map(|_| ()));
        if sent.is_err() {
            // a logger that fails must not fail the work that it is reporting on
            take_exception(&env);
        }
        Some(())
    }
}

impl log::Log for JsLogger {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= Level::Info
    }

    fn log(&self, record: &log::Record) {
        let method = match record.level() {
            Level::Error => "error",
            Level::Warn => "warn",
            Level::Info => "log",
            Level::Debug | Level::Trace => return,
        };
        Self::send(method, record.args().to_string());
    }

    fn flush(&self) {}
}

#[napi(
    js_name = "setLogger",
    ts_args_type = "logger: { error(message: string): void; warn(message: string): void; log(message: string): void }"
)]
pub fn set_logger(env: Env, logger: Object) -> napi::Result<()> {
    let previous = LOGGER.replace(Some((env, logger.create_ref()?)));
    if let Some((env, previous)) = previous {
        previous.unref(&env)?;
    }
    // this fails when the logger is already installed, which is fine
    let _ = log::set_logger(&JsLogger);
    // the log crate drops everything until a maximum level is set
    log::set_max_level(log::LevelFilter::Info);
    Ok(())
}
