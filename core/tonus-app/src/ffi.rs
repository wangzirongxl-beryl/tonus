//! Fixed 7-symbol `cabi-bytes` v1 boundary matching `core/include/spina_kernel.h` verbatim.
//! `catch_unwind` lives strictly here; all domain crates remain panic-free.

#![allow(unsafe_code)]

use crate::state::AppState;
use crate::types::{
    CommandEnvelope, DispatchResponse, EffectsResponse, OpenConfig, OpenResponse,
    SPINA_KERNEL_ABI_VERSION,
};
use serde_json::Map;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr;
use std::slice;

pub struct SpinaKernelHandle {
    state: AppState,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct SpinaBuf {
    pub ptr: *mut u8,
    pub len: usize,
    pub cap: usize,
}

impl SpinaBuf {
    pub const EMPTY: Self = Self {
        ptr: ptr::null_mut(),
        len: 0,
        cap: 0,
    };

    fn from_vec(mut v: Vec<u8>) -> Self {
        let len = v.len();
        let cap = v.capacity();
        let ptr = v.as_mut_ptr();
        std::mem::forget(v);
        Self { ptr, len, cap }
    }
}

unsafe fn write_buf(out_buf: *mut SpinaBuf, bytes: Vec<u8>) {
    if !out_buf.is_null() {
        *out_buf = SpinaBuf::from_vec(bytes);
    }
}

fn err_buf(code: i32, msg: &str) -> (i32, Vec<u8>) {
    let resp = DispatchResponse {
        ok: false,
        rev: 0,
        value: None,
        error: Some(msg.to_string()),
    };
    let bytes = serde_json::to_vec(&resp).unwrap_or_else(|_| b"{\"ok\":false,\"rev\":0}".to_vec());
    (code, bytes)
}

fn guard_ffi_call<F>(panic_msg: &str, out_buf: *mut SpinaBuf, f: F) -> i32
where
    F: FnOnce() -> (i32, Vec<u8>),
{
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok((rc, bytes)) => {
            unsafe { write_buf(out_buf, bytes) };
            rc
        }
        Err(_) => {
            let (_, bytes) = err_buf(255, panic_msg);
            unsafe { write_buf(out_buf, bytes) };
            255
        }
    }
}

#[no_mangle]
pub extern "C" fn spina_kernel_abi_version() -> u32 {
    SPINA_KERNEL_ABI_VERSION
}

#[no_mangle]
pub extern "C" fn spina_kernel_open(
    cfg_ptr: *const u8,
    cfg_len: usize,
    out_handle: *mut *mut SpinaKernelHandle,
    out_buf: *mut SpinaBuf,
) -> i32 {
    if out_handle.is_null() || out_buf.is_null() {
        return 1;
    }
    unsafe {
        *out_handle = ptr::null_mut();
        *out_buf = SpinaBuf::EMPTY;
    }
    guard_ffi_call("internal panic in spina_kernel_open", out_buf, || {
        let cfg: OpenConfig = if cfg_ptr.is_null() || cfg_len == 0 {
            OpenConfig::default()
        } else {
            let bytes = unsafe { slice::from_raw_parts(cfg_ptr, cfg_len) };
            match serde_json::from_slice(bytes) {
                Ok(c) => c,
                Err(e) => return err_buf(2, &format!("invalid open config: {e}")),
            }
        };
        let mut state = AppState::new();
        if let Some(hint) = cfg.tuner_hint_dismissed {
            state.tuner_hint_dismissed = hint;
        }
        if let Some(raw) = cfg.persisted_json.as_deref() {
            if let Err(e) = state.load_persisted_json(raw) {
                // Fail closed against overwriting unreadable or future-schema state files
                // until the shell explicitly acknowledges the error or loads valid JSON.
                state.persisted_load_error = Some(e);
                state.persisted_load_blocked = true;
            }
        }
        let persisted_load_error = state.persisted_load_error.clone();
        let resp = OpenResponse {
            snapshot: state.snapshot(),
            abi_version: SPINA_KERNEL_ABI_VERSION,
            persisted_load_error,
            extra: Map::new(),
        };
        match serde_json::to_vec(&resp) {
            Ok(bytes) => {
                let boxed = Box::new(SpinaKernelHandle { state });
                unsafe {
                    *out_handle = Box::into_raw(boxed);
                }
                (0, bytes)
            }
            Err(e) => err_buf(3, &format!("serialize open response failed: {e}")),
        }
    })
}

#[no_mangle]
pub extern "C" fn spina_kernel_dispatch(
    handle: *mut SpinaKernelHandle,
    cmd_ptr: *const u8,
    cmd_len: usize,
    out_buf: *mut SpinaBuf,
) -> i32 {
    if handle.is_null() || cmd_ptr.is_null() || out_buf.is_null() {
        return 1;
    }
    unsafe {
        *out_buf = SpinaBuf::EMPTY;
    }
    let res = catch_unwind(AssertUnwindSafe(|| {
        let h = unsafe { &mut *handle };
        let bytes = unsafe { slice::from_raw_parts(cmd_ptr, cmd_len) };
        let env: CommandEnvelope = match serde_json::from_slice(bytes) {
            Ok(c) => c,
            Err(e) => return err_buf(2, &format!("invalid command json: {e}")),
        };
        let resp = h.state.dispatch(&env.cmd, &env.payload);
        let rc = if resp.ok { 0 } else { 4 };
        match serde_json::to_vec(&resp) {
            Ok(b) => (rc, b),
            Err(e) => err_buf(3, &format!("serialize dispatch response failed: {e}")),
        }
    }));
    match res {
        Ok((rc, bytes)) => {
            unsafe { write_buf(out_buf, bytes) };
            rc
        }
        Err(_) => {
            let (_, bytes) = err_buf(255, "internal panic in spina_kernel_dispatch");
            unsafe { write_buf(out_buf, bytes) };
            255
        }
    }
}

#[no_mangle]
pub extern "C" fn spina_kernel_snapshot(
    handle: *mut SpinaKernelHandle,
    out_buf: *mut SpinaBuf,
) -> i32 {
    if handle.is_null() || out_buf.is_null() {
        return 1;
    }
    unsafe {
        *out_buf = SpinaBuf::EMPTY;
    }
    let res = catch_unwind(AssertUnwindSafe(|| {
        let h = unsafe { &*handle };
        let snap = h.state.snapshot();
        match serde_json::to_vec(&snap) {
            Ok(b) => (0, b),
            Err(e) => err_buf(3, &format!("serialize snapshot failed: {e}")),
        }
    }));
    match res {
        Ok((rc, bytes)) => {
            unsafe { write_buf(out_buf, bytes) };
            rc
        }
        Err(_) => {
            let (_, bytes) = err_buf(255, "internal panic in spina_kernel_snapshot");
            unsafe { write_buf(out_buf, bytes) };
            255
        }
    }
}

#[no_mangle]
pub extern "C" fn spina_kernel_poll_effects(
    handle: *mut SpinaKernelHandle,
    max_items: u32,
    out_buf: *mut SpinaBuf,
) -> i32 {
    if handle.is_null() || out_buf.is_null() {
        return 1;
    }
    unsafe {
        *out_buf = SpinaBuf::EMPTY;
    }
    let res = catch_unwind(AssertUnwindSafe(|| {
        let h = unsafe { &mut *handle };
        let (effects, remaining) = h.state.poll_effects(max_items as usize);
        let resp = EffectsResponse { effects, remaining };
        match serde_json::to_vec(&resp) {
            Ok(b) => (0, b),
            Err(e) => err_buf(3, &format!("serialize effects failed: {e}")),
        }
    }));
    match res {
        Ok((rc, bytes)) => {
            unsafe { write_buf(out_buf, bytes) };
            rc
        }
        Err(_) => {
            let (_, bytes) = err_buf(255, "internal panic in spina_kernel_poll_effects");
            unsafe { write_buf(out_buf, bytes) };
            255
        }
    }
}

#[no_mangle]
pub extern "C" fn spina_kernel_close(handle: *mut SpinaKernelHandle) {
    if handle.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        unsafe { drop(Box::from_raw(handle)) };
    }));
}

#[no_mangle]
pub extern "C" fn spina_buf_free(buf: SpinaBuf) {
    if buf.ptr.is_null() || buf.cap == 0 {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        unsafe {
            let _ = Vec::from_raw_parts(buf.ptr, buf.len, buf.cap);
        }
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_json_and_free(buf: SpinaBuf) -> serde_json::Value {
        let v = unsafe {
            serde_json::from_slice(slice::from_raw_parts(buf.ptr, buf.len)).unwrap()
        };
        spina_buf_free(buf);
        v
    }

    #[test]
    fn guard_ffi_call_catches_panic_and_returns_255() {
        let mut buf = SpinaBuf::EMPTY;
        let rc = guard_ffi_call("synthetic panic", &mut buf, || {
            panic!("boom");
        });
        assert_eq!(rc, 255);
        assert!(!buf.ptr.is_null());
        let v = read_json_and_free(buf);
        assert_eq!(v["ok"], false);
        assert_eq!(v["error"], "synthetic panic");
    }

    #[test]
    fn null_args_and_empty_frees_are_safe() {
        let mut h: *mut SpinaKernelHandle = ptr::null_mut();
        let mut buf = SpinaBuf::EMPTY;
        assert_eq!(spina_kernel_open(ptr::null(), 0, ptr::null_mut(), &mut buf), 1);
        assert_eq!(spina_kernel_open(ptr::null(), 0, &mut h, ptr::null_mut()), 1);
        assert_eq!(spina_kernel_dispatch(ptr::null_mut(), b"{}".as_ptr(), 2, &mut buf), 1);
        assert_eq!(spina_kernel_snapshot(ptr::null_mut(), &mut buf), 1);
        assert_eq!(spina_kernel_poll_effects(ptr::null_mut(), 8, &mut buf), 1);
        spina_kernel_close(ptr::null_mut());
        spina_buf_free(SpinaBuf::EMPTY);
        spina_buf_free(SpinaBuf { ptr: ptr::null_mut(), len: 10, cap: 10 });
    }
}
