use napi::{
    Env,
    bindgen_prelude::{FromNapiValue, JsObjectValue, Object},
    sys,
};

pub struct Exception {
    pub code: Option<String>,
    pub message: Option<String>,
}

/// Takes the exception that a call into JavaScript has left pending, if any. It would otherwise be
/// thrown to our own caller even if we handle the failure, and make further calls fail.
pub fn take_exception(env: &Env) -> Option<Exception> {
    let env = env.raw();
    let mut is_pending = false;
    let mut exception = std::ptr::null_mut();
    // SAFETY: `env` belongs to the call from JavaScript that we are still inside
    let thrown = unsafe {
        sys::napi_is_exception_pending(env, &mut is_pending) == sys::Status::napi_ok
            && is_pending
            && sys::napi_get_and_clear_last_exception(env, &mut exception) == sys::Status::napi_ok
    };
    if !thrown {
        return None;
    }

    let property = |name: &str| {
        // SAFETY: as above, and `exception` was just filled in
        let exception = unsafe { Object::from_napi_value(env, exception) }.ok()?;
        exception.get_named_property::<String>(name).ok()
    };
    Some(Exception {
        code: property("code"),
        message: property("message"),
    })
}
