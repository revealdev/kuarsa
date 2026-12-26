//! Synchronous JSON interface. macOS serializes vault calls on its IO queue.
//! Vim has a separate lock so navigation never waits on a directory scan.
use kuarsa_modal::Vim;
use kuarsa_vault::Vault;
use serde_json::{json, Value};
use std::ffi::{c_char, CStr, CString};
use std::io::{Error, ErrorKind};
use std::path::Path;
use std::sync::{LazyLock, Mutex};

static VAULT: LazyLock<Mutex<Vault>> = LazyLock::new(Default::default);
static VIM: LazyLock<Mutex<Vim>> = LazyLock::new(Default::default);

fn dispatch(req: Value) -> Result<Value, Error> {
    let invalid = || Error::new(ErrorKind::InvalidInput, "Invalid command or missing field");
    let field = |name: &str| req[name].as_str().ok_or_else(invalid);
    let op = field("op")?;
    if op == "key" || op == "reset" {
        let mut vim = VIM.lock().map_err(|_| Error::other("Editor unavailable"))?;
        if op == "reset" {
            vim.reset();
            return Ok(json!({}));
        }
        return Ok(json!(vim.key(
            req["text"].as_str(),
            req["offset"].as_u64().ok_or_else(invalid)? as usize,
            field("key")?
        )));
    }

    let mut vault = VAULT
        .lock()
        .map_err(|_| Error::other("Vault unavailable"))?;
    let path = || field("path");
    Ok(match op {
        "open" => {
            *vault = Vault::open(Path::new(path()?))?;
            json!(vault.list())
        }
        "location" => json!({"url": vault.location(path()?, req["existing"] == true)?}),
        "read" => json!({"text": vault.read(path()?)?}),
        "links" => json!({"paths": vault.backlinks(path()?)}),
        "resolve" => json!({"path": vault.resolve(path()?, field("target")?)}),
        "search" => json!({"hits": vault.search(field("query")?, req["content"] == true)}),
        "create" => {
            vault.create(path()?, req["folder"] == true, field("text")?)?;
            json!(vault.list())
        }
        "save" => {
            vault.save(path()?, field("text")?)?;
            json!({})
        }
        _ => return Err(invalid()),
    })
}

/// # Safety
/// Supply a valid NUL-terminated JSON string for the duration of this call.
/// Free the returned allocation once with kuarsa_free.
#[no_mangle]
pub unsafe extern "C" fn kuarsa_call(request: *const c_char) -> *mut c_char {
    let result = std::panic::catch_unwind(|| {
        let data = CStr::from_ptr(request).to_bytes();
        let req = serde_json::from_slice(data)?;
        dispatch(req)
    })
    .unwrap_or_else(|_| Err(Error::other("Internal error")));
    let reply = result.unwrap_or_else(|error| json!({"error": error.to_string()}));
    CString::new(reply.to_string()).unwrap().into_raw()
}

/// # Safety
/// Only pass a still-owned pointer returned by kuarsa_call.
#[no_mangle]
pub unsafe extern "C" fn kuarsa_free(reply: *mut c_char) {
    drop(CString::from_raw(reply));
}

#[test]
fn bridge_roundtrip() {
    let req = CString::new(r#"{"op":"key","text":"a🌿z","offset":1,"key":"l"}"#).unwrap();
    unsafe {
        let ptr = kuarsa_call(req.as_ptr());
        let reply: Value = serde_json::from_slice(CStr::from_ptr(ptr).to_bytes()).unwrap();
        kuarsa_free(ptr);
        assert_eq!(reply["cursor"], 3);
    }
    assert!(dispatch(json!({"op":"save"})).is_err());
}
