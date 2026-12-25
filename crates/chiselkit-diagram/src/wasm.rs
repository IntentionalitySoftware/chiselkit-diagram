//! The C ABI ChiselKit hosts use: no imports, no bindings generator. Copy a UTF-8
//! request into `ck_alloc(len)`, call `ck_run()`, then read that many bytes at
//! `ck_out_ptr()`. A trap leaves the instance unusable; make a new one.

use std::cell::RefCell;

thread_local! {
    static INPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static OUTPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

#[unsafe(no_mangle)]
pub extern "C" fn ck_alloc(len: usize) -> *mut u8 {
    INPUT.with_borrow_mut(|b| {
        *b = vec![0; len];
        b.as_mut_ptr()
    })
}

/// Runs the request in the `ck_alloc` buffer and returns the response length.
#[unsafe(no_mangle)]
pub extern "C" fn ck_run() -> usize {
    let request = INPUT.take();
    let response = crate::run(&String::from_utf8_lossy(&request)).into_bytes();
    OUTPUT.with_borrow_mut(|b| {
        *b = response;
        b.len()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn ck_out_ptr() -> *const u8 {
    OUTPUT.with_borrow(|b| b.as_ptr())
}
