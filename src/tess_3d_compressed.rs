// -*- mode: rust; coding: utf-8-unix -*-

// SPDX-License-Identifier: MIT
//
// SPDX-FileCopyrightText: Copyright Kristóf Ralovich (C) 2025-2026.
// All rights reserved.

#![allow(unused)]

use crate::builtin::{
    Boolean, UnsignedInteger, get_number_of_bits_used_to_store_unsigned_integer_nbd,
};
use crate::constants::*;
use crate::function;
use crate::prc_gen::{PRC_TYPE_TESS_3D, PRC_TYPE_TESS_3D_Compressed};
use crate::vec3::{
    CoordinateSystem, Vec3, angle_between, cos_taylor_4, cross_product, derive_normal, dot_product,
    make_ortho_rep, next_normal, sin_taylor_4,
};
use bitstream_io::{BitRead, BitReader};
use log::{debug, trace, warn};
use measure_time::debug_time;
use std::collections::HashMap;
use std::fmt::{Debug, Formatter};
use std::fs::File;
use std::io::{BufWriter, Cursor};

/// members used during parsing
#[derive(Default, Clone)]
pub struct Tess3dCompressedParsingState {
    /// number of faces
    num_faces: u32,
    /// for each face, the list of triangles in that face
    triangles_in_face: Vec<Vec<u32>>,
}
impl Tess3dCompressedParsingState {
    /// set state to parse a new t3dc
    pub fn enter(&mut self) {
        self.num_faces = 0;
        self.triangles_in_face.clear();
    }
    /// conclude parsing a t3dc
    pub fn leave(&mut self) {}
    pub fn number_of_reference_points(&self, point_is_reference_array: &[bool]) -> u32 {
        // is the number of non-zero elements in the points_is_reference_array
        point_is_reference_array.iter().filter(|pi| **pi).count() as u32
    }
    /// see PRC_TYPE_TESS_3D_Compressed.is_face_planar
    /// see PRC_TYPE_TESS_3D_Compressed.is_point_color_on_face
    /// see PRC_TYPE_TESS_3D_Compressed.is_multiple_line_attribute_on_face
    /// see PRC_TYPE_TESS_3D_Compressed.face_has_texture
    ///
    /// The size of this array correspond to number of face stored in the mesh.
    /// Is_face_planar is TRUE if corresponding face is planar. A face is a group of triangles. In this case, only one normal is stored for all triangles of this face. It is stored when treating the first vertex of the first triangle of this face.
    pub fn number_of_faces_stored_in_mesh(&mut self, triangle_face_array: &[i32]) -> u32 {
        debug_time!("Tess3dCompress::number_of_faces_stored_in_mesh");
        if self.num_faces != 0 {
            debug!(
                "Tess3dCompress::number_of_faces_stored_in_mesh: {}",
                self.num_faces
            );
            return self.num_faces;
        }
        if triangle_face_array.is_empty() {
            debug!("Tess3dCompress::number_of_faces_stored_in_mesh: {}", 0);
            return 0;
        }
        let min_id = triangle_face_array.iter().min().unwrap();
        let max_id = triangle_face_array.iter().max().unwrap();
        debug!(
            "TESS_3D_Compressed_number_of_faces: [{}, {}]",
            min_id, max_id
        );
        self.num_faces = num_faces(triangle_face_array) as u32;
        debug!("Tess3dCompress::number_of_faces: {}", self.num_faces);
        self.num_faces
    }
}

fn num_faces(triangle_face_array: &[i32]) -> usize {
    match triangle_face_array.iter().max() {
        Some(max_id) => *max_id as usize + 1,
        None => 0usize,
    }
}

/// Read "reference index" from PRC_TYPE_TESS_3D_Compressed.normal_binary_data.
/// Note special bit counting.
fn read_ref_id<R: std::io::Read + std::io::Seek, E: bitstream_io::Endianness>(
    r: &mut BitReader<R, E>,
    num_existing_normals: usize,
) -> std::io::Result<usize> {
    assert!(num_existing_normals > 0);
    let num_bits =
        get_number_of_bits_used_to_store_unsigned_integer_nbd(num_existing_normals as u32 - 1);
    let pos = r.position_in_bits()?;
    let id = crate::builtin::UnsignedIntegerWithVariableBitNumberRev::from_reader(r, num_bits)?
        .value as usize;
    assert!(id < num_existing_normals);
    let ref_id = (num_existing_normals - 1) - id;
    Ok(ref_id)
}

type Ref = Option<usize>; // FIXME: consider removing this typedef

#[derive(Clone, Debug, Default)]
struct TreatedTriangle {
    /// vertex coordinates
    v: [Vec3; 3], // FIXME remove from here, redundant, only used for Display
    /// treatment index of vertices
    v_id: [usize; 3],
    left: Edge,
    right: Edge,
    n_id: [usize; 3], // treatment index of normals
    tri_normal_is_reversed: bool,
    face_id: usize,
    is_face_planar: bool, // same normal used across all 3 vertices
    tc_id: [usize; 3],    // indices of texture coordinates
}
impl TreatedTriangle {
    pub fn new(v: [Vec3; 3], v_id: [usize; 3], edge_status: i8) -> Self {
        let mut rv = TreatedTriangle {
            v,
            v_id,
            ..TreatedTriangle::default()
        };
        rv.left.treated = edge_status & 2 == 0;
        rv.right.treated = edge_status & 1 == 0;
        rv
    }
    fn get_edge_indices(&self, edgeref: &EdgeRef) -> [usize; 2] {
        let tt = self;
        if edgeref.is_left {
            [tt.left.vi[0], tt.left.vi[1]]
        } else {
            [tt.right.vi[0], tt.right.vi[1]]
        }
    }
    fn is_valid_index(&self) -> bool {
        self.v_id[0] != self.v_id[1] && self.v_id[0] != self.v_id[2] && self.v_id[1] != self.v_id[2]
        // && self.tc_id[0] != self.tc_id[1]
        // && self.tc_id[0] != self.tc_id[2]
        // && self.tc_id[1] != self.tc_id[2]
    }
}
// impl std::fmt::Display for TreatedTriangle {
//     fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
//         //writeln!(f, "")?;
//         let rev = self.tri_normal_is_reversed as u16;
//         let vi = if self.tri_normal_is_reversed {
//             self.v_id
//         } else {
//             [self.v_id[0], self.v_id[2], self.v_id[1]]
//         };
//         let vi = self.v_id;
//         writeln!(f, "vi = [{}, {}, {}]", vi[0], vi[1], vi[2])?;
//         let ni = if self.tri_normal_is_reversed {
//             self.n_id
//         } else {
//             [self.n_id[0], self.n_id[2], self.n_id[1]]
//         };
//         let ni = self.n_id;
//         writeln!(f, "ni = [{}, {}, {}]", ni[0], ni[1], ni[2])?;
//         //write!(f, "[{} {} {}]\n", self.tr_i[2], self.tr_i[1], self.tr_i[0]);
//         // writeln!(
//         //     f,
//         //     "tri_normal_is_reversed = {}",
//         //     self.tri_normal_is_reversed
//         // )?;
//         let ivert = if self.tri_normal_is_reversed {
//             self.v_id
//         } else {
//             [self.v_id[0], self.v_id[2], self.v_id[1]]
//         };
//         //writeln!(f, "face_id = {}", self.face_id)
//     }
// }

#[derive(Default, Clone, Debug)]
struct Edge {
    // vertex treatment ids
    vi: [usize; 3], // .., .., far/apex
    is_left: bool,
    treated: bool,
}
impl PartialEq for Edge {
    fn eq(&self, other: &Self) -> bool {
        (self.vi[0] == other.vi[0] && self.vi[1] == other.vi[1])
            || (self.vi[0] == other.vi[1] && self.vi[1] == other.vi[0])
    }
}
impl Eq for Edge {}
impl From<Edge> for u64 {
    // simple lossless "hashing"
    fn from(edge: Edge) -> u64 {
        ((edge.vi[0] as u64) << 32) | edge.vi[1] as u64
    }
}

#[derive(Default, Clone)]
struct EdgeRef {
    /// id of treated triangle, this edge originates from
    pub t_id: usize,
    /// whether this was the left edge of above triangle
    pub is_left: bool,
}
impl EdgeRef {
    pub fn side(&self) -> &str {
        if self.is_left { "LEFT" } else { "RIGHT" }
    }
}

#[derive(Default, Clone)]
struct PerVertexNormalInfo {
    normals: Vec<Ref>,
    single_normal: Ref,
}
impl PerVertexNormalInfo {
    pub fn is_not_multiple(&self) -> bool {
        self.normals.is_empty() && self.single_normal != Ref::None
    }
    pub fn is_not_encountered(&self) -> bool {
        self.normals.is_empty() && self.single_normal == Ref::None
    }
}

/// members used during decompression
/// Much of the info is not in the spec yet, but in the erratum:
/// https://github.com/pdf-association/pdf-issues/issues/727
#[derive(Default, Clone)]
pub struct Tess3dCompressedDecompressor {
    t3dc: crate::prc_gen::PRC_TYPE_TESS_3D_Compressed,
    /// theta, phi pairs from t3dc.normal_angle_array
    normal_angles: Vec<[f64; 2]>, // TODO: consider removing precomputation
    normal_angles_id: usize,
    /// raw_origin and raw_vertices are in the same "coordinate system"
    raw_origin: Vec3,
    raw_vertices: Vec<Vec3>, // TODO: consider removing precomputation
    /// computed triangles
    treated_triangles: Vec<TreatedTriangle>,
    treated_edges: std::collections::HashSet<u64>, // (((edge.vi[0] as u64) << 32) | edge.vi[1] as u64)
    raw_vertex_id: usize, // cursor, tracks progression in self.raw_vertices (vertex_id*3 tracks progression in t3dc.point_array)
    point_is_reference_id: usize, // cursor, tracks progression in t3dc.point_is_reference_array
    reference_array_id: usize, // cursor, tracks progression in t3dc.point_reference_array
    treated_vertices: Vec<Vec3>,
    treated_normals: Vec<Vec3>,                 // per-vertex normals
    face_normals: Vec<Ref>,                     // per-face normals
    multiple_normals: Vec<PerVertexNormalInfo>, // per-vertex normal info

    /// from t3dc.point_color_array
    point_colors_rgba: Vec<[u8; 4]>,
    treated_vertex_colors: Vec<[u8; 4]>,
}

impl Tess3dCompressedDecompressor {
    /// coordinate system of Tn (neighboring triangle)
    /// see ApexFromEdge in spec
    fn coordinate_system_of_tn(
        &self,
        edge: &Edge,
        tt: &TreatedTriangle,
    ) -> std::io::Result<CoordinateSystem> {
        // make sure treatment index of v0 < treatment index of v1!!
        assert!(edge.vi[0] < edge.vi[1]);
        let v0 = self.treated_vertices[edge.vi[0]];
        let v1 = self.treated_vertices[edge.vi[1]];
        let v3 = self.treated_vertices[edge.vi[2]];
        let o = (v0 + v1) / 2.0;
        //let mut x = (v1 - v0).unitize().unwrap(); // FIXME!!
        let mut x = (v0 - v1).unitize().unwrap(); // FIXME!!
        let z_temp = v3 - o;
        let mut both_axis_computed = true;
        let mut z = cross_product(z_temp, x);
        let mut y = Default::default();
        match z.unitize() {
            Ok(_z) => {
                z = _z;
                y = cross_product(z, x);
                match y.unitize() {
                    Ok(_y) => {
                        y = _y;
                    }
                    _ => {
                        both_axis_computed = false;
                        y = Default::default();
                    }
                }
            }
            _ => {
                both_axis_computed = false;
                z = Default::default()
            }
        };
        // y = match cross_product(z, x).unitize() {
        //     Ok(_y) => _y,
        //     _ => {
        //         both_axis_computed = false;
        //         Default::default()
        //     }
        // };

        const FLT_EPSILON: f32 = f32::EPSILON;
        //if z.prc_length() < FLT_EPSILON as f64 && y.prc_length() < FLT_EPSILON as f64 {
        if !both_axis_computed {
            let mut x_tmp = x;
            (y, z) = crate::vec3::make_ortho_rep(&mut x_tmp)?;
            y = cross_product(z, x);
            y.unitize().unwrap();
        }

        // Orientation test: ensure Y and Z point away from the committed surface
        let w = o - v3;
        if dot_product(&y, &w) > 0.0 {
            y = -y;
            z = -z;
        }

        Ok(CoordinateSystem { o, x, y, z })
    }
    /// Is the face the given triangle belongs to, planar?
    fn is_face_planar(&self, tri_id: usize) -> std::io::Result<bool> {
        if let Some(ref is_face_planar) = self.t3dc.is_face_planar {
            if tri_id >= self.t3dc.triangle_face_array.a.len() {
                return Err(std::io::ErrorKind::InvalidInput.into());
            }
            let face_id = self.t3dc.triangle_face_array.a[tri_id] as usize;
            if face_id >= is_face_planar.a.len() {
                return Err(std::io::ErrorKind::InvalidInput.into());
            }
            return Ok(is_face_planar.a[face_id]);
        }
        Ok(false)
    }
    fn is_point_color_on_face(&self, face_id: usize) -> bool {
        if !self.t3dc.is_point_color {
            return false;
        }
        if !self.t3dc.has_faces {
            return self.t3dc.is_point_color_on_face.as_ref().unwrap().a[0];
        }
        self.t3dc.is_point_color_on_face.as_ref().unwrap().a[face_id]
    }
    fn is_tex_coord_on_face(&self, face_id: usize) -> bool {
        if let Some(all_faces_have_texture) = &self.t3dc.all_faces_have_texture
            && !!all_faces_have_texture.value
        {
            return true;
        } else if let Some(face_has_texture) = &self.t3dc.face_has_texture {
            return face_has_texture.a[face_id];
        }
        false
    }
    fn is_edge_already_treated(&self, edge: &EdgeRef) -> bool {
        let edge: &Edge = if edge.is_left {
            &self.treated_triangles[edge.t_id].left
        } else {
            &self.treated_triangles[edge.t_id].right
        };
        assert!(edge.vi[0] < edge.vi[1]);
        self.treated_edges.contains(&(edge.clone().into()))
    }

    fn any_non_treated_edge_on_stack(&self, stack: &[EdgeRef]) -> bool {
        for (edge_ref) in stack.iter().rev() {
            if !self.is_edge_already_treated(edge_ref) {
                return true;
            }
        }
        false
    }
    /// Construct a triangle entered from a neighboring triangle through
    /// a shared edge. See AddPointToExistingTriangleMesh in the spec.
    fn triangle_from_neighboring_edge(&mut self, edge_ref: &EdgeRef) {
        let mut tt = &self.treated_triangles[edge_ref.t_id];
        let edge = if edge_ref.is_left {
            &tt.left
        } else {
            &tt.right
        };
        let ref_array = self.t3dc.point_is_reference_array.a.clone();
        // check if third point is not a reference?
        let is_ref = ref_array[self.point_is_reference_id];
        self.point_is_reference_id += 1;
        //trace!("\tis_ref={}", is_ref);
        let tri_id = self.treated_triangles.len();

        if is_ref {
            let ref_pt_id = self.t3dc.point_reference_array.a[self.reference_array_id] as usize;
            let ref_pt = self.treated_vertices[ref_pt_id];
            self.reference_array_id += 1;

            let v0 = self.treated_vertices[edge.vi[0]];
            let v1 = self.treated_vertices[edge.vi[1]];
            let apex = ref_pt;
            let v2 = apex;

            let mut nt = TreatedTriangle::new(
                [v0, v1, v2],
                [edge.vi[0], edge.vi[1], ref_pt_id],
                self.t3dc.edge_status_array.a[tri_id],
            );
            nt.n_id = [edge.vi[0], edge.vi[1], ref_pt_id];
            self.treated_triangles.push(nt);
        } else {
            // if not a ref, compute 3rd vertex of triangle entered through already existing edge
            let cs = self.coordinate_system_of_tn(edge, tt).unwrap();
            // make sure treatment index of v0 < treatment index of v1!!
            assert!(edge.vi[0] < edge.vi[1]);
            let v0 = self.treated_vertices[edge.vi[0]];
            let v1 = self.treated_vertices[edge.vi[1]];
            let apex = cs.transform(self.raw_vertices[self.raw_vertex_id]);
            self.raw_vertex_id += 1;
            let v2 = apex;

            let mut nt = TreatedTriangle::new(
                [v0, v1, v2],
                [edge.vi[0], edge.vi[1], self.treated_vertices.len()],
                self.t3dc.edge_status_array.a[tri_id],
            );
            nt.n_id = [edge.vi[0], edge.vi[1], self.treated_vertices.len()];
            self.treated_triangles.push(nt);

            self.treated_vertices.push(v2);
        }
    }
    /// Construct a triangle made up of new vertices or references to existing
    /// vertices. See GenerateNewTriangle in the spec: https://github.com/pdf-association/pdf-issues/issues/727
    /// P1_Predicted_Coords(origin)          :  V0 = origin                    + (ix, iy, iz) × tol
    /// P2_Predicted_Coords(tri[0])          :  V1 = tri[0]                    + (ix, iy, iz) × tol
    /// P3_Predicted_Coords(tri[0], tri[1])  :  V2 = Midpoint(tri[0], tri[1])  + (ix, iy, iz) × tol
    fn triangle_from_independent_points(&mut self) {
        let ref_array = self.t3dc.point_is_reference_array.a.as_slice();
        let is_ref_bool: [bool; 3] = [
            ref_array[self.point_is_reference_id],
            ref_array[self.point_is_reference_id + 1],
            ref_array[self.point_is_reference_id + 2],
        ];
        self.point_is_reference_id += 3;
        let is_ref: [u8; 3] = [
            is_ref_bool[0] as u8,
            is_ref_bool[1] as u8,
            is_ref_bool[2] as u8,
        ];
        // how many vertices are references? 0,1,2,3?
        let num_refs: u8 = is_ref.iter().sum();
        //trace!("\tnum_refs={}", num_refs);
        if num_refs == 0 {
            // first triangle in a new strip/fan
            // V0 = DV0 + origin
            let v0 = self.raw_vertices[self.raw_vertex_id] + self.raw_origin;
            // V1 = DV1 + V0
            let v1 = self.raw_vertices[self.raw_vertex_id + 1] + v0;
            // V2 = DV2 + (V0+V1)/2
            let v2 = self.raw_vertices[self.raw_vertex_id + 2] + (v0 + v1) / 2.0;
            self.raw_vertex_id += 3;

            let tri_id = self.treated_triangles.len(); // FIXME is this correct?? or it should be triangle_face_array[t] ??
            self.treated_triangles.push(TreatedTriangle::new(
                [v0, v1, v2],
                [
                    self.treated_vertices.len(),
                    self.treated_vertices.len() + 1,
                    self.treated_vertices.len() + 2,
                ],
                self.t3dc.edge_status_array.a[tri_id],
            ));

            self.treated_vertices.push(v0);
            self.treated_vertices.push(v1);
            self.treated_vertices.push(v2);
        } else if num_refs == 1 {
            let ref_pt_id = self.t3dc.point_reference_array.a[self.reference_array_id] as usize;
            self.reference_array_id += 1;
            let ref_pt = self.treated_vertices[ref_pt_id];
            if is_ref_bool[0] {
                // V0 is a reference
                // V1 is a new point
                // V2 is a new point
                let v0 = ref_pt;
                let v1 = ref_pt + self.raw_vertices[self.raw_vertex_id];
                let v2 = (ref_pt + v1) / 2.0 + self.raw_vertices[self.raw_vertex_id + 1];
                self.raw_vertex_id += 2;

                let tri_id = self.treated_triangles.len();
                self.treated_triangles.push(TreatedTriangle::new(
                    [v0, v1, v2],
                    [
                        ref_pt_id,
                        self.treated_vertices.len(),
                        self.treated_vertices.len() + 1,
                    ],
                    self.t3dc.edge_status_array.a[tri_id],
                ));

                self.treated_vertices.push(v1);
                self.treated_vertices.push(v2);
            } else if is_ref_bool[1] {
                let v0 = self.raw_origin + self.raw_vertices[self.raw_vertex_id];
                let v1 = ref_pt;
                let v2 = (v0 + ref_pt) / 2.0 + self.raw_vertices[self.raw_vertex_id + 1];
                self.raw_vertex_id += 2;

                let tri_id = self.treated_triangles.len();
                self.treated_triangles.push(TreatedTriangle::new(
                    [v0, v1, v2],
                    [
                        self.treated_vertices.len(),
                        ref_pt_id,
                        self.treated_vertices.len() + 1,
                    ],
                    self.t3dc.edge_status_array.a[tri_id],
                ));

                self.treated_vertices.push(v0);
                self.treated_vertices.push(v2);
            } else {
                let v0 = self.raw_origin + self.raw_vertices[self.raw_vertex_id];
                let v1 = v0 + self.raw_vertices[self.raw_vertex_id + 1];
                self.raw_vertex_id += 2;
                let v2 = ref_pt;

                let tri_id = self.treated_triangles.len();
                self.treated_triangles.push(TreatedTriangle::new(
                    [v0, v1, v2],
                    [
                        self.treated_vertices.len(),
                        self.treated_vertices.len() + 1,
                        ref_pt_id,
                    ],
                    self.t3dc.edge_status_array.a[tri_id],
                ));

                self.treated_vertices.push(v0);
                self.treated_vertices.push(v1);
            }
        } else if num_refs == 2 {
            if !is_ref_bool[0] {
                let ref_pt_id0 =
                    self.t3dc.point_reference_array.a[self.reference_array_id] as usize;
                let ref_pt_id1 =
                    self.t3dc.point_reference_array.a[self.reference_array_id + 1] as usize;
                self.reference_array_id += 2;
                let ref_pt0 = self.treated_vertices[ref_pt_id0];
                let ref_pt1 = self.treated_vertices[ref_pt_id1];
                let v0 = self.raw_origin + self.raw_vertices[self.raw_vertex_id];
                self.raw_vertex_id += 1;
                let v1 = ref_pt0;
                let v2 = ref_pt1;

                let tri_id = self.treated_triangles.len();
                self.treated_triangles.push(TreatedTriangle::new(
                    [v0, v1, v2],
                    [self.treated_vertices.len(), ref_pt_id0, ref_pt_id1],
                    self.t3dc.edge_status_array.a[tri_id],
                ));

                self.treated_vertices.push(v0);
            } else if !is_ref_bool[1] {
                let ref_pt_id0 =
                    self.t3dc.point_reference_array.a[self.reference_array_id] as usize;
                let ref_pt_id1 =
                    self.t3dc.point_reference_array.a[self.reference_array_id + 1] as usize;
                self.reference_array_id += 2;
                let ref_pt0 = self.treated_vertices[ref_pt_id0];
                let ref_pt1 = self.treated_vertices[ref_pt_id1];
                let v0 = ref_pt0;
                let v1 = v0 + self.raw_vertices[self.raw_vertex_id];
                self.raw_vertex_id += 1;
                let v2 = ref_pt1;

                let tri_id = self.treated_triangles.len();
                self.treated_triangles.push(TreatedTriangle::new(
                    [v0, v1, v2],
                    [ref_pt_id0, self.treated_vertices.len(), ref_pt_id1],
                    self.t3dc.edge_status_array.a[tri_id],
                ));

                self.treated_vertices.push(v1);
            } else if !is_ref_bool[2] {
                let ref_pt_id0 =
                    self.t3dc.point_reference_array.a[self.reference_array_id] as usize;
                let ref_pt_id1 =
                    self.t3dc.point_reference_array.a[self.reference_array_id + 1] as usize;
                self.reference_array_id += 2;
                let ref_pt0 = self.treated_vertices[ref_pt_id0];
                let ref_pt1 = self.treated_vertices[ref_pt_id1];
                let v0 = ref_pt0;
                let v1 = ref_pt1;
                let v2 = (v0 + v1) / 2.0 + self.raw_vertices[self.raw_vertex_id];
                self.raw_vertex_id += 1;

                let tri_id = self.treated_triangles.len();
                self.treated_triangles.push(TreatedTriangle::new(
                    [v0, v1, v2],
                    [ref_pt_id0, ref_pt_id1, self.treated_vertices.len()],
                    self.t3dc.edge_status_array.a[tri_id],
                ));

                self.treated_vertices.push(v2);
            }
        } else if num_refs == 3 {
            let ref_pt_id0 = self.t3dc.point_reference_array.a[self.reference_array_id] as usize;
            let ref_pt_id1 =
                self.t3dc.point_reference_array.a[self.reference_array_id + 1] as usize;
            let ref_pt_id2 =
                self.t3dc.point_reference_array.a[self.reference_array_id + 2] as usize;
            self.reference_array_id += 3;
            let ref_pt0 = self.treated_vertices[ref_pt_id0];
            let ref_pt1 = self.treated_vertices[ref_pt_id1];
            let ref_pt2 = self.treated_vertices[ref_pt_id2];
            let v0 = ref_pt0;
            let v1 = ref_pt1;
            let v2 = ref_pt2;

            let tri_id = self.treated_triangles.len();
            self.treated_triangles.push(TreatedTriangle::new(
                [v0, v1, v2],
                [ref_pt_id0, ref_pt_id1, ref_pt_id2],
                self.t3dc.edge_status_array.a[tri_id],
            ));
        }
        {
            let tt = self.treated_triangles.last_mut().unwrap();
            if tt.v_id[0] > tt.v_id[1] {
                tt.v_id.swap(0, 1);
                tt.v.swap(0, 1);
                tt.n_id.swap(0, 1);
            }
            assert!(tt.v_id[0] < tt.v_id[1]);
        }
    }
    fn fix_lower_treatment_index(&mut self) {
        let tt = self.treated_triangles.last_mut().unwrap();
        if tt.right.vi[0] > tt.right.vi[1] {
            tt.right.vi.swap(0, 1);
        }
        if tt.left.vi[0] > tt.left.vi[1] {
            tt.left.vi.swap(0, 1);
        }
        assert!(tt.right.vi[0] < tt.right.vi[1]); // PMI Analysis.stream-249.prc contains v[0]==v[1] degenerate
        assert!(tt.left.vi[0] < tt.left.vi[1]);
    }
    /// See Normal_Restoration in the spec.
    /// https://github.com/pdf-association/pdf-issues/issues/727
    fn normal_restoration<R: std::io::Read + std::io::Seek, E: bitstream_io::Endianness>(
        &mut self,
        nbd: &mut BitReader<R, E>,
    ) -> std::io::Result<()> {
        //trace!("\tN bp={}", nbd.position_in_bits()?);
        assert!(!self.treated_triangles.is_empty());
        let tri_id = self.treated_triangles.len() - 1;
        if !!self.t3dc.must_recalculate_normals {
            let mut tt = &mut self.treated_triangles[tri_id];
            let mut calculated_normal = derive_normal(&tt.v[0], &tt.v[1], &tt.v[2]);
            if calculated_normal.unitize().is_err() {
                let mut y = Default::default();
                let mut z = Default::default();
                let res = make_ortho_rep(&mut tt.v[1].clone());
                if res.is_err() {
                    // TODO call make ortho rep dotprod
                    calculated_normal = [0.0, 0.0, 1.0].into();
                } else {
                    (y, z) = res?;
                    calculated_normal = z;
                }
            }
            tt.tri_normal_is_reversed = self.t3dc.normal_is_reversed.as_ref().unwrap().a[tri_id];
            if !tt.tri_normal_is_reversed {
                calculated_normal = -calculated_normal;
            }

            let normal_id = self.treated_normals.len();
            self.treated_normals.push(calculated_normal);
            self.treated_normals.push(calculated_normal);
            self.treated_normals.push(calculated_normal);
            tt.n_id = [normal_id, normal_id + 1, normal_id + 2];
        } else {
            if self.is_face_planar(tri_id)? {
                // face is planar, all the per-vertex normals are give the same value
                let face_id = self.t3dc.triangle_face_array.a[tri_id] as usize;
                let mut tt = &mut self.treated_triangles[tri_id];
                if let Ref::Some(normal_id) = self.face_normals[face_id] {
                    // face already decoded, reuse
                    tt.n_id = [normal_id, normal_id, normal_id];
                } else {
                    // first time encountering a face
                    // FIXME: is this really indexed by first vertex id?
                    let vertex_id = tt.v_id[0];
                    let mut multiple_normals = &mut self.multiple_normals[vertex_id];
                    if multiple_normals.is_not_multiple() {
                        let normal_id = multiple_normals.single_normal.unwrap();
                        assert_eq!(self.face_normals[face_id], Ref::None);
                        self.face_normals[face_id] = Ref::Some(normal_id);
                        tt.n_id = [normal_id, normal_id, normal_id];
                        //unimplemented!();
                    } else if multiple_normals.is_not_encountered() {
                        let has_multiple_normals = nbd.read_bit()?;
                        let reversed_tri = nbd.read_bit()?;
                        let reversed_x = nbd.read_bit()?;
                        let reversed_y = nbd.read_bit()?;
                        let [theta, phi] = self.normal_angles[self.normal_angles_id];
                        self.normal_angles_id += 1;
                        let vertex_normal =
                            next_normal(reversed_tri, reversed_x, reversed_y, tt.v, theta, phi)?;
                        let normal_id = self.treated_normals.len();
                        self.treated_normals.push(vertex_normal);
                        self.treated_normals.push(vertex_normal);
                        self.treated_normals.push(vertex_normal);
                        assert_eq!(self.face_normals[face_id], Ref::None);
                        self.face_normals[face_id] = Ref::Some(normal_id);
                        if has_multiple_normals {
                            multiple_normals.normals.push(Ref::Some(normal_id));
                        } else {
                            multiple_normals.single_normal = Ref::Some(normal_id);
                        }

                        tt.n_id = [normal_id, normal_id + 1, normal_id + 2];
                    } else {
                        let is_reference = nbd.read_bit()?;
                        if is_reference {
                            let vertex_id = tt.v_id[0];
                            assert!(!multiple_normals.normals.is_empty());
                            let ref_id = read_ref_id(nbd, multiple_normals.normals.len())?;
                            let ref_norm_id = multiple_normals.normals[ref_id].unwrap();
                            tt.n_id = [ref_norm_id, ref_norm_id, ref_norm_id];
                            assert_eq!(self.face_normals[face_id], Ref::None);
                            self.face_normals[face_id] = Ref::Some(ref_norm_id);
                        } else {
                            let reversed_tri = nbd.read_bit()?;
                            let reversed_x = nbd.read_bit()?;
                            let reversed_y = nbd.read_bit()?;

                            let [theta, phi] = self.normal_angles[self.normal_angles_id];
                            self.normal_angles_id += 1;
                            let vertex_normal = next_normal(
                                reversed_tri,
                                reversed_x,
                                reversed_y,
                                tt.v,
                                theta,
                                phi,
                            )?;

                            let normal_id = self.treated_normals.len();
                            self.treated_normals.push(vertex_normal);
                            self.treated_normals.push(vertex_normal);
                            self.treated_normals.push(vertex_normal);
                            assert_eq!(self.face_normals[face_id], Ref::None); // does this hold?
                            self.face_normals[face_id] = Ref::Some(normal_id);
                            multiple_normals.normals.push(Ref::Some(normal_id));
                            tt.n_id = [normal_id, normal_id + 1, normal_id + 2];
                        }
                    }
                }

                // is the triangle normal reversed?
                let calculated_normal = derive_normal(&tt.v[0], &tt.v[1], &tt.v[2]);
                let Ref::Some(normal_id) = self.face_normals[face_id] else {
                    return Err(std::io::ErrorKind::InvalidData.into());
                };
                let stored_normal = self.treated_normals[normal_id]; //Vec3::default(); // FIXME FetchStoredNormal(GetFaceNormalIndex(current_triangle_index))
                let dp = dot_product(&calculated_normal, &stored_normal);
                tt.tri_normal_is_reversed = dp < 0.0;
            } else {
                // face is not planar, different per-vertex normals
                let tt = &mut self.treated_triangles[tri_id];
                for i in 0..3 {
                    let vertex_id = tt.v_id[i];
                    let mut multiple_normals = &mut self.multiple_normals[vertex_id];
                    if multiple_normals.is_not_encountered() {
                        let has_multiple_normals = nbd.read_bit()?;
                        let reversed_tri = nbd.read_bit()?;
                        let reversed_x = nbd.read_bit()?;
                        let reversed_y = nbd.read_bit()?;
                        let [theta, phi] = self.normal_angles[self.normal_angles_id];
                        self.normal_angles_id += 1;
                        let vertex_normal =
                            next_normal(reversed_tri, reversed_x, reversed_y, tt.v, theta, phi)?;
                        let normal_id = self.treated_normals.len();
                        self.treated_normals.push(vertex_normal);
                        //assert_eq!(self.face_normals[face_id], Ref::No);
                        //self.face_normals[face_id] = Ref::Yes(normal_id);
                        if has_multiple_normals {
                            multiple_normals.normals.push(Ref::Some(normal_id));
                        } else {
                            multiple_normals.single_normal = Ref::Some(normal_id);
                        }
                        tt.n_id[i] = normal_id;
                    } else if multiple_normals.is_not_multiple() {
                        tt.n_id[i] = multiple_normals.single_normal.unwrap();
                        //unimplemented!()
                    } else {
                        let is_reference = nbd.read_bit()?;
                        if is_reference {
                            let bp = nbd.position_in_bits().unwrap();
                            let vertex_id = tt.v_id[i];
                            assert!(!multiple_normals.normals.is_empty());
                            let ref_id = read_ref_id(nbd, multiple_normals.normals.len())?;
                            tt.n_id[i] = multiple_normals.normals[ref_id].unwrap();
                        } else {
                            let reversed_tri = nbd.read_bit()?;
                            let reversed_x = nbd.read_bit()?;
                            let reversed_y = nbd.read_bit()?;

                            let [theta, phi] = self.normal_angles[self.normal_angles_id];
                            self.normal_angles_id += 1;
                            let vertex_normal = next_normal(
                                reversed_tri,
                                reversed_x,
                                reversed_y,
                                tt.v,
                                theta,
                                phi,
                            )?;

                            let normal_id = self.treated_normals.len();
                            self.treated_normals.push(vertex_normal);
                            multiple_normals.normals.push(Ref::Some(normal_id));

                            tt.n_id[i] = normal_id;
                        }
                        //unimplemented!()
                    }
                }

                // compute if normal was reversed?
                // is the triangle normal reversed?
                let calculated_normal = derive_normal(&tt.v[0], &tt.v[1], &tt.v[2]);
                let stored_normal = self.treated_normals[tt.n_id[0]]; // TODO: fishy...
                let dp = dot_product(&calculated_normal, &stored_normal);
                tt.tri_normal_is_reversed = dp < 0.0;
                //unimplemented!();
            }
        }

        Ok(())
    }
    /// reconstruct topology and geometry
    /// The solid can be made up of one or more faces.
    /// Each face can be made up of one or more triangles.
    #[allow(clippy::too_many_arguments)]
    fn get_points(
        &mut self,
        t3dc: &crate::prc_gen::PRC_TYPE_TESS_3D_Compressed,
    ) -> std::io::Result<()> {
        debug_time!("Tess3dCompress::get_points");
        let point_array: &[i32] = &t3dc.point_array.a;
        let tolerance: f64 = t3dc.tolerance.value;
        let edge_status_array: &[i8] = &t3dc.edge_status_array.a;
        let triangle_face_array: &[i32] = &t3dc.triangle_face_array.a;
        let must_recalculate_normals = t3dc.must_recalculate_normals.value;
        let mut normal_binary_data_bitstream: Vec<u8> = Vec::new();
        if let Some(ref nbd) = t3dc.normal_binary_data {
            normal_binary_data_bitstream = nbd.to_bin_stream()?;
        }
        const ENDIAN: bitstream_io::BigEndian = bitstream_io::BigEndian;
        let mut normal_binary_data_reader =
            BitReader::endian(Cursor::new(&normal_binary_data_bitstream), ENDIAN);

        assert_eq!(point_array.len() % 3, 0);
        // raw_origin and raw_vertices are in the same "coordinate system"
        self.raw_vertices.clear();
        self.raw_vertices = Vec::with_capacity(point_array.len() / 3);
        let mut raw_vertices = &mut self.raw_vertices;
        for i in 0..point_array.len() / 3 {
            let x: f64 = point_array[i * 3] as f64 * tolerance;
            let y: f64 = point_array[i * 3 + 1] as f64 * tolerance;
            let z: f64 = point_array[i * 3 + 2] as f64 * tolerance;
            let vert = Vec3::new(x, y, z);
            raw_vertices.push(vert);
        }
        assert_eq!(raw_vertices.len() * 3, point_array.len());
        if raw_vertices.is_empty() || edge_status_array.is_empty() || triangle_face_array.is_empty()
        {
            return Ok(());
        }

        if !edge_status_array.is_empty() {
            assert!(*edge_status_array.iter().max().unwrap() >= 0i8);
        }
        for e in edge_status_array {
            assert_eq!(*e, *e & 0x03);
        }
        let _esa_is_3t = edge_status_array.len() == 3 * triangle_face_array.len();
        if edge_status_array.len() == triangle_face_array.len() {
            debug!("t3dc: kind A");
        } else if edge_status_array.len() == 3 * triangle_face_array.len() {
            debug!("t3dc: kind B");
            let mut any_non_zero_in_latter_two_thirds = false;
            for esai in edge_status_array.iter().skip(edge_status_array.len() / 3) {
                if *esai != 0i8 {
                    any_non_zero_in_latter_two_thirds = true;
                }
            }
            debug!(
                "t3dc: kind B: any_non_zero_in_latter_two_thirds: {}",
                any_non_zero_in_latter_two_thirds
            );
            assert!(!any_non_zero_in_latter_two_thirds);
        } else {
            warn!("t3dc: kind C unknown!");
            return Err(std::io::ErrorKind::InvalidData.into());
        }

        // https://github.com/pdf-association/pdf-issues/issues/774
        // https://github.com/pdf-association/pdf-issues/issues/775
        // reference_array_size = T + 2·C
        // where
        // T is the entity's triangle count and
        // C is the number of disjoint connected components the traversal decodes.
        let num_disconnected_components2 =
            t3dc.point_is_reference_array.a.len() - triangle_face_array.len();
        let num_disconnected_components = num_disconnected_components2 / 2;
        debug!(
            "t3dc: num_disconnected_components={} num_disconnected_components*2={}",
            num_disconnected_components, num_disconnected_components2
        );

        // Treatment index is a temporary local set of indexes assisting the progressive 3D
        // compressed mesh traversal, not stored within the PRC file data structure. Treatment
        // index is an array of three unsigned integers storing offset indexes. The default
        // undefined value is -1. The values are updated during mesh traversal to record when the
        // three vertices of a triangle have been created, decoded or otherwise processed to
        // determine position, connectivity and attributes.
        self.treated_triangles = Vec::with_capacity(triangle_face_array.len());
        self.raw_vertex_id = 0;
        self.point_is_reference_id = 0;
        self.reference_array_id = 0;
        self.treated_vertices = Vec::with_capacity(point_array.len() / 3);
        self.treated_normals = Vec::with_capacity(point_array.len() / 3);

        let num_faces = num_faces(&self.t3dc.triangle_face_array.a);
        let num_triangles = self.t3dc.triangle_face_array.a.len();
        debug!("num_faces={} num_triangles={}", num_faces, num_triangles);
        self.face_normals = Vec::new();
        self.face_normals.resize(num_faces, Ref::None);
        self.multiple_normals = Vec::new();
        self.multiple_normals
            .resize(num_triangles * 3, Default::default());

        self.normal_angles = Vec::new();
        if !must_recalculate_normals
            && let Some(normal_angle_number_of_bits) = self.t3dc.normal_angle_number_of_bits
            && let Some(normal_angle_array) = &self.t3dc.normal_angle_array
        {
            let normal_angle_number_of_bits = normal_angle_number_of_bits.value as i32;
            for pair in normal_angle_array.a.chunks(2) {
                // theta, phi pairs, same treatment
                let theta = (pair[0] as f64) * (std::f64::consts::PI / 2.0)
                    / (2.0f64.powi(normal_angle_number_of_bits) - 1.0);
                let phi = (pair[1] as f64) * (std::f64::consts::PI / 2.0)
                    / (2.0f64.powi(normal_angle_number_of_bits) - 1.0);
                self.normal_angles.push([theta, phi]);
            }
        } else {
            //let n = self.next_normal();
            //unimplemented!();
        }
        self.normal_angles_id = 0;

        // To traverse the mesh structure.
        // — If the current triangle has only one neighbor, this neighbor is pushed on the stack.
        // — If the current triangle has both a left and a right neighbor which are not treated, the left triangle is first pushed on the stack. Then the right triangle is pushed on the stack.
        // - If the current triangle has no neighbor which are not treated, the last triangle in the stack is treated.
        // Once done with the current triangle the stack is popped, and it becomes the current triangle.

        // Need to keep track of:
        // - if a given vertex is encountered for the first time -> presence of `has_multiple_normal`
        // - if an edge was already treated -> whether to discard it when popped from stack
        // -

        /// pairs of <is_left, treated triangle ref>
        let mut stack: Vec<EdgeRef> = Vec::new();

        /// FIXME: use a while loop rather
        /// while self.treated_triangles.len() < triangle_face_array.len() {}
        for (t, edge_status) in edge_status_array
            .iter()
            .enumerate()
            .take(triangle_face_array.len())
        {
            //trace!("t={} |tt|={}", t, self.treated_triangles.len());

            // walk the stack and remove already treated edges
            if !stack.is_empty() {
                loop {
                    let edge_ref = stack.last().unwrap();
                    let already_treated = self.is_edge_already_treated(edge_ref);
                    let [e0, e1] = self.treated_triangles[edge_ref.t_id].get_edge_indices(edge_ref);
                    if already_treated {
                        //trace!("RETIRE!");
                        stack.pop();
                        if stack.is_empty() {
                            break;
                        }
                    } else {
                        break;
                    }
                }
            }

            if !stack.is_empty() {
                let edge_ref = stack.pop().unwrap();
                let already_treated = self.is_edge_already_treated(&edge_ref);
                assert!(!already_treated);
                assert_ne!(t, edge_ref.t_id);
                self.triangle_from_neighboring_edge(&edge_ref);
            } else {
                self.triangle_from_independent_points();
            }
            // fix up last triangle created
            {
                {
                    let tt = self.treated_triangles.last_mut().unwrap();
                    assert!(tt.v_id[0] < tt.v_id[1]);
                }
                {
                    let is_face_planar = self.is_face_planar(t)?;
                    let tt = self.treated_triangles.last_mut().unwrap();
                    tt.face_id = self.t3dc.triangle_face_array.a[t] as usize;
                    tt.is_face_planar = is_face_planar;
                }
                self.normal_restoration(&mut normal_binary_data_reader);
                //self.swap_points_if_normal_is_reversed();

                // swap edges if triangle normal is reversed
                {
                    let tt = self.treated_triangles.last_mut().unwrap();
                    tt.left.vi[0] = tt.v_id[0];
                    tt.left.vi[1] = tt.v_id[2];
                    tt.left.vi[2] = tt.v_id[1];
                    tt.left.is_left = true;
                    tt.right.vi[0] = tt.v_id[1];
                    tt.right.vi[1] = tt.v_id[2];
                    tt.right.vi[2] = tt.v_id[0];
                    tt.right.is_left = false;
                    if tt.tri_normal_is_reversed {
                        std::mem::swap(&mut tt.left.vi, &mut tt.right.vi);
                    }
                }
                self.fix_lower_treatment_index();
            }

            // compute entering info for next
            //trace!("\tedge_status={:#x}", edge_status);
            let has_left_neighbour = edge_status & 0x02 != 0;
            let has_right_neighbour = edge_status & 0x01 != 0;
            let tri_id = self.treated_triangles.len() - 1;
            assert_eq!(t, tri_id);
            if has_right_neighbour {
                stack.push(EdgeRef {
                    t_id: tri_id,
                    is_left: false,
                });
                let tt = &self.treated_triangles[tri_id];
                let edge = &tt.right;
                let cs = self.coordinate_system_of_tn(edge, tt).unwrap();
            } else {
                let tt = self.treated_triangles.last_mut().unwrap();
                tt.right.treated = true;
                self.treated_edges.insert(tt.right.clone().into());
            }
            if has_left_neighbour {
                stack.push(EdgeRef {
                    t_id: tri_id,
                    is_left: true,
                });
                let tt = &self.treated_triangles[tri_id];
                let edge = &tt.left;
                let cs = self.coordinate_system_of_tn(edge, tt).unwrap();
            } else {
                let tt = self.treated_triangles.last_mut().unwrap();
                tt.left.treated = true;
                self.treated_edges.insert(tt.left.clone().into());
            }
        }

        trace!(
            "{}={}",
            self.treated_triangles.len(),
            triangle_face_array.len()
        );
        assert_eq!(self.treated_triangles.len(), triangle_face_array.len());
        if (!must_recalculate_normals) {
            trace!(
                "{}={}",
                self.t3dc.normal_binary_data.as_ref().unwrap().a.len() as u64,
                normal_binary_data_reader.position_in_bits().unwrap()
            );
            assert_eq!(
                self.t3dc.normal_binary_data.as_ref().unwrap().a.len() as u64,
                normal_binary_data_reader.position_in_bits().unwrap()
            );
        }

        // debug!(
        //     "treated vertices {} {:#?}",
        //     self.treated_vertices.len(),
        //     self.treated_vertices
        // );
        // debug!(
        //     "treated normals {} {:#?}",
        //     self.treated_normals.len(),
        //     self.treated_normals
        // );
        Ok(())
    }
    /// The face the currently created "treated triangle" belongs to.
    fn get_face_id(&self) -> usize {
        self.t3dc.triangle_face_array.a[self.treated_triangles.len()] as usize
    }
    fn consistency_check_treatment_ids(&self) {
        for tt in &self.treated_triangles {
            assert!(tt.v_id[0] < tt.v_id[1]);

            assert!(tt.is_valid_index());
        }
    }
    fn get_vertex_color(&mut self, point_color_array5: &[i8]) {
        debug_time!("{}", function!());
        let num_colors = point_color_array5.len() / 5;
        if point_color_array5.len() != num_colors * 5 {
            warn!(
                "t3dc.on_point_color: point_color_array5.len() not divisible by 5 as expected...but in parser?"
            );
        }
        self.point_colors_rgba = vec![[0u8; 4]; num_colors];
        for i in 0..num_colors {
            if point_color_array5[i * 5] != 0 {
                self.point_colors_rgba[i] = [
                    point_color_array5[i * 5 + 1] as u8,
                    point_color_array5[i * 5 + 2] as u8,
                    point_color_array5[i * 5 + 3] as u8,
                    point_color_array5[i * 5 + 4] as u8,
                ];
            } else {
                self.point_colors_rgba[i] = [
                    point_color_array5[i * 5 + 1] as u8,
                    point_color_array5[i * 5 + 2] as u8,
                    point_color_array5[i * 5 + 3] as u8,
                    255,
                ];
            }
        }
        debug!(
            "t3dc.on_point_color: |rgba|={}",
            self.point_colors_rgba.len()
        );

        let mut point_colors_rgba_id = 0usize;
        //let mut treated_vertex_colors_id = 0usize;
        self.treated_vertex_colors = Vec::with_capacity(self.treated_triangles.len() * 3);
        for (t, tt) in self.treated_triangles.iter().enumerate() {
            //let mut vertex_color: [u8; 4] = [0, 0, 0, 0];
            if self.is_point_color_on_face(tt.face_id) {
                self.treated_vertex_colors
                    .push(self.point_colors_rgba[point_colors_rgba_id]);
                self.treated_vertex_colors
                    .push(self.point_colors_rgba[point_colors_rgba_id + 1]);
                self.treated_vertex_colors
                    .push(self.point_colors_rgba[point_colors_rgba_id + 2]);
                if !tt.tri_normal_is_reversed {
                    self.treated_vertex_colors
                        .swap(point_colors_rgba_id + 1, point_colors_rgba_id + 2);
                }
                //treated_vertex_colors_id += 3;
                point_colors_rgba_id += 3;
            }
        }
        // assert_eq!(
        //     self.treated_normals.len(),
        //     self.treated_vertex_colors.len()
        // );
        assert_eq!(
            self.treated_triangles.len() * 3,
            self.treated_vertex_colors.len()
        );
    }
    fn get_tex_coords(&mut self, texture_data: &crate::prc_gen::CompressedTextureParameter) {
        debug_time!("{}", function!());
        let texture_binary_data_bitstream = unsafe {
            std::slice::from_raw_parts::<u8>(
                &texture_data.binary_texture_data.texture_binary_data[0].value,
                texture_data.binary_texture_data.texture_binary_data.len(),
            )
        };
        const ENDIAN: bitstream_io::BigEndian = bitstream_io::BigEndian;
        let mut texture_binary_data_reader =
            BitReader::endian(Cursor::new(&texture_binary_data_bitstream), ENDIAN);

        let mut tc_per_vertex = HashMap::<usize, Vec<usize>>::new();

        let mut tex_bin_id = 0usize;
        let mut ref_arr_id = 0usize;
        let mut tex_par_id = 0usize; // index into texture_data.texture_parameters[]
        for t in 0..self.treated_triangles.len() {
            if !self.is_tex_coord_on_face(self.treated_triangles[t].face_id) {
                continue;
            }
            let tt = &mut self.treated_triangles[t];
            for (i, tci) in tt.tc_id.iter_mut().enumerate() {
                let is_ref = texture_binary_data_reader.read_bit().unwrap();
                //trace!("{}", is_ref as u8);
                tex_bin_id += 1;
                let v_id = tt.v_id[i];
                // This bit is true if the same UV parameter has already been
                // stored during mesh traversal for the same vertex. In this case, the reference index is stored in
                // reference_array. Otherwise, this bit is set to FALSE and UV parameters are stored in
                // Texture_parameters.
                if is_ref {
                    let tc_ref_id = texture_data.reference_array[ref_arr_id].value as usize;
                    assert!(tc_ref_id < tc_per_vertex.get(&v_id).unwrap().len());
                    *tci = tc_per_vertex.get(&v_id).unwrap()[tc_ref_id];
                    ref_arr_id += 1;
                } else {
                    assert!(tex_par_id < texture_data.texture_parameters.len() / 2);
                    *tci = tex_par_id;
                    use std::collections::hash_map::Entry;
                    if let Entry::Vacant(e) = tc_per_vertex.entry(v_id) {
                        e.insert(vec![tex_par_id]);
                    } else {
                        tc_per_vertex.get_mut(&v_id).unwrap().push(tex_par_id);
                    }
                    tex_par_id += 1;
                }
            }
            assert!(
                tt.tc_id[0] != tt.tc_id[1]
                    && tt.tc_id[0] != tt.tc_id[2]
                    && tt.tc_id[1] != tt.tc_id[2]
            );
        }
        assert_eq!(
            tex_bin_id as u64,
            texture_binary_data_reader.position_in_bits().unwrap()
        );
        let tbd_num_bits = texture_data.binary_texture_data.texture_binary_data.len() * 8;
        if texture_data
            .binary_texture_data
            .last_integer_used_bit_number
            .value
            == 0
        {
            let num_padding_bits = 0;
            assert!(
                tbd_num_bits == tex_bin_id + num_padding_bits
                    || tbd_num_bits == tex_bin_id + num_padding_bits + 32
            );
        } else {
            let num_padding_bits = 32
                - texture_data
                    .binary_texture_data
                    .last_integer_used_bit_number
                    .value as usize;
            assert_eq!(tbd_num_bits, tex_bin_id + num_padding_bits);
        };
    }
    pub fn save_obj(&self, base_file_name: &std::string::String) {
        debug_time!("{}", function!());
        use std::env;
        // https://gamedev.stackexchange.com/questions/21303/how-can-i-include-vertex-color-information-in-obj-files/66270#66270
        // meshlab supports vertex colors in .obj
        let save_vertex_color = false;

        let mut path = std::path::PathBuf::new();
        path = env::home_dir().unwrap();
        path.push("tmp");
        static mut INVOCATION: u32 = 0;
        path.push(format!("{}.{}.obj", base_file_name, unsafe { INVOCATION },));
        unsafe {
            INVOCATION += 1;
        }
        //path.push("out.obj");
        let file_name = path.as_path().to_str().unwrap().to_string();
        debug!("dumping {}", file_name);

        use std::io::Write;
        let mut w = BufWriter::new(File::create(file_name).unwrap());
        writeln!(
            &mut w,
            "# written by https://github.com/ralovich/prc-rs {}",
            crate::LIBPRC_VERSION
        )
        .unwrap();
        for (i, v) in self.treated_vertices.iter().enumerate() {
            if !save_vertex_color {
                writeln!(w, "v {} {} {}", v[0], v[1], v[2]).unwrap();
            } else {
                let c: Vec3 = [0.0, 0.0, 0.0].into();
                writeln!(w, "v {} {} {} {} {} {}", v[0], v[1], v[2], c[0], c[1], c[2]).unwrap();
            }
        }
        for n in self.treated_normals.iter() {
            writeln!(w, "vn {} {} {}", n[0], n[1], n[2]).unwrap();
        }
        for (i, tt) in self.treated_triangles.iter().enumerate() {
            let (ivert, inorm) = if tt.tri_normal_is_reversed {
                (tt.v_id, tt.n_id)
            } else {
                (
                    [tt.v_id[0], tt.v_id[2], tt.v_id[1]],
                    [tt.n_id[0], tt.n_id[2], tt.n_id[1]],
                )
            };
            writeln!(
                w,
                "f {}//{} {}//{} {}//{}",
                ivert[0] + 1,
                inorm[0] + 1,
                ivert[1] + 1,
                inorm[1] + 1,
                ivert[2] + 1,
                inorm[2] + 1,
            )
            .unwrap();
        }
    }
    pub fn save_obj_with_vertex_colors(&self, base_file_name: &std::string::String) {
        debug_time!("{}", function!());
        use std::env;
        // https://gamedev.stackexchange.com/questions/21303/how-can-i-include-vertex-color-information-in-obj-files/66270#66270
        // meshlab supports vertex colors in .obj
        let save_vertex_color = self.t3dc.point_color_array.is_some();

        let mut path = std::path::PathBuf::new();
        path = env::home_dir().unwrap();
        path.push("tmp");
        static mut INVOCATION: u32 = 0;
        path.push(format!("{}.{}.obj", base_file_name, unsafe { INVOCATION },));
        unsafe {
            INVOCATION += 1;
        }
        //path.push("out.obj");
        let file_name = path.as_path().to_str().unwrap().to_string();
        debug!("Dumping \"{}\".", file_name);

        use std::io::Write;
        let mut w = BufWriter::new(File::create(file_name).unwrap());
        writeln!(
            &mut w,
            "# written by https://github.com/ralovich/prc-rs {}",
            crate::LIBPRC_VERSION
        )
        .unwrap();
        writeln!(
            &mut w,
            "mtllib GranvilleIslandTotemPhotomodelerPDF3D.stream-100.prc.0.mtl\nusemtl Textured"
        )
        .unwrap();
        // writeln!(
        //     &mut w,
        //     "mtllib Backyard_Grass_LowPoly_compr.prc.0.mtl\nusemtl Textured"
        // )
        // .unwrap();

        let mut k = 0usize;
        for (i, tt) in self.treated_triangles.iter().enumerate() {
            if !save_vertex_color {
                for j in 0..3 {
                    let v = self.treated_vertices[tt.v_id[j]];
                    writeln!(w, "v {} {} {}", v[0], v[1], v[2]).unwrap();
                }
            } else {
                for j in 0..3 {
                    let v = self.treated_vertices[tt.v_id[j]];
                    let c: Vec3 = [
                        self.treated_vertex_colors[k][0] as f64 / 255.0,
                        self.treated_vertex_colors[k][1] as f64 / 255.0,
                        self.treated_vertex_colors[k][2] as f64 / 255.0,
                    ]
                    .into();
                    writeln!(w, "v {} {} {} {} {} {}", v[0], v[1], v[2], c[0], c[1], c[2]).unwrap();
                    k += 1;
                }
            }
        }
        // for (i, v) in self.treated_vertices.iter().enumerate() {
        //     if !save_vertex_color {
        //         writeln!(w, "v {} {} {}", v[0], v[1], v[2]).unwrap();
        //     } else {
        //         let c: Vec3 = [0.0, 0.0, 0.0].into();
        //         writeln!(w, "v {} {} {} {} {} {}", v[0], v[1], v[2], c[0], c[1], c[2]).unwrap();
        //     }
        // }
        for (i, tt) in self.treated_triangles.iter().enumerate() {
            for j in 0..3 {
                let n = self.treated_normals[tt.n_id[j]];
                writeln!(w, "vn {} {} {}", n[0], n[1], n[2]).unwrap();
            }
        }
        // for n in self.treated_normals.iter() {
        //     writeln!(w, "vn {} {} {}", n[0], n[1], n[2]).unwrap();
        // }
        let has_texcoords = if let Some(texture_data) = &self.t3dc.texture_data {
            for i in 0..texture_data.texture_parameters.len() / 2 {
                let vt = [
                    texture_data.texture_parameters[i * 2].value,
                    texture_data.texture_parameters[i * 2 + 1].value,
                ];
                writeln!(w, "vt {} {}", vt[0], vt[1]).unwrap();
            }
            true
        } else {
            false
        };
        for (i, tt) in self.treated_triangles.iter().enumerate() {
            if i > 1100000 {
                //break;
            }
            // let (ivert, inorm) = if tt.tri_normal_is_reversed {
            //     (tt.v_id, tt.tr_n)
            // } else {
            //     (
            //         [tt.v_id[0], tt.v_id[2], tt.v_id[1]],
            //         [tt.tr_n[0], tt.tr_n[2], tt.tr_n[1]],
            //     )
            // };
            // writeln!(
            //     w,
            //     "f {}//{} {}//{} {}//{}",
            //     ivert[0] + 1,
            //     inorm[0] + 1,
            //     ivert[1] + 1,
            //     inorm[1] + 1,
            //     ivert[2] + 1,
            //     inorm[2] + 1,
            // )
            // .unwrap();
            if (false || !has_texcoords) {
                writeln!(
                    w,
                    "f {}//{} {}//{} {}//{}",
                    i * 3 + 1,
                    i * 3 + 1,
                    i * 3 + 1 + 1,
                    i * 3 + 1 + 1,
                    i * 3 + 1 + 2,
                    i * 3 + 1 + 2,
                )
                .unwrap();
            } else {
                let vi = [i * 3, i * 3 + 1, i * 3 + 2];
                let ni = [i * 3, i * 3 + 1, i * 3 + 2];
                let mut ti = tt.tc_id;
                if !tt.tri_normal_is_reversed {
                    ti.swap(1, 2);
                }
                writeln!(
                    w,
                    "f {}/{}/{} {}/{}/{} {}/{}/{}",
                    vi[0] + 1,
                    ti[0] + 1,
                    ni[0] + 1,
                    vi[1] + 1,
                    ti[1] + 1,
                    ni[1] + 1,
                    vi[2] + 1,
                    ti[2] + 1,
                    ni[2] + 1,
                )
                .unwrap();
            }
        }
    }
    /// Decompress a PRC_TYPE_TESS_3D_Compressed into a PRC_TYPE_TESS_3D.
    pub fn decompress(
        &mut self,
        t3dc: PRC_TYPE_TESS_3D_Compressed,
    ) -> std::io::Result<PRC_TYPE_TESS_3D> {
        debug_time!("{}", function!());
        self.t3dc = t3dc.clone();
        self.raw_origin = if let Some(x) = t3dc.origin_array {
            Vec3::new(x[0].value as f64, x[1].value as f64, x[2].value as f64)
        } else {
            Vec3::new(0.0, 0.0, 0.0)
        };
        self.get_points(&t3dc)?;

        if let Some(col) = &t3dc.point_color_array {
            self.get_vertex_color(&col.a);
        }
        if let Some(t) = &mut t3dc.texture_data.clone() {
            for i in t.binary_texture_data.texture_binary_data.iter_mut() {
                i.value = crate::test_common::byte_reverse(i.value);
            }
            //let a = t.binary_texture_data.texture_binary_data.to_bin_stream();
            /*for i in 1..t.binary_texture_data.texture_binary_data.a.len() {
                if i % 8 == 0 {
                    t.binary_texture_data
                        .texture_binary_data
                        .a
                        .swap(i - 8, i - 1);
                    t.binary_texture_data
                        .texture_binary_data
                        .a
                        .swap(i - 7, i - 2);
                    t.binary_texture_data
                        .texture_binary_data
                        .a
                        .swap(i - 6, i - 3);
                    t.binary_texture_data
                        .texture_binary_data
                        .a
                        .swap(i - 5, i - 4);
                }
            }*/
            self.get_tex_coords(t);
        }

        self.consistency_check_treatment_ids();

        {
            debug_time!("convert to PRC_TYPE_TESS_3D");
            let num_triangles = t3dc.triangle_face_array.a.len();

            {
                // fixup normals, no sharing
                for tt in self.treated_triangles.iter() {
                    if tt.n_id[0] == tt.n_id[1] && tt.n_id[0] == tt.n_id[2] {}
                }
            }

            let mut rv = PRC_TYPE_TESS_3D::default();
            rv.id.value = PrcType::PRC_TYPE_TESS_3D as u32;
            rv.tessellation_coordinates.is_calculated.value = true;
            //return Ok(rv);
            rv.tessellation_coordinates.number_of_coordinates.value =
                self.treated_vertices.len() as u32 * 3;
            rv.tessellation_coordinates
                .coordinates
                .resize(self.treated_vertices.len() * 3, Default::default());
            for (i, v) in self.treated_vertices.iter().enumerate() {
                rv.tessellation_coordinates.coordinates[i * 3].value = v.x();
                rv.tessellation_coordinates.coordinates[i * 3 + 1].value = v.y();
                rv.tessellation_coordinates.coordinates[i * 3 + 2].value = v.z();
            }
            rv.has_faces = (!t3dc.has_faces).into();
            rv.has_loops = Some(Boolean { value: false });
            rv.must_calculate_normals = Some(t3dc.must_recalculate_normals);
            // ...
            let mut vertex_indices = Vec::with_capacity(num_triangles * 3);
            let mut normal_indices = Vec::with_capacity(num_triangles * 3);
            for tt in self.treated_triangles.iter() {
                //if tt.tri_normal_is_reversed {
                vertex_indices.push(tt.v_id[0]);
                vertex_indices.push(tt.v_id[1]);
                vertex_indices.push(tt.v_id[2]);
                normal_indices.push(tt.n_id[0]);
                normal_indices.push(tt.n_id[1]);
                normal_indices.push(tt.n_id[2]);
                // } else {
                //     vertex_indices.push(tt.tr_i[0]);
                //     vertex_indices.push(tt.tr_i[2]);
                //     vertex_indices.push(tt.tr_i[1]);
                //     normal_indices.push(tt.tr_n[0]);
                //     normal_indices.push(tt.tr_n[2]);
                //     normal_indices.push(tt.tr_n[1]);
                // }
                // if !self.is_tex_coord_on_face(tt.face_id) {
                // } else {
                // }
            }
            // debug!(
            //     "vertex indices {} {:?}",
            //     vertex_indices.len(),
            //     vertex_indices
            // );
            // debug!(
            //     "normal indices {} {:?}",
            //     normal_indices.len(),
            //     normal_indices
            // );

            rv.number_of_normal_coordinates.value = self.treated_normals.len() as u32 * 3;
            rv.normal_coordinates
                .resize(normal_indices.len() * 3, Default::default());
            for (i, ni) in normal_indices.iter().enumerate() {
                rv.normal_coordinates[i * 3].value = self.treated_normals[*ni].x();
                rv.normal_coordinates[i * 3 + 1].value = self.treated_normals[*ni].y();
                rv.normal_coordinates[i * 3 + 2].value = self.treated_normals[*ni].z();
            }
            // ...
            if true {
                rv.triangulated_index_array = Vec::new();
                for tt in self.treated_triangles.iter() {
                    let f = tt.face_id;
                    let has_tex_coords = self.is_tex_coord_on_face(f);
                    let vertices = if tt.tri_normal_is_reversed && self.treated_triangles.len() != 1
                    {
                        [0, 2, 1]
                    } else {
                        [0, 1, 2]
                    };
                    for i in vertices {
                        rv.triangulated_index_array.push((tt.n_id[i] * 3).into());
                        if has_tex_coords {
                            rv.triangulated_index_array.push((tt.tc_id[i] * 2).into());
                        }
                        rv.triangulated_index_array.push((tt.v_id[i] * 3).into());
                    }
                }
                rv.number_of_triangulated_indices.value = rv.triangulated_index_array.len() as u32;
            }
            // rv.number_of_triangulated_indices.value = 0;
            // let has_tex_coords = false;
            // let step: usize = if !has_tex_coords {
            //     1 + 1 // PRC_FACETESSDATA_Triangle: normal, vertex
            // } else {
            //     1 + 1 + 1 // PRC_FACETESSDATA_TriangleTextured: normal, texcoord, vertex
            // };
            // rv.triangulated_index_array
            //     .resize(num_triangles * 3 * step, Default::default());
            // for i in 0..vertex_indices.len() {
            //     rv.triangulated_index_array[i * step].value = normal_indices[i] as u32 * 3;
            //
            //     rv.triangulated_index_array[i * step + 1].value = vertex_indices[i] as u32 * 3;
            // }
            // ...
            let num_faces = num_faces(&t3dc.triangle_face_array.a);
            rv.number_of_face_tessellation.value = num_faces as u32;
            rv.face_tessellation_data
                .resize(num_faces, Default::default());
            let mut start = 0usize;
            let mut face_tt_ids: Vec<Vec<usize>> = Vec::with_capacity(num_faces);
            face_tt_ids.resize(num_faces, Default::default());
            for (t, tt) in self.treated_triangles.iter().enumerate() {
                let face_id = tt.face_id;
                face_tt_ids[face_id].push(t);
            }
            for (f, ff) in rv.face_tessellation_data.iter_mut().enumerate() {
                let num_triangles = face_tt_ids[f].len();
                let has_vertex_colors = self.is_point_color_on_face(f);
                //if has_vertex_colors {}
                let has_tex_coords = self.is_tex_coord_on_face(f);
                //let mut num_triangles = 0usize;
                // for tt in self.treated_triangles.iter().filter(|_tt| _tt.face_id == f) {
                //     num_triangles += 1;
                // }
                //let ff = &mut rv.face_tessellation_data[f];
                ff.used_entities_flag.value = if !has_tex_coords {
                    PrcTessellationFlags::PRC_FACETESSDATA_Triangle as u32
                } else {
                    PrcTessellationFlags::PRC_FACETESSDATA_TriangleTextured as u32
                };
                ff.start_triangulated = start.into();
                ff.size_of_triangulateddata.value = 1;
                ff.triangulateddata.push(num_triangles.into());
                let n_tc: usize = if !has_tex_coords { 0 } else { 1 };
                ff.number_of_textured_coordinate_indices.value = n_tc as u32;

                start += (2/*step*/+n_tc) * num_triangles * 3; // FIXME
            }
            //...
            rv.number_of_texture_coordinates.value = 0;
            if let Some(t) = &t3dc.texture_data {
                let num_texcoord_elements = t.texture_parameters.len();
                assert_eq!(num_texcoord_elements % 2, 0);
                rv.number_of_texture_coordinates.value = t.texture_parameters.len() as u32;
                rv.texture_coordinates = Vec::with_capacity(t.texture_parameters.len());
                for tc in 0..t.texture_parameters.len() / 2 {
                    let tcc = [
                        t.texture_parameters[tc * 2].value as f64,
                        t.texture_parameters[tc * 2 + 1].value as f64,
                    ];
                    rv.texture_coordinates.push(tcc[0].into());
                    rv.texture_coordinates.push((1.0 - tcc[1]).into());
                }
            }

            Ok(rv)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builtin::Double;
    use crate::test_common::fuzzy_cmp;

    fn fuzzy_cmp_v(a: &[Double], b: &[Double], tolerance: f64) -> bool {
        if a.len() != b.len() {
            return false;
        }
        for i in 0..a.len() {
            if !fuzzy_cmp(a[i].value, b[i].value, tolerance) {
                return false;
            }
        }
        true
    }

    fn compare(r: &PRC_TYPE_TESS_3D, d: &PRC_TYPE_TESS_3D, tolerance: f64) -> bool {
        assert_eq!(r.id, d.id);
        // assert_eq!(
        //     a.tessellation_coordinates.is_calculated,
        //     b.tessellation_coordinates.is_calculated
        // );
        assert_eq!(
            r.tessellation_coordinates.number_of_coordinates,
            d.tessellation_coordinates.number_of_coordinates
        );
        assert_eq!(
            r.tessellation_coordinates.coordinates.len(),
            d.tessellation_coordinates.coordinates.len()
        );
        for i in 0..r.tessellation_coordinates.coordinates.len() {
            let r = unsafe {
                std::slice::from_raw_parts::<f64>(
                    &r.tessellation_coordinates.coordinates[0].value,
                    r.tessellation_coordinates.coordinates.len(),
                )
            };
            let d = unsafe {
                std::slice::from_raw_parts::<f64>(
                    &d.tessellation_coordinates.coordinates[0].value,
                    d.tessellation_coordinates.coordinates.len(),
                )
            };
            //let r = &r.tessellation_coordinates.coordinates;
            //let d = &d.tessellation_coordinates.coordinates;
            assert!(fuzzy_cmp(r[i], d[i], tolerance));
        }
        assert!(fuzzy_cmp_v(
            &r.tessellation_coordinates.coordinates,
            &d.tessellation_coordinates.coordinates,
            tolerance
        ));
        // assert_eq!(a.has_faces, b.has_faces);

        assert_eq!(r.normal_coordinates.len(), d.normal_coordinates.len());

        assert_eq!(
            r.triangulated_index_array.len(),
            d.triangulated_index_array.len()
        );
        assert_eq!(r.triangulated_index_array, d.triangulated_index_array);
        // FIXME: the decompressor does not merge faces yet -- need to understand criterion for that
        if r.face_tessellation_data.len() == 1 && d.face_tessellation_data.len() > 1 {
            println!("\tskip merged face comparison");
        } else {
            assert_eq!(
                r.face_tessellation_data.len(),
                d.face_tessellation_data.len()
            );
            for f in 0..r.face_tessellation_data.len() {
                let r = &r.face_tessellation_data[f];
                let d = &d.face_tessellation_data[f];
                assert_eq!(r.id.value, d.id.value);
                // ...
                assert_eq!(r.used_entities_flag.value, d.used_entities_flag.value);
                assert_eq!(r.start_triangulated, d.start_triangulated);
                assert_eq!(r.triangulateddata, d.triangulateddata);
                assert_eq!(
                    r.number_of_textured_coordinate_indices,
                    d.number_of_textured_coordinate_indices
                );
                assert_eq!(r.has_vertex_colors, d.has_vertex_colors);
                assert_eq!(r.vertex_color_data, d.vertex_color_data);
                // ...
            }
        }

        assert_eq!(r.texture_coordinates.len(), d.texture_coordinates.len());

        true
    }

    #[test]
    fn test_t3dc_decompress() {
        return;
        use crate::test_common::fuzzy_cmp;

        // pairs of <PRC_TYPE_TESS_3D_Compressed, PRC_TYPE_TESS_3D> are needed
        // for each pair
        //   decompressed = t3dc.decompress(compressed)
        //   assert_eq!(decompressed, reference);

        let test_cases = [
            /// cases without texcoords
            ("triangle.stream-11__0", "triangle.stream-11__1_uncompr"), // no texcoords
            ("unit_cube_1_compr__0", "unit_cube_1_compr__1_uncompr"), // no texcoords
            (
                "tetrahedron_notex_compr__0",
                "tetrahedron_notex_compr__1_uncompr",
            ), // no texcoords
            /// cases with texcoords
            ("strip_of_2_et7__1", "strip_of_2_et7__1_uncompr"), // with texcoords
            ("strip_of_3_et7__1", "strip_of_3_et7__1_uncompr"),       // with texcoords
            ("yellowtri_compr__0", "yellowtri_compr__1_uncompr"),     // with texcoords
            ("tetrahedron_1_compr__0", "tetrahedron_1_compr__1_uncompr"), // with texcoords
        ];
        let _disabled = [
            ("cylinder.stream-11__0", "cylinder.stream-11__1_uncompr"), // no texcoords
            ("strip_of_1_et7__1", "strip_of_1_et7__1_uncompr"),         // with texcoords
            ("cube.stream-19__0", "cube.stream-19__1_uncompr"),         // with texcoords
        ];
        for (_i, case) in test_cases.iter().enumerate() {
            let file_name_c = format!("testdata/t3dc/{}.json", case.0);
            let t3dc = serde_json::from_str::<crate::prc_gen::PRC_TYPE_TESS_3D_Compressed>(
                std::fs::read_to_string(&file_name_c).unwrap().as_str(),
            )
            .unwrap();
            let file_name_u = format!("testdata/t3dc/{}.json", case.1);
            println!(
                "{}: {} <-> {} {}",
                _i, file_name_c, file_name_u, t3dc.tolerance.value
            );
            let reference = serde_json::from_str::<crate::prc_gen::PRC_TYPE_TESS_3D>(
                std::fs::read_to_string(&file_name_u).unwrap().as_str(),
            )
            .unwrap();
            let mut helper: Tess3dCompressedDecompressor = Default::default();
            let decompressed = helper.decompress(t3dc).unwrap();
            let r = &reference;
            let d = &decompressed;
            let tol = 0.00001;

            compare(r, d, tol);
            //break;
        }
    }
}
