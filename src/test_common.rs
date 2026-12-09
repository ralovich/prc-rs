// -*- mode: rust; coding: utf-8-unix -*-

// SPDX-License-Identifier: MIT
//
// SPDX-FileCopyrightText: Copyright Kristóf Ralovich (C) 2025-2026.
// All rights reserved.

// TODO: rename this module to utils

use bitstream_io::BitWrite;
use log::trace;

/// fill partial byte at the end
/// returns number of trailing padding bits appended
pub fn fill_partial_byte_at_end<W: BitWrite + ?Sized>(
    w: &mut W,
    bit: bool,
) -> std::io::Result<usize> {
    let mut trailing_bits: usize = 0;
    while !w.byte_aligned() {
        crate::builtin::write_bits(w, bit as u8, 1)?;
        trailing_bits += 1;
    }
    Ok(trailing_bits)
}

/// Are two values within tolerance to each other?
#[allow(unused)]
pub fn fuzzy_cmp<
    T: std::ops::Add<f64, Output = T> + std::ops::Sub<f64, Output = T> + PartialOrd + Copy,
>(
    a: T,
    b: T,
    tolerance: f64,
) -> bool {
    a >= b - tolerance && a <= b + tolerance
}

/// Resolve the first environment variable in a string.
/// Replace ${ENV_VAR} blocks in a string with a value read from an environment variable with the same name.
/// If the environment variable is not found, replace with empty string.
/// Example:
///        (assuming env::var("PRC_DATA") == "data")
///        "/a/b/${PRC_DATA}/c/d" -> "/a/b/data/c/d"
pub fn resolve_env_var1(haystack: std::string::String) -> std::string::String {
    // let mut vars = std::collections::HashMap::<std::string::String, std::string::String>::new();
    // for (name, _value) in std::env::vars() {
    //     //println!("Variable: {name}={_value}");
    //     vars.insert(format!("${{{name}}}"), _value);
    // }
    #[derive(Clone)]
    struct EnvVarNameSwapper {
        vars: std::collections::HashMap<std::string::String, std::string::String>,
    }
    impl EnvVarNameSwapper {
        pub fn new() -> Self {
            let mut vars =
                std::collections::HashMap::<std::string::String, std::string::String>::new();
            for (name, _value) in std::env::vars() {
                //println!("Variable: {name}={_value}");
                vars.insert(format!("${{{name}}}"), _value);
            }
            Self { vars }
        }
    }
    impl regex::Replacer for EnvVarNameSwapper {
        fn replace_append(&mut self, caps: &regex::Captures<'_>, dst: &mut String) {
            //dst.push_str(&caps["first"]);
            //dst.push_str(" ");
            //dst.push_str(&caps["last"]);
            //println!("num matches: {}", caps.iter().len());
            let num_matches = caps.iter().len();
            assert_eq!(1, num_matches);
            for _match in caps.iter().flatten() {
                //println!("{:?} {}", c, c.unwrap().as_str());
                //if let Some(m) = c {
                let key = _match.as_str();
                if self.vars.contains_key(key) {
                    let val = self.vars.get(key).unwrap();
                    //println!("Will replace \"{}\" with \"{}\"", key, val);
                    dst.push_str(val);
                }
                //}
            }
        }
    }

    let swapper = EnvVarNameSwapper::new();
    //let re = Regex::new(r"\$\{([A-z0-9_]+)}").unwrap();
    let re = regex::Regex::new(r"\$\{[0-9a-zA-Z_]+}").unwrap();
    let result = re.replace(&haystack, swapper);

    trace!("resolving: \"{}\" -> \"{}\"", haystack, result);

    result.to_string()
}

/// Reverse the order of bits in a byte, swapping MSB-LSB, etc.
#[allow(unused)]
pub fn byte_reverse(mut b: u8) -> u8 {
    b = (b & 0xF0) >> 4 | (b & 0x0F) << 4;
    b = (b & 0xCC) >> 2 | (b & 0x33) << 2;
    b = (b & 0xAA) >> 1 | (b & 0x55) << 1;
    b
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use bitstream_io::{BitWrite, BitWriter};

    #[test]
    fn test_padding() {
        let mut bytes: Vec<u8> = vec![];
        let mut w = BitWriter::endian(&mut bytes, bitstream_io::LittleEndian);
        w.write_bit(false).unwrap();
        let _padding_bits = fill_partial_byte_at_end(&mut w, true).unwrap();
        assert_eq!(7, _padding_bits);
    }

    #[test]
    fn test_env_var_resolve() {
        // env var name not as ${VAR_NAME}
        {
            let s = "/cargo/$__HOPEFULLLY_NONEXISTENT/ab/cd/de";
            let result = resolve_env_var1(s.to_string());
            //println!("{}", result);
            assert_eq!("/cargo/$__HOPEFULLLY_NONEXISTENT/ab/cd/de", result);
        }

        // env var name not as ${VAR_NAME}
        {
            let s = "/cargo/${__HOPEFULLLY_NONEXISTENT/ab/cd/de";
            let result = resolve_env_var1(s.to_string());
            //println!("{}", result);
            assert_eq!("/cargo/${__HOPEFULLLY_NONEXISTENT/ab/cd/de", result);
        }

        // env var name not as ${VAR_NAME}
        {
            let s = "/cargo/{__HOPEFULLLY_NONEXISTENT}/ab/cd/de";
            let result = resolve_env_var1(s.to_string());
            //println!("{}", result);
            assert_eq!("/cargo/{__HOPEFULLLY_NONEXISTENT}/ab/cd/de", result);
        }

        // env var not defined
        {
            let s = "/cargo/${__HOPEFULLLY_NONEXISTENT}/ab/cd/de";
            let result = resolve_env_var1(s.to_string());
            //println!("{}", result);
            assert_eq!("/cargo//ab/cd/de", result);
        }

        // OK
        {
            unsafe {
                std::env::set_var("__HOPEFULLLY_NONEXISTENT", "rust");
            }
            let s = "/cargo/${__HOPEFULLLY_NONEXISTENT}/ab/cd/de";
            let result = resolve_env_var1(s.to_string());
            //println!("{}", result);
            assert_eq!("/cargo/rust/ab/cd/de", result);
        }
    }

    #[test]
    fn bit_packing() {
        assert_eq!(0x00, byte_reverse(0x00));
        assert_eq!(0x01, byte_reverse(0x80));
        assert_eq!(0x08, byte_reverse(0x10));
        assert_eq!(0x0F, byte_reverse(0xF0));
        assert_eq!(0xF0, byte_reverse(0x0F));
        assert_eq!(0xFF, byte_reverse(0xFF));

        assert_eq!(0x18, byte_reverse(0x18));
    }
}
