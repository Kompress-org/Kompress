// SPDX-License-Identifier: MPL-2.0
//! Native processor boundary. One invocation, on the main thread, per process.
use std::ffi::{CStr, CString, c_char, c_int};

use crate::{Issue, MAX_ISSUES, Validation};

#[derive(Clone, Copy)]
#[repr(C)]
struct SchemaIssue {
    line: c_int,
    code: c_int,
    message: [u8; 513],
}

unsafe extern "C" {
    fn check_schema(
        xml: *const c_char,
        schema_url: *const c_char,
        issues: *mut SchemaIssue,
        capacity: c_int,
    ) -> c_int;
    fn check_schematrons(
        xml: *const c_char,
        transpiler: *const c_char,
        en: *const c_char,
        bis: *const c_char,
        reports: *mut *const c_char,
    ) -> bool;
    fn release_reports(reports: *mut *const c_char);
}

pub fn schema(xml: &CStr, url: &CStr, first_line: u32) -> Validation<Vec<Issue>> {
    let mut buffer = [SchemaIssue {
        line: 0,
        code: 0,
        message: [0; 513],
    }; MAX_ISSUES];
    // SAFETY: Both strings and the writable array live through this synchronous
    // call. The native collector writes up to capacity records.
    let count = unsafe {
        check_schema(
            xml.as_ptr(),
            url.as_ptr(),
            buffer.as_mut_ptr(),
            MAX_ISSUES as c_int,
        )
    };
    let entries = buffer
        .get(..usize::try_from(count).map_err(|_| ())?)
        .ok_or(())?;
    entries
        .iter()
        .map(|error| {
            let message = CStr::from_bytes_until_nul(&error.message).map_err(|_| ())?;
            let location = if error.line > 0 {
                format!("line {}", first_line + error.line as u32 - 1)
            } else {
                "/".to_owned()
            };
            Ok(Issue::xml(
                &format!("XSD-{}", error.code),
                &location,
                &message.to_string_lossy(),
            ))
        })
        .collect()
}

pub struct Reports([*const c_char; 2]);

impl Reports {
    pub fn run(xml: &CStr, en: &str, peppol: &str) -> Validation<Self> {
        let transpiler = CString::new(include_str!(concat!(env!("OUT_DIR"), "/transpile.xsl")))
            .map_err(|_| ())?;
        let en = CString::new(en).map_err(|_| ())?;
        let peppol = CString::new(peppol).map_err(|_| ())?;
        let mut results = [std::ptr::null(); 2];
        // SAFETY: All inputs live for the duration of this call. On success
        // the adapter transfers ownership of exactly two non-null C strings.
        let ok = unsafe {
            check_schematrons(
                xml.as_ptr(),
                transpiler.as_ptr(),
                en.as_ptr(),
                peppol.as_ptr(),
                results.as_mut_ptr(),
            )
        };
        if !ok {
            return Err(());
        }
        Ok(Self(results))
    }

    pub fn get(&self, index: usize) -> Validation<&str> {
        // SAFETY: The strings belong to this Reports and live until Drop.
        let bytes = unsafe { CStr::from_ptr(self.0[index]) };
        if bytes.to_bytes().len() > 16 * 1024 * 1024 {
            return Err(());
        }
        bytes.to_str().map_err(|_| ())
    }
}

impl Drop for Reports {
    fn drop(&mut self) {
        // SAFETY: Only a successful invocation constructs Reports. The
        // allocating SaxonC library owns the matching string deallocator.
        unsafe { release_reports(self.0.as_mut_ptr()) }
    }
}
