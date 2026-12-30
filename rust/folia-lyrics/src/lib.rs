//! JS bindings for `reference/lyrics.cjs`: generated from the signatures in `port.rs` by rust-anything.
//! Regenerate with `rust-anything refresh` after changing them.

use napi_derive::napi;

pub mod js;
pub mod port;
pub mod wire;

#[allow(unused_imports)]
use serde_json::Value;

/// mimalloc: faster than the system allocator per call, and batches on all cores do not
/// serialize on it.
#[cfg(feature = "global-allocator")]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

pub mod utf16;

fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| (*s).to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "unknown panic".into())
}

#[allow(dead_code)]
fn run<T>(f: impl FnOnce() -> Result<T, String>) -> napi::Result<T> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(result) => result.map_err(napi::Error::from_reason),
        Err(payload) => Err(napi::Error::from_reason(format!(
            "Rust panic: {}",
            panic_message(&*payload)
        ))),
    }
}

/// `fixMojibake`.
#[napi(js_name = "fixMojibake")]
pub fn fix_mojibake(s: String) -> napi::Result<String> {
    crate::run(move || {
        let out = port::fix_mojibake(s)?;
        crate::js::to_json(&out)
    })
}

/// `parseLyricToLines`.
#[napi(js_name = "parseLyricToLines")]
pub fn parse_lyric_to_lines(raw: String) -> napi::Result<String> {
    crate::run(move || {
        let out = port::parse_lyric_to_lines(raw)?;
        crate::js::to_json(&out)
    })
}

/// `lrcFrom`.
#[napi(js_name = "lrcFrom")]
pub fn lrc_from(raw: String) -> napi::Result<String> {
    crate::run(move || {
        let out = port::lrc_from(raw)?;
        crate::js::to_json(&out)
    })
}

/// `openSubsonicLrc`.
#[napi(js_name = "openSubsonicLrc")]
pub fn open_subsonic_lrc(raw: String) -> napi::Result<String> {
    crate::run(move || {
        let out = port::open_subsonic_lrc(raw)?;
        crate::js::to_json(&out)
    })
}

/// `krcToStructured`.
#[napi(js_name = "krcToStructured")]
pub fn krc_to_structured(raw: String) -> napi::Result<String> {
    crate::run(move || {
        let out = port::krc_to_structured(raw)?;
        crate::js::to_json(&out)
    })
}

/// `enhancedLrcFrom`.
#[napi(js_name = "enhancedLrcFrom")]
pub fn enhanced_lrc_from(raw: String) -> napi::Result<String> {
    crate::run(move || {
        let out = port::enhanced_lrc_from(raw)?;
        crate::js::to_json(&out)
    })
}

// ---- the binary wire ------------------------------------------------------------------------

type WireBuffers = (
    napi::bindgen_prelude::Uint8Array,
    napi::bindgen_prelude::Uint8Array,
    napi::bindgen_prelude::Uint32Array,
);

thread_local! {
    static WIRE: std::cell::RefCell<Option<WireBuffers>> = const { std::cell::RefCell::new(None) };
    static PENDING: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
    static SCRATCH: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Registers the argument, result and argument-length buffers `index.cjs` uses.
#[napi(js_name = "rustAnythingWireInit")]
pub fn rust_anything_wire_init(
    input: napi::bindgen_prelude::Uint8Array,
    output: napi::bindgen_prelude::Uint8Array,
    mut len: napi::bindgen_prelude::Uint32Array,
) {
    WIRE.with(|w| {
        let mut w = w.borrow_mut();
        if let Some((_, _, old)) = w.as_mut() {
            // SAFETY: the call is synchronous; JS does not touch `wLen` until it returns.
            let old = unsafe { old.as_mut() };
            if let Some(owner) = old.get_mut(1) {
                *owner = 0;
            }
        }
        // SAFETY: the call is synchronous; JS does not touch `wLen` until it returns.
        if let Some(owner) = unsafe { len.as_mut() }.get_mut(1) {
            *owner = 1;
        }
        *w = Some((input, output, len));
    });
}

/// Copies a result that did not fit into the (now larger) result buffer.
#[napi(js_name = "rustAnythingWireFlush")]
pub fn rust_anything_wire_flush() -> f64 {
    let bytes = PENDING.with(|p| std::mem::take(&mut *p.borrow_mut()));
    WIRE.with(|w| {
        let mut w = w.borrow_mut();
        let Some((_, output, _)) = w.as_mut() else {
            return -1.0;
        };
        // SAFETY: the call is synchronous; JS does not touch `output` until it returns.
        let out = unsafe { output.as_mut() };
        let n = bytes.len().min(out.len());
        out[..n].copy_from_slice(&bytes[..n]);
        n as f64
    })
}

/// Reads the argument bytes (`wLen[0]` of them), runs `f`, and writes its result; a negative
/// return is the size of a result that did not fit, kept for `rustAnythingWireFlush`.
fn wire_io(
    f: impl FnOnce(&mut wire::Reader, &mut wire::Writer) -> Result<(), String>,
) -> napi::Result<f64> {
    WIRE.with(|cell| {
        let mut guard = cell.borrow_mut();
        let Some((input, output, len)) = guard.as_mut() else {
            return Err(napi::Error::from_reason(
                "rust-anything: the wire buffers are not registered",
            ));
        };
        let len = (len.first().copied().unwrap_or(0) as usize).min(input.len());
        let mut w = wire::Writer(SCRATCH.with(|s| std::mem::take(&mut *s.borrow_mut())));
        w.0.clear();
        let result = run(|| f(&mut wire::Reader::new(&input[..len]), &mut w));
        let keep = |w: wire::Writer| SCRATCH.with(|s| *s.borrow_mut() = w.0);
        match result {
            // A result of another shape than the TS type: JS runs the call through JSON.
            Err(e) if e.reason.starts_with(wire::MISMATCH) => {
                keep(w);
                return Ok(f64::NAN);
            }
            Err(e) => {
                keep(w);
                let mut m = wire::Writer::default();
                m.string16(&e.reason);
                // SAFETY: the call is synchronous; JS does not touch `output` until it returns.
                let out = unsafe { output.as_mut() };
                if m.0.len() > out.len() {
                    return Err(e);
                }
                out[..m.0.len()].copy_from_slice(&m.0);
                return Ok(f64::INFINITY);
            }
            Ok(()) => {}
        }
        // SAFETY: the call is synchronous; JS does not touch `output` until it returns.
        let out = unsafe { output.as_mut() };
        let n = w.0.len();
        if n > out.len() {
            PENDING.with(|p| *p.borrow_mut() = w.0);
            return Ok(-(n as f64));
        }
        out[..n].copy_from_slice(&w.0);
        keep(w);
        Ok(n as f64)
    })
}

static S_FIX_MOJIBAKE_OUT: wire::Schema = wire::Schema::Dyn;

/// `fixMojibake` over the binary wire.
#[napi(js_name = "fixMojibakeWire")]
pub fn fix_mojibake_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let s: String = r.string16()?;
        let out = &port::fix_mojibake(s)?;
        wire::write_value(w, out, &S_FIX_MOJIBAKE_OUT)?;
        Ok(())
    })
}

static S_PARSE_LYRIC_TO_LINES_OUT: wire::Schema = wire::Schema::Dyn;

/// `parseLyricToLines` over the binary wire.
#[napi(js_name = "parseLyricToLinesWire")]
pub fn parse_lyric_to_lines_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let raw: String = r.string16()?;
        let out = &port::parse_lyric_to_lines(raw)?;
        wire::write_value(w, out, &S_PARSE_LYRIC_TO_LINES_OUT)?;
        Ok(())
    })
}

static S_LRC_FROM_OUT: wire::Schema = wire::Schema::Dyn;

/// `lrcFrom` over the binary wire.
#[napi(js_name = "lrcFromWire")]
pub fn lrc_from_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let raw: String = r.string16()?;
        let out = &port::lrc_from(raw)?;
        wire::write_value(w, out, &S_LRC_FROM_OUT)?;
        Ok(())
    })
}

static S_OPEN_SUBSONIC_LRC_OUT: wire::Schema = wire::Schema::Dyn;

/// `openSubsonicLrc` over the binary wire.
#[napi(js_name = "openSubsonicLrcWire")]
pub fn open_subsonic_lrc_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let raw: String = r.string16()?;
        let out = &port::open_subsonic_lrc(raw)?;
        wire::write_value(w, out, &S_OPEN_SUBSONIC_LRC_OUT)?;
        Ok(())
    })
}

static S_KRC_TO_STRUCTURED_OUT: wire::Schema = wire::Schema::Dyn;

/// `krcToStructured` over the binary wire.
#[napi(js_name = "krcToStructuredWire")]
pub fn krc_to_structured_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let raw: String = r.string16()?;
        let out = &port::krc_to_structured(raw)?;
        wire::write_value(w, out, &S_KRC_TO_STRUCTURED_OUT)?;
        Ok(())
    })
}

static S_ENHANCED_LRC_FROM_OUT: wire::Schema = wire::Schema::Dyn;

/// `enhancedLrcFrom` over the binary wire.
#[napi(js_name = "enhancedLrcFromWire")]
pub fn enhanced_lrc_from_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let raw: String = r.string16()?;
        let out = &port::enhanced_lrc_from(raw)?;
        wire::write_value(w, out, &S_ENHANCED_LRC_FROM_OUT)?;
        Ok(())
    })
}
