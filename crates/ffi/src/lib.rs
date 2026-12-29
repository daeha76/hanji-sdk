//! hantarae-sdk C ABI.
//!
//! 규칙
//! - 모든 함수는 상태 코드(`HANTARAE_OK` = 0)를 돌려주고, 결과는 out 포인터로 준다.
//! - 실패하면 `out_err`에 UTF-8 오류 문장을 담는다(NULL 허용). `hantarae_string_free`로 돌려준다.
//! - Rust가 할당한 문자열·바이트는 반드시 대응하는 `*_free`로 돌려준다.
//! - panic은 경계 밖으로 내보내지 않는다(`HANTARAE_ERR_PANIC`).
//! - 한 핸들을 여러 스레드에서 동시에 쓰면 안 된다.

use hantarae_sdk_core::{Error, OutputFormat, PdfOptions, Template};
use std::ffi::{c_char, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr;

pub const HANTARAE_OK: i32 = 0;
pub const HANTARAE_ERR_ARGUMENT: i32 = 1;
pub const HANTARAE_ERR_PANIC: i32 = 2;
// 10 이상은 hantarae_sdk_core::Error::code() 와 같다 (10 열기, 20 데이터, 30 채우기, 40 저장, 50 검증)

pub const HANTARAE_FORMAT_HWPX: i32 = 0;
pub const HANTARAE_FORMAT_HWP: i32 = 1;
pub const HANTARAE_FORMAT_PDF: i32 = 2;

/// 불투명 핸들
pub struct HantaraeTemplate(Template);

unsafe fn set_err(out_err: *mut *mut c_char, msg: &str) {
    if !out_err.is_null() {
        *out_err = CString::new(msg.replace('\0', " ")).map_or(ptr::null_mut(), CString::into_raw);
    }
}

unsafe fn fail(out_err: *mut *mut c_char, e: &Error) -> i32 {
    set_err(out_err, &e.to_string());
    e.code()
}

unsafe fn run(out_err: *mut *mut c_char, f: impl FnOnce() -> i32) -> i32 {
    if !out_err.is_null() {
        *out_err = ptr::null_mut();
    }
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(code) => code,
        Err(_) => {
            set_err(out_err, "엔진 내부 오류(panic)");
            HANTARAE_ERR_PANIC
        }
    }
}

fn to_c(s: String) -> *mut c_char {
    CString::new(s.replace('\0', " ")).map_or(ptr::null_mut(), CString::into_raw)
}

/// SDK 버전. 정적 문자열이라 해제하지 않는다.
#[no_mangle]
pub extern "C" fn hantarae_version() -> *const c_char {
    concat!(env!("CARGO_PKG_VERSION"), "\0").as_ptr().cast()
}

/// 서식을 연다.
///
/// # Safety
/// `data`는 `len` 바이트를 읽을 수 있어야 하고, `out`은 쓸 수 있어야 한다.
#[no_mangle]
pub unsafe extern "C" fn hantarae_open(
    data: *const u8,
    len: usize,
    out: *mut *mut HantaraeTemplate,
    out_err: *mut *mut c_char,
) -> i32 {
    run(out_err, || {
        if data.is_null() || len == 0 || out.is_null() {
            set_err(out_err, "data/out 인자가 비었어요");
            return HANTARAE_ERR_ARGUMENT;
        }
        *out = ptr::null_mut();
        match Template::open(std::slice::from_raw_parts(data, len)) {
            Ok(t) => {
                *out = Box::into_raw(Box::new(HantaraeTemplate(t)));
                HANTARAE_OK
            }
            Err(e) => fail(out_err, &e),
        }
    })
}

/// # Safety
/// `t`는 `hantarae_open`이 준 핸들이거나 NULL. 두 번 닫으면 안 된다.
#[no_mangle]
pub unsafe extern "C" fn hantarae_close(t: *mut HantaraeTemplate) {
    if !t.is_null() {
        let _ = catch_unwind(AssertUnwindSafe(|| drop(Box::from_raw(t))));
    }
}

/// 쪽수. 핸들이 NULL이면 0.
///
/// # Safety
/// `t`는 유효한 핸들이거나 NULL.
#[no_mangle]
pub unsafe extern "C" fn hantarae_page_count(t: *const HantaraeTemplate) -> u32 {
    if t.is_null() {
        return 0;
    }
    catch_unwind(AssertUnwindSafe(|| (*t).0.page_count())).unwrap_or(0)
}

/// 누름틀 목록을 JSON 배열로 돌려준다.
///
/// # Safety
/// `t`는 유효한 핸들, `out_json`은 쓸 수 있는 포인터.
#[no_mangle]
pub unsafe extern "C" fn hantarae_fields(
    t: *const HantaraeTemplate,
    out_json: *mut *mut c_char,
    out_err: *mut *mut c_char,
) -> i32 {
    run(out_err, || {
        if t.is_null() || out_json.is_null() {
            set_err(out_err, "핸들/out 인자가 비었어요");
            return HANTARAE_ERR_ARGUMENT;
        }
        let json = serde_json_string(&(*t).0.fields());
        *out_json = to_c(json);
        HANTARAE_OK
    })
}

/// 표 목록을 JSON 배열로 돌려준다 (셀 이름·글자·보이는 열 번호 포함).
///
/// # Safety
/// `t`는 유효한 핸들, `out_json`은 쓸 수 있는 포인터.
#[no_mangle]
pub unsafe extern "C" fn hantarae_tables(
    t: *const HantaraeTemplate,
    out_json: *mut *mut c_char,
    out_err: *mut *mut c_char,
) -> i32 {
    run(out_err, || {
        if t.is_null() || out_json.is_null() {
            set_err(out_err, "핸들/out 인자가 비었어요");
            return HANTARAE_ERR_ARGUMENT;
        }
        *out_json = to_c(serde_json_string(&(*t).0.tables()));
        HANTARAE_OK
    })
}

/// JSON 객체로 누름틀을 채우고, 보고서(JSON)를 돌려준다. `out_report`는 NULL 허용.
/// 값이 객체 배열이면 표 반복 행으로 채운다 (`Template::fill_json` 참고).
///
/// # Safety
/// `t`는 유효한 핸들, `json`은 NUL로 끝나는 UTF-8.
#[no_mangle]
pub unsafe extern "C" fn hantarae_fill(
    t: *mut HantaraeTemplate,
    json: *const c_char,
    out_report: *mut *mut c_char,
    out_err: *mut *mut c_char,
) -> i32 {
    run(out_err, || {
        if t.is_null() || json.is_null() {
            set_err(out_err, "핸들/json 인자가 비었어요");
            return HANTARAE_ERR_ARGUMENT;
        }
        let Ok(text) = CStr::from_ptr(json).to_str() else {
            set_err(out_err, "json이 UTF-8이 아니에요");
            return HANTARAE_ERR_ARGUMENT;
        };
        match (*t).0.fill_json(text) {
            Ok(report) => {
                if !out_report.is_null() {
                    *out_report = to_c(serde_json_string(&report));
                }
                HANTARAE_OK
            }
            Err(e) => fail(out_err, &e),
        }
    })
}

/// 서식 준비: 빈 칸에 셀 이름을 붙인다 (`Template::name_cells_json` 참고). 붙인 수를 `out_count`에 준다.
///
/// # Safety
/// `t`는 유효한 핸들, `json`은 NUL로 끝나는 UTF-8. `out_count`는 NULL 허용.
#[no_mangle]
pub unsafe extern "C" fn hantarae_name_cells(
    t: *mut HantaraeTemplate,
    json: *const c_char,
    out_count: *mut u32,
    out_err: *mut *mut c_char,
) -> i32 {
    run(out_err, || {
        if t.is_null() || json.is_null() {
            set_err(out_err, "핸들/json 인자가 비었어요");
            return HANTARAE_ERR_ARGUMENT;
        }
        let Ok(text) = CStr::from_ptr(json).to_str() else {
            set_err(out_err, "json이 UTF-8이 아니에요");
            return HANTARAE_ERR_ARGUMENT;
        };
        match (*t).0.name_cells_json(text) {
            Ok(n) => {
                if !out_count.is_null() {
                    *out_count = u32::try_from(n).unwrap_or(u32::MAX);
                }
                HANTARAE_OK
            }
            Err(e) => fail(out_err, &e),
        }
    })
}

/// 저장한다. `format`: 0 HWPX, 1 HWP, 2 PDF. 바이트는 `hantarae_bytes_free`로 돌려준다.
///
/// # Safety
/// `t`는 유효한 핸들, `out`·`out_len`은 쓸 수 있는 포인터.
#[no_mangle]
pub unsafe extern "C" fn hantarae_save(
    t: *const HantaraeTemplate,
    format: i32,
    out: *mut *mut u8,
    out_len: *mut usize,
    out_err: *mut *mut c_char,
) -> i32 {
    run(out_err, || {
        if t.is_null() || out.is_null() || out_len.is_null() {
            set_err(out_err, "핸들/out 인자가 비었어요");
            return HANTARAE_ERR_ARGUMENT;
        }
        *out = ptr::null_mut();
        *out_len = 0;
        let fmt = match format {
            HANTARAE_FORMAT_HWPX => OutputFormat::Hwpx,
            HANTARAE_FORMAT_HWP => OutputFormat::Hwp,
            HANTARAE_FORMAT_PDF => OutputFormat::Pdf,
            _ => {
                set_err(out_err, "format은 0(HWPX)·1(HWP)·2(PDF) 중 하나예요");
                return HANTARAE_ERR_ARGUMENT;
            }
        };
        match (*t).0.save(fmt) {
            Ok(bytes) => {
                let boxed = bytes.into_boxed_slice();
                *out_len = boxed.len();
                *out = Box::into_raw(boxed).cast();
                HANTARAE_OK
            }
            Err(e) => fail(out_err, &e),
        }
    })
}

/// 옵션을 주어 PDF로 저장한다. `options_json`은 NULL이면 기본값.
/// 예: `{"font_dirs":["/opt/fonts"],"fallback_sans":"NanumGothic","embed_text":true}`
///
/// # Safety
/// `t`는 유효한 핸들, `options_json`은 NUL로 끝나는 UTF-8 또는 NULL, `out`·`out_len`은 쓸 수 있는 포인터.
#[no_mangle]
pub unsafe extern "C" fn hantarae_save_pdf(
    t: *const HantaraeTemplate,
    options_json: *const c_char,
    out: *mut *mut u8,
    out_len: *mut usize,
    out_err: *mut *mut c_char,
) -> i32 {
    run(out_err, || {
        if t.is_null() || out.is_null() || out_len.is_null() {
            set_err(out_err, "핸들/out 인자가 비었어요");
            return HANTARAE_ERR_ARGUMENT;
        }
        *out = ptr::null_mut();
        *out_len = 0;
        let options = match pdf_options(options_json) {
            Ok(o) => o,
            Err(e) => return fail(out_err, &e),
        };
        match (*t).0.save_pdf(&options) {
            Ok(bytes) => {
                let boxed = bytes.into_boxed_slice();
                *out_len = boxed.len();
                *out = Box::into_raw(boxed).cast();
                HANTARAE_OK
            }
            Err(e) => fail(out_err, &e),
        }
    })
}

/// PDF로 저장하고 글꼴 대체 보고서(JSON)를 함께 돌려준다. `out_report`는 NULL 허용.
/// 보고서: `{"fonts":[{"requested","found","glyphs","substituted_glyphs","used":[{"family","glyphs"}],"pages"}],
/// "missing_fonts":[...],"missing_glyphs":0,"missing_chars":""}`
///
/// # Safety
/// `hantarae_save_pdf`와 같다. `out_report`는 쓸 수 있는 포인터 또는 NULL.
#[no_mangle]
pub unsafe extern "C" fn hantarae_save_pdf_report(
    t: *const HantaraeTemplate,
    options_json: *const c_char,
    out: *mut *mut u8,
    out_len: *mut usize,
    out_report: *mut *mut c_char,
    out_err: *mut *mut c_char,
) -> i32 {
    run(out_err, || {
        if t.is_null() || out.is_null() || out_len.is_null() {
            set_err(out_err, "핸들/out 인자가 비었어요");
            return HANTARAE_ERR_ARGUMENT;
        }
        *out = ptr::null_mut();
        *out_len = 0;
        if !out_report.is_null() {
            *out_report = ptr::null_mut();
        }
        let options = match pdf_options(options_json) {
            Ok(o) => o,
            Err(e) => return fail(out_err, &e),
        };
        match (*t).0.save_pdf_with_report(&options) {
            Ok((bytes, report)) => {
                if !out_report.is_null() {
                    *out_report = to_c(serde_json_string(&report));
                }
                let boxed = bytes.into_boxed_slice();
                *out_len = boxed.len();
                *out = Box::into_raw(boxed).cast();
                HANTARAE_OK
            }
            Err(e) => fail(out_err, &e),
        }
    })
}

/// PDF를 만들지 않고 글꼴 대체 보고서(JSON)만 돌려준다 (서버 글꼴 점검용).
///
/// # Safety
/// `t`는 유효한 핸들, `options_json`은 NUL로 끝나는 UTF-8 또는 NULL, `out_json`은 쓸 수 있는 포인터.
#[no_mangle]
pub unsafe extern "C" fn hantarae_pdf_font_report(
    t: *const HantaraeTemplate,
    options_json: *const c_char,
    out_json: *mut *mut c_char,
    out_err: *mut *mut c_char,
) -> i32 {
    run(out_err, || {
        if t.is_null() || out_json.is_null() {
            set_err(out_err, "핸들/out 인자가 비었어요");
            return HANTARAE_ERR_ARGUMENT;
        }
        *out_json = ptr::null_mut();
        let options = match pdf_options(options_json) {
            Ok(o) => o,
            Err(e) => return fail(out_err, &e),
        };
        match (*t).0.pdf_font_report(&options) {
            Ok(report) => {
                *out_json = to_c(serde_json_string(&report));
                HANTARAE_OK
            }
            Err(e) => fail(out_err, &e),
        }
    })
}

/// NULL이면 기본값
unsafe fn pdf_options(options_json: *const c_char) -> Result<PdfOptions, Error> {
    if options_json.is_null() {
        return Ok(PdfOptions::default());
    }
    CStr::from_ptr(options_json)
        .to_str()
        .map_err(|e| e.to_string())
        .and_then(|j| serde_json::from_str::<PdfOptions>(j).map_err(|e| e.to_string()))
        .map_err(|m| Error::Data(format!("PDF 옵션: {m}")))
}

/// # Safety
/// `s`는 이 라이브러리가 준 문자열이거나 NULL.
#[no_mangle]
pub unsafe extern "C" fn hantarae_string_free(s: *mut c_char) {
    if !s.is_null() {
        drop(CString::from_raw(s));
    }
}

/// # Safety
/// `p`·`len`은 `hantarae_save`가 준 그대로여야 한다.
#[no_mangle]
pub unsafe extern "C" fn hantarae_bytes_free(p: *mut u8, len: usize) {
    if !p.is_null() {
        drop(Box::from_raw(ptr::slice_from_raw_parts_mut(p, len)));
    }
}

fn serde_json_string<T: serde::Serialize>(v: &T) -> String {
    serde_json::to_string(v).unwrap_or_else(|_| "null".into())
}
