// -*- mode: rust; coding: utf-8-unix -*-

// SPDX-License-Identifier: MIT
//
// SPDX-FileCopyrightText: Copyright Kristóf Ralovich (C) 2025-2026.
// All rights reserved.

#![allow(unused)]

use log::{debug, trace};
use modular_bitfield::bitfield;
use modular_bitfield::prelude::{B1, B8, B23};
use std::fmt;
use std::fmt::Display;
use std::fmt::Formatter;
use std::ops::Mul;
use std::ops::Neg;
use std::ops::Sub;
use std::ops::{Add, Div};

extern crate static_assertions as sa;

const FLT_EPSILON: f32 = f32::EPSILON;

#[derive(Debug, Copy, Clone, Default)]
pub struct Vec3 {
    a: [f64; 3],
}

impl Vec3 {
    pub fn new(x: f64, y: f64, z: f64) -> Self {
        Self { a: [x, y, z] }
    }
    pub fn x(&self) -> f64 {
        self.a[0]
    }
    pub fn y(&self) -> f64 {
        self.a[1]
    }
    pub fn z(&self) -> f64 {
        self.a[2]
    }
    // pub fn length2(&self) -> f64 {
    //     self.x() * self.x() + self.y() * self.y() + self.z() * self.z()
    // }
    // pub fn length(&self) -> f64 {
    //     self.length2().sqrt()
    // }
    // pub fn normalized(&self) -> Vec3 {
    //     let len = self.length();
    //     if len != 0.0 {
    //         Self::new(self.x() / len, self.y() / len, self.z() / len)
    //     } else {
    //         *self
    //     }
    // }
    /// This is PrcPt::Length() in the spec
    pub fn prc_length(&self) -> f64 {
        #[allow(unused)]
        #[allow(non_camel_case_types)]
        #[allow(non_snake_case)]
        #[derive(Clone, Copy)]
        #[repr(C, packed)]
        #[bitfield]
        struct Ieee {
            /// Together these two fields comprise the mantissa.
            pub mantissa0: B23,
            pub exponent: B8,
            pub negative: B1,
        }
        sa::const_assert_eq!(4, std::mem::size_of::<Ieee>());

        #[allow(non_camel_case_types)]
        #[allow(non_snake_case)]
        #[derive(Clone, Copy)]
        #[repr(C/*, packed*/)]
        #[repr(align(4))]
        union ieee754_float {
            pub f: f32,
            pub ieee: Ieee,
        }
        sa::const_assert_eq!(4, std::mem::size_of::<ieee754_float>());
        sa::const_assert_eq!(4, std::mem::align_of::<ieee754_float>());

        let mut f = ieee754_float {
            f: ((self.x() * self.x() + self.y() * self.y() + self.z() * self.z()) as f32),
        };
        let d_squared = unsafe { f.f } as f64;
        if unsafe { f.ieee.exponent() } > 127 {
            unsafe {
                f.ieee.set_exponent((f.ieee.exponent() - 127) / 2 + 127);
            }
        }

        let mut dx_0 = unsafe { f.f } as f64;
        let mut dx_i = 0.0;
        let mut count = 0;
        while count != 100 {
            dx_i = 0.5 * (dx_0 + d_squared / dx_0);
            if dx_i == dx_0 {
                break;
            }
            dx_0 = dx_i;
            count += 1;
        }
        if count == 100 {
            return -1.0;
        }

        dx_i
    }
    /// PrcPt::Unitize() in the spec
    pub fn unitize(&mut self) -> std::io::Result<Self> {
        let len = self.prc_length();
        if len < FLT_EPSILON as f64 {
            return Err(std::io::ErrorKind::InvalidData.into());
        }

        *self = [self[0] / len, self[1] / len, self[2] / len].into();

        Ok(*self)
    }
    pub fn min(lhs: &Self, rhs: &Self) -> Self {
        [lhs[0].min(rhs[0]), lhs[1].min(rhs[1]), lhs[2].min(rhs[2])].into()
    }
    pub fn max(lhs: &Self, rhs: &Self) -> Self {
        [lhs[0].max(rhs[0]), lhs[1].max(rhs[1]), lhs[2].max(rhs[2])].into()
    }
}

impl Display for Vec3 {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        write!(f, "{:.21} {:.21} {:.21}", self.a[0], self.a[1], self.a[2])
    }
}

impl Add for Vec3 {
    type Output = Self;
    fn add(self, rhs: Self) -> Self::Output {
        Self {
            a: [self.x() + rhs.x(), self.y() + rhs.y(), self.z() + rhs.z()],
        }
    }
}

impl Sub for Vec3 {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self::Output {
        Self {
            a: [self.x() - rhs.x(), self.y() - rhs.y(), self.z() - rhs.z()],
        }
    }
}

impl Mul<f64> for Vec3 {
    type Output = Self;
    fn mul(self, rhs: f64) -> Self::Output {
        Self {
            a: [self.x() * rhs, self.y() * rhs, self.z() * rhs],
        }
    }
}

impl Div<f64> for Vec3 {
    type Output = Self;

    fn div(self, rhs: f64) -> Self::Output {
        Self {
            a: [self.x() / rhs, self.y() / rhs, self.z() / rhs],
        }
    }
}

impl Neg for Vec3 {
    type Output = Self;
    fn neg(self) -> Self::Output {
        Self {
            a: [-self.a[0], -self.a[1], -self.a[2]],
        }
    }
}
impl From<[f64; 3]> for Vec3 {
    fn from(value: [f64; 3]) -> Self {
        Vec3 { a: value }
    }
}
impl From<Vec3> for [f64; 3] {
    fn from(val: Vec3) -> Self {
        val.a
    }
}
impl std::ops::Index<usize> for Vec3 {
    type Output = f64;

    fn index(&self, i: usize) -> &Self::Output {
        &self.a[i]
    }
}

pub fn dot_product(a: &Vec3, b: &Vec3) -> f64 {
    a.x() * b.x() + a.y() * b.y() + a.z() * b.z()
}

// consider using https://crates.io/crates/glam
pub fn cross_product(a: Vec3, b: Vec3) -> Vec3 {
    [
        a.y() * b.z() - a.z() * b.y(),
        a.z() * b.x() - a.x() * b.z(),
        a.x() * b.y() - a.y() * b.x(),
    ]
    .into()
}

// PrcPt::AngleBetween in the spec
pub fn angle_between(mut v1: Vec3, mut v2: Vec3) -> std::io::Result<f64> {
    let d1 = v1.prc_length();
    let d2 = v2.prc_length();
    if d1 < f32::EPSILON as f64 || d2 < f32::EPSILON as f64 {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    let w1 = v1.unitize()?;
    let w2 = v2.unitize()?;
    let mut dp = dot_product(&w1, &w2);
    if dp > 1.0 - 1e-12 {
        dp = 1.0;
    } else if dp < -1.0 + 1e-12 {
        dp = -1.0;
    }
    let angle_radians = dp.acos();
    Ok(angle_radians)
}

/// PrcPt::MakeOrthoRep in the spec
pub fn make_ortho_rep(sx: &mut Vec3) -> std::io::Result<(Vec3, Vec3)> {
    sx.unitize()?;
    let mut sy = Vec3::new(0.0, 1.0, 0.0);
    let mut sz = cross_product(*sx, sy);
    if sz.unitize().is_err() {
        sy = Vec3::new(1.0, 0.0, 0.0);
        sz = cross_product(*sx, sy);
        sz.unitize()?;
    }
    sy = cross_product(sz, *sx);
    sy.unitize()?;
    Ok((sy, sz))
}

/// See Derive_Normal() in the spec.
pub fn derive_normal(vertex_1: &Vec3, vertex_2: &Vec3, vertex_3: &Vec3) -> Vec3 {
    let midpoint = (*vertex_1 + *vertex_2) * 0.5;
    let v1 = *vertex_2 - *vertex_1;
    let v2 = *vertex_3 - midpoint;

    cross_product(v2, v1)
}
/// See SineTaylor4() in the spec.
/// x in radians
#[allow(clippy::assign_op_pattern)]
pub fn sin_taylor_4(x: f64) -> f64 {
    if x == 0.0 {
        return 0.0;
    }
    let mut x = x;
    while x > std::f64::consts::PI {
        x -= std::f64::consts::PI * 2.0;
    }
    while x < -std::f64::consts::PI {
        x += std::f64::consts::PI * 2.0;
    }
    let xin = x;
    if xin < 0.0 {
        x = -x;
    }
    if x > std::f64::consts::FRAC_PI_2 {
        x = std::f64::consts::PI - x;
    }
    if x <= std::f64::consts::FRAC_PI_4 {
        let x2 = x * x;
        let c1 = 1.0 / 6.0;
        let c2 = 1.0 / 120.0;
        let c3 = 1.0 / 5040.0;

        let intermediate_1 = c2 - (x2 * c3);
        let intermediate_2 = c1 - (x2 * intermediate_1);
        x = x * (1.0 - (x2 * intermediate_2));
    } else {
        x = cos_taylor_4(std::f64::consts::FRAC_PI_2 - x);
    }
    if xin < 0.0 {
        x = -x;
    }
    x
}
/// See CosineTaylor4() in the spec.
/// x in radians
pub fn cos_taylor_4(x: f64) -> f64 {
    if x == 0.0 {
        return 1.0;
    }
    let mut x = x;
    while x > std::f64::consts::PI {
        x -= std::f64::consts::PI * 2.0;
    }
    while x < -std::f64::consts::PI {
        x += std::f64::consts::PI * 2.0;
    }
    if x < 0.0 {
        x = -x;
    }
    let mirror = x > std::f64::consts::FRAC_PI_2;
    if mirror {
        x = std::f64::consts::PI - x;
    }
    if x <= std::f64::consts::FRAC_PI_4 {
        let x2 = x * x;

        let c1 = 1.0 / 2.0;
        let c2 = 1.0 / 24.0;
        let c3 = 1.0 / 720.0;

        let intermediate_1 = c2 - (x2 * c3);
        let intermediate_2 = c1 - (x2 * intermediate_1);
        x = 1.0 - (x2 * intermediate_2);
    } else {
        x = sin_taylor_4(std::f64::consts::FRAC_PI_2 - x);
    }
    if mirror {
        x = -x;
    }
    x
}

pub fn sin_taylor_4_(x: f64) -> f64 {
    if x > std::f64::consts::FRAC_PI_4 {
        cos_taylor_4_(std::f64::consts::FRAC_PI_2 - x)
    } else {
        x - (x * x * x) / 6.0 + (x * x * x * x * x) / 120.0 - (x * x * x * x * x * x * x) / 5040.0
    }
}
pub fn cos_taylor_4_(x: f64) -> f64 {
    if x > std::f64::consts::FRAC_PI_4 {
        sin_taylor_4_(std::f64::consts::FRAC_PI_2 - x)
    } else {
        1.0 - (x * x) / 2.0 + (x * x * x * x) / 24.0 - (x * x * x * x * x * x) / 720.0
    }
}

/// See Next_Normal() in the spec.
/// https://github.com/pdf-association/pdf-issues/issues/727
pub fn next_normal(
    reversed_tri: bool,
    reversed_x: bool,
    reversed_y: bool,
    tri: [Vec3; 3],
    theta: f64,
    phi: f64,
) -> std::io::Result<Vec3> {
    use std::f64::consts::FRAC_PI_2;

    let v1 = (tri[1] - tri[0]).unitize()?; // FIXME handle failure!
    let v2 = (tri[2] - tri[0]).unitize()?;
    let v3 = (tri[2] - tri[1]).unitize()?;

    let theta1 = (angle_between(v1, v2)?.abs() - FRAC_PI_2).abs();
    let theta2 = (angle_between(v3, -v1)?.abs() - FRAC_PI_2).abs();
    let theta3 = (angle_between(-v2, -v3)?.abs() - FRAC_PI_2).abs();
    //let theta1 = (dot_product(&v1, &v2).acos().abs() - std::f64::consts::FRAC_PI_2).abs(); // FIXME: check values near minima and maxima of DP
    //let theta2 = (dot_product(&v3, &-v1).acos().abs() - std::f64::consts::FRAC_PI_2).abs();
    //let theta3 = (dot_product(&-v2, &v3).acos().abs() - std::f64::consts::FRAC_PI_2).abs();

    let (mut xnorm, mut znorm) = if theta1 < theta2 && theta1 < theta3 {
        (v1, cross_product(v1, v2))
    } else if theta2 < theta3 {
        (v3, cross_product(-v3, v1))
    } else {
        (-v2, cross_product(v2, v3))
    };

    let mut ynorm = Default::default();

    if znorm.prc_length() > FLT_EPSILON as f64 {
        znorm = znorm.unitize()?;
    } else {
        let mut temp_xnorm = xnorm;
        (ynorm, znorm) = make_ortho_rep(&mut temp_xnorm)?;

        //znorm.unitize()?;
    }

    if reversed_tri {
        znorm = -znorm;
    }

    //znorm = znorm.unitize()?;

    ynorm = cross_product(znorm, xnorm);
    ynorm = ynorm.unitize()?;

    //xnorm = xnorm.unitize()?;
    //znorm = znorm.unitize()?;

    if reversed_x {
        xnorm = -xnorm;
    }
    if reversed_y {
        ynorm = -ynorm;
    }

    let cos_theta = cos_taylor_4_(theta);
    let sin_theta = sin_taylor_4_(theta);
    let cos_phi = cos_taylor_4_(phi);
    let sin_phi = sin_taylor_4_(phi);

    let mut new_normal =
        xnorm * (cos_theta * cos_phi) + ynorm * (sin_theta * cos_phi) + znorm * sin_phi;
    new_normal.unitize()?;

    #[allow(clippy::let_and_return)]
    Ok(new_normal)
}

#[derive(Clone, Debug, Default)]
pub struct CoordinateSystem {
    /// origin
    pub o: Vec3,
    /// x axis, normalized
    pub x: Vec3,
    /// y axis, normalized
    pub y: Vec3,
    /// z axis, normalized
    pub z: Vec3,
}
impl CoordinateSystem {
    /// see ApexFromEdge in spec
    /// NOTE: tolerance multiplication is already included in `pt`, that could be delayed until here.
    pub fn transform(&self, pt: Vec3) -> Vec3 {
        let x = self.x * pt.x();
        let y = self.y * pt.y();
        let z = self.z * pt.z();
        ((self.o + x) + y) + z
    }
}
impl std::fmt::Display for CoordinateSystem {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "o={}\nx={}\ny={}\nz={}", self.o, self.x, self.y, self.z)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    #[test]
    fn test_prc_pt_length() {
        let v = Vec3::new(1.0, 2.0, 3.0);

        //assert_eq!(v.length(), 3.7416573867739413);

        assert_eq!(v.prc_length(), 3.7416573867739413);
    }

    #[test]
    fn test_make_ortho_rep() {
        let mut x = Vec3::new(1.0, 2.0, 3.0);
        let rv = make_ortho_rep(&mut x);
        assert!(rv.is_ok());
    }

    #[test]
    fn test_coordinate_system() {
        let mut x = Vec3::new(1.0, 2.0, 3.0);
        let rv = make_ortho_rep(&mut x);
        assert!(rv.is_ok());
        let (y, z) = rv.unwrap();
        let o = Vec3::new(0.0, 0.0, 0.0);
        let cs = CoordinateSystem { o, x, y, z };
        let v0 = Vec3::new(1.0, 1.0, 1.0);
        let v1 = cs.transform(v0);
        assert_eq!(v1.x(), -0.8504528937596021);
        assert_eq!(v1.y(), 1.3796767284783418);
        assert_eq!(v1.z(), 0.6109189411922866);
    }

    #[test]
    fn test_taylor() {
        use crate::test_common::fuzzy_cmp;

        let tol = 0.000001;

        let rad = 0.1;
        assert!(fuzzy_cmp(sin_taylor_4(rad), rad.sin(), tol));
        assert!(fuzzy_cmp(cos_taylor_4(rad), rad.cos(), tol));
        assert!(fuzzy_cmp(sin_taylor_4(-rad), (-rad).sin(), tol));
        assert!(fuzzy_cmp(cos_taylor_4(-rad), (-rad).cos(), tol));

        let rad = 0.2;
        assert!(fuzzy_cmp(sin_taylor_4(rad), rad.sin(), tol));
        assert!(fuzzy_cmp(cos_taylor_4(rad), rad.cos(), tol));
        assert!(fuzzy_cmp(sin_taylor_4(-rad), (-rad).sin(), tol));
        assert!(fuzzy_cmp(cos_taylor_4(-rad), (-rad).cos(), tol));

        let rad = 0.3;
        assert!(fuzzy_cmp(sin_taylor_4(rad), rad.sin(), tol));
        assert!(fuzzy_cmp(cos_taylor_4(rad), rad.cos(), tol));
        assert!(fuzzy_cmp(sin_taylor_4(-rad), (-rad).sin(), tol));
        assert!(fuzzy_cmp(cos_taylor_4(-rad), (-rad).cos(), tol));

        let rad = 0.95;
        assert!(fuzzy_cmp(sin_taylor_4(rad), rad.sin(), tol));
        assert!(fuzzy_cmp(cos_taylor_4(rad), rad.cos(), tol));
        assert!(fuzzy_cmp(sin_taylor_4(-rad), (-rad).sin(), tol));
        assert!(fuzzy_cmp(cos_taylor_4(-rad), (-rad).cos(), tol));

        let rad = 1.5;
        assert!(fuzzy_cmp(sin_taylor_4(rad), rad.sin(), tol));
        assert!(fuzzy_cmp(cos_taylor_4(rad), rad.cos(), tol));
        assert!(fuzzy_cmp(sin_taylor_4(-rad), (-rad).sin(), tol));
        assert!(fuzzy_cmp(cos_taylor_4(-rad), (-rad).cos(), tol));

        let rad = core::f64::consts::FRAC_PI_2;
        assert!(fuzzy_cmp(sin_taylor_4(rad), rad.sin(), tol));
        assert!(fuzzy_cmp(cos_taylor_4(rad), rad.cos(), tol));
        assert!(fuzzy_cmp(sin_taylor_4(-rad), (-rad).sin(), tol));
        assert!(fuzzy_cmp(cos_taylor_4(-rad), (-rad).cos(), tol));

        let rad = core::f64::consts::FRAC_PI_2 + 0.1;
        assert!(fuzzy_cmp(sin_taylor_4(rad), rad.sin(), tol));
        assert!(fuzzy_cmp(cos_taylor_4(rad), rad.cos(), tol));
        assert!(fuzzy_cmp(sin_taylor_4(-rad), (-rad).sin(), tol));
        assert!(fuzzy_cmp(cos_taylor_4(-rad), (-rad).cos(), tol));

        let rad = 2.6;
        assert!(fuzzy_cmp(sin_taylor_4(rad), rad.sin(), tol));
        assert!(fuzzy_cmp(cos_taylor_4(rad), rad.cos(), tol));
        assert!(fuzzy_cmp(sin_taylor_4(-rad), (-rad).sin(), tol));
        assert!(fuzzy_cmp(cos_taylor_4(-rad), (-rad).cos(), tol));

        let rad = core::f64::consts::PI;
        assert!(fuzzy_cmp(sin_taylor_4(rad), rad.sin(), tol));
        assert!(fuzzy_cmp(cos_taylor_4(rad), rad.cos(), tol));
        assert!(fuzzy_cmp(sin_taylor_4(-rad), (-rad).sin(), tol));
        assert!(fuzzy_cmp(cos_taylor_4(-rad), (-rad).cos(), tol));

        let rad = core::f64::consts::PI + 0.1;
        assert!(fuzzy_cmp(sin_taylor_4(rad), rad.sin(), tol));
        assert!(fuzzy_cmp(cos_taylor_4(rad), rad.cos(), tol));
        assert!(fuzzy_cmp(sin_taylor_4(-rad), (-rad).sin(), tol));
        assert!(fuzzy_cmp(cos_taylor_4(-rad), (-rad).cos(), tol));
    }

    #[test]
    fn test_taylor_() {
        use crate::test_common::fuzzy_cmp;

        let tol = 0.000001;

        let rad = 0.1;
        assert!(fuzzy_cmp(sin_taylor_4_(rad), rad.sin(), tol));
        assert!(fuzzy_cmp(cos_taylor_4_(rad), rad.cos(), tol));
        assert!(fuzzy_cmp(sin_taylor_4_(-rad), (-rad).sin(), tol));
        assert!(fuzzy_cmp(cos_taylor_4_(-rad), (-rad).cos(), tol));

        let rad = 0.2;
        assert!(fuzzy_cmp(sin_taylor_4_(rad), rad.sin(), tol));
        assert!(fuzzy_cmp(cos_taylor_4_(rad), rad.cos(), tol));
        assert!(fuzzy_cmp(sin_taylor_4_(-rad), (-rad).sin(), tol));
        assert!(fuzzy_cmp(cos_taylor_4_(-rad), (-rad).cos(), tol));

        let rad = 0.3;
        assert!(fuzzy_cmp(sin_taylor_4_(rad), rad.sin(), tol));
        assert!(fuzzy_cmp(cos_taylor_4_(rad), rad.cos(), tol));
        assert!(fuzzy_cmp(sin_taylor_4_(-rad), (-rad).sin(), tol));
        assert!(fuzzy_cmp(cos_taylor_4_(-rad), (-rad).cos(), tol));

        let rad = 0.66;
        assert!(fuzzy_cmp(sin_taylor_4_(rad), rad.sin(), tol));
        assert!(fuzzy_cmp(cos_taylor_4_(rad), rad.cos(), tol));
        assert!(fuzzy_cmp(sin_taylor_4_(-rad), (-rad).sin(), tol));
        assert!(fuzzy_cmp(cos_taylor_4_(-rad), (-rad).cos(), tol));

        let tol = 0.0001;

        let rad = 0.95;
        assert!(fuzzy_cmp(sin_taylor_4_(rad), rad.sin(), tol));
        assert!(fuzzy_cmp(cos_taylor_4_(rad), rad.cos(), tol));
        assert!(fuzzy_cmp(sin_taylor_4_(-rad), (-rad).sin(), tol));
        assert!(fuzzy_cmp(cos_taylor_4_(-rad), (-rad).cos(), tol));

        let tol = 0.001;

        let rad = 1.5;
        assert!(fuzzy_cmp(sin_taylor_4_(rad), rad.sin(), tol));
        assert!(fuzzy_cmp(cos_taylor_4_(rad), rad.cos(), tol));
        assert!(fuzzy_cmp(sin_taylor_4_(-rad), (-rad).sin(), tol));
        assert!(fuzzy_cmp(cos_taylor_4_(-rad), (-rad).cos(), tol));

        let rad = core::f64::consts::FRAC_PI_2;
        assert!(fuzzy_cmp(sin_taylor_4_(rad), rad.sin(), tol));
        assert!(fuzzy_cmp(cos_taylor_4_(rad), rad.cos(), tol));
        assert!(fuzzy_cmp(sin_taylor_4_(-rad), (-rad).sin(), tol));
        assert!(fuzzy_cmp(cos_taylor_4_(-rad), (-rad).cos(), tol));

        let tol = 0.01;

        let rad = core::f64::consts::FRAC_PI_2 + 0.1;
        assert!(fuzzy_cmp(sin_taylor_4_(rad), rad.sin(), tol));
        assert!(fuzzy_cmp(cos_taylor_4_(rad), rad.cos(), tol));
        assert!(fuzzy_cmp(sin_taylor_4_(-rad), (-rad).sin(), tol));
        assert!(fuzzy_cmp(cos_taylor_4_(-rad), (-rad).cos(), tol));
    }
}
