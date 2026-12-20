// -*- mode: rust; coding: utf-8-unix -*-

// SPDX-License-Identifier: MIT
//
// SPDX-FileCopyrightText: Copyright Kristóf Ralovich (C) 2025-2026.
// All rights reserved.

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
use std::arch::asm;

/// See `_FPU_SETCW`.
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
fn fpu_setcw(cw: u16) {
    unsafe {
        asm!(
        "fldcw [{}]",
        in(reg) &cw,
        options(nostack, preserves_flags)
        )
    };
}

/// See `_FPU_GETCW`.
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
fn fpu_getcw() -> u16 {
    let mut cw: u16 = 0;
    unsafe {
        asm!(
        "fnstcw [{}]",
        in(reg) &mut cw,
        options(nostack, preserves_flags)
        )
    };
    cw
}

#[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
fn fpu_setcw(_cw: u16) {}
#[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
fn fpu_getcw() -> u16 {
    0
}

/// Set FPU to use strict 64-bit precision, disabling extended double precision.
pub fn set_fpu() -> u16 {
    // Only relevant on 32-bit x86 without SSE2. On x64 Rust avoids x87 by default.
    let cw = fpu_getcw();
    const _FPU_EXTENDED: u16 = 0x0300;
    const _FPU_DOUBLE: u16 = 0x0200;
    let cw_new = (cw & !_FPU_EXTENDED) | _FPU_DOUBLE;
    fpu_setcw(cw_new);
    cw
}
pub fn restore_fpu(cw: u16) {
    fpu_setcw(cw);
}
