// -*- mode: rust; coding: utf-8-unix -*-
//
// SPDX-License-Identifier: MIT
//
// SPDX-FileCopyrightText: Copyright Kristóf Ralovich (C) 2025-2026. All rights reserved.
//

/// Helpers and tests for auto-generated types.
/// TODO: rename to prc_gen_helpers.rs
use crate::constants::{MarkupEntityCodes, PRC_TYPE_TESS_MarkupFlags};
use crate::function;
use crate::prc_gen::{
    CompressedCurve_idConcrete, PRC_TYPE_TOPO_Body_idConcrete, PRC_TYPE_TOPO_idConcrete,
};
use crate::ren_prim::Color;
use crate::ren_prim::RenPrimLineStrip;
use crate::ren_prim::RenderingPrimitive;
use crate::vec3::Vec3;
use log::{debug, info};
use measure_time::debug_time;
use std::fmt::{Display, Formatter};

impl Display for crate::prc_gen::Name {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        if let Some(name) = &self.name {
            write!(f, "{}", name.value)
        } else {
            write!(f, "")
        }
    }
}

impl crate::prc_gen::PtrCurve {
    pub fn count_breps(&self) -> usize {
        0
    }
}
impl crate::prc_gen::PtrSurface {
    pub fn count_breps(&self) -> usize {
        0
    }
}
impl crate::prc_gen::PtrTopology {
    pub fn count_breps(&self) -> usize {
        if let Some(topo) = &self.topo {
            return match &topo.id_concrete {
                PRC_TYPE_TOPO_idConcrete::mv(_mv) => 1,
                PRC_TYPE_TOPO_idConcrete::uv(_uv) => 1,
                PRC_TYPE_TOPO_idConcrete::f(f) => {
                    f.surface_geometry.count_breps()
                        + f.loops.iter().fold(0usize, |acc, t| acc + t.count_breps())
                }
                PRC_TYPE_TOPO_idConcrete::s(s) => s
                    .faces
                    .iter()
                    .fold(0usize, |acc, fis| acc + fis.face.count_breps()),
                PRC_TYPE_TOPO_idConcrete::c(c) => {
                    c.shells.iter().fold(0usize, |acc, s| acc + s.count_breps())
                }
                _ => 0usize,
            };
        }
        0usize
    }
}
impl crate::prc_gen::RefOrCompressedCurve {
    pub fn count_breps(&self) -> usize {
        let mut num_breps = 0usize;
        if let Some(cc) = &self.compressed_curve {
            num_breps += cc.count_breps();
        }
        if let Some(_r) = self.index_compressed_curve {
            // FIXME: need to be able to look up ref{_c.curves.iter().fold(0size, |acc, r| acc + r.compressed_curve)}
            //num_breps +=
        }
        num_breps
    }
}
impl crate::prc_gen::CompressedCurve {
    pub fn count_breps(&self) -> usize {
        match &self.id_concrete {
            CompressedCurve_idConcrete::line(_l) => 1,
            CompressedCurve_idConcrete::circ(_c) => {
                let mut num_breps = 0usize;
                if let Some(_gc) = _c.general_circle {
                    num_breps += 1;
                }
                if let Some(_pc) = _c.particular_circle {
                    num_breps += 1;
                }
                num_breps
            }
            CompressedCurve_idConcrete::bspl(_b) => 1,
            CompressedCurve_idConcrete::compcrv(_c) => _c
                .curves
                .iter()
                .fold(0usize, |acc, r| acc + r.count_breps()),
            CompressedCurve_idConcrete::ellipse(_e) => 1,
            _ => 0,
        }
    }
}
impl crate::prc_gen::ContentCompressedFace {
    pub fn count_breps(&self) -> usize {
        if self.ana_face.is_some() {
            //self.ana_face.unwrap().trim_loop.unwrap()[0].curves[0].compressed_curve.unwrap().id_concrete
        }
        0
    }
}
impl crate::prc_gen::PRC_TYPE_ASM_FileStructureGeometry {
    pub fn count_breps(&self) -> usize {
        let mut num_breps = 0usize;
        for tc in self.exact_geometry.topo_contexts.iter() {
            for b in tc.bodies.iter() {
                match &b.id_concrete {
                    PRC_TYPE_TOPO_Body_idConcrete::topo_bd(bd) => {
                        for c in bd.connex.iter() {
                            num_breps += c.count_breps();
                        }
                    }
                    PRC_TYPE_TOPO_Body_idConcrete::topo_bdc(bdc) => {
                        if let Some(cs) = &bdc.single {
                            for c in &cs.faces {
                                match &c.id_concrete {
                                    crate::prc_gen::CompressedFace_idConcrete::ip(ip) => {
                                        num_breps += ip.face.count_breps();
                                    }
                                    crate::prc_gen::CompressedFace_idConcrete::icy(icy) => {
                                        num_breps += icy.face.count_breps();
                                    }
                                    _ => {}
                                }
                            }
                        }
                    }
                    _ => num_breps += 0,
                }
            }
        }
        num_breps
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Matrix4x4 {
    pub a: [f64; 16],
}
impl Matrix4x4 {
    pub fn identity() -> Self {
        let mut rv = Matrix4x4 { a: [0.0; 16] };
        rv.a[0] = 1.0;
        rv.a[5] = 1.0;
        rv.a[10] = 1.0;
        rv.a[15] = 1.0;
        rv
    }
    fn mult(a: &Matrix4x4, b: &Matrix4x4) -> Matrix4x4 {
        let mut rv = Matrix4x4 { a: [0.0; 16] };
        for i in 0..4 {
            for j in 0..4 {
                rv.a[i * 4 + j] = 0.0;
                for k in 0..4 {
                    rv.a[i * 4 + j] += a.a[i * 4 + k] * b.a[k * 4 + j];
                }
            }
        }
        rv
    }
}
impl Default for Matrix4x4 {
    fn default() -> Self {
        Matrix4x4::identity()
    }
}

#[derive(Clone, Default)]
struct MarkupGraphicsState {
    pub mat: Matrix4x4,
    pub line_width: Option<f64>,
    //pub color_id: Option<usize>,
    pub line_stipple_id: Option<usize>,
    //pub font_id: Option<usize>,
}

impl crate::prc_gen::PRC_TYPE_TESS_Markup {
    fn next_code(&self, cursor: &mut usize) -> std::io::Result<u32> {
        if self.code_numbers.len() > *cursor {
            let rv = self.code_numbers[*cursor].value;
            *cursor += 1;
            Ok(rv)
        } else {
            Err(std::io::ErrorKind::NotFound.into())
        }
    }
    fn next_double(&self, cursor: &mut usize) -> std::io::Result<f64> {
        if self.tessellation_coordinates.coordinates.len() > *cursor {
            let rv = self.tessellation_coordinates.coordinates[*cursor].value;
            *cursor += 1;
            Ok(rv)
        } else {
            Err(std::io::ErrorKind::NotFound.into())
        }
    }
    fn next_point(&self, cursor: &mut usize) -> std::io::Result<[f64; 3]> {
        let x = self.next_double(&mut *cursor)?;
        let y = self.next_double(&mut *cursor)?;
        let z = self.next_double(&mut *cursor)?;
        Ok([x, y, z])
    }
    // TODO: rename to extract_primitives()
    pub fn decode(&self) -> std::io::Result<Vec<RenderingPrimitive>> {
        debug_time!("{}", function!());

        let mut code_id = 0usize; // cursor, tracks progression in self.code_numbers
        let mut double_id = 0usize; // cursor, tracks progression in self.tessellation_coordinates.coordinates
        let mut stack = Vec::<MarkupGraphicsState>::new();
        stack.push(MarkupGraphicsState::default());

        // NOTE: logic would be broken if nested
        let mut inside_face_view_model = false;
        let mut inside_frame_draw_model = false;
        let mut inside_fixed_size_model = false;

        let mut current_color_id = 0usize;

        let mut prims = Vec::<RenderingPrimitive>::new();
        while code_id < self.code_numbers.len() {
            let code = self.next_code(&mut code_id)?;
            let num_inner_codes = code & PRC_TYPE_TESS_MarkupFlags::PRC_MARKUP_IntegerMask as u32;
            let num_doubles = self.next_code(&mut code_id)?;
            // Each entity has at least two codes. The first code contains the entity type and the number of specific
            // inner codes. The second code is the number of doubles (coordinates) for this entity. These doubles are
            // located in the coordinates array.
            if code & PRC_TYPE_TESS_MarkupFlags::PRC_MARKUP_IsMatrix as u32 != 0 {
                if num_doubles != 0 {
                    let mut m: Matrix4x4 = Matrix4x4 { a: [0.0; 16] };
                    for element in m.a.iter_mut() {
                        *element = self.next_double(&mut double_id)?;
                    }
                    info!("+m {} {} {:?}", num_inner_codes, num_doubles, m);
                    let mut new_state = (*stack.last().unwrap()).clone();
                    new_state.mat = m;
                    stack.push(new_state);
                } else {
                    info!("-m end");
                    assert_eq!(0, num_doubles);
                    assert_eq!(0, num_inner_codes);
                    stack.pop();
                }
            } else if code & PRC_TYPE_TESS_MarkupFlags::PRC_MARKUP_IsExtraData as u32 != 0 {
                let extra_data_type =
                    (code & PRC_TYPE_TESS_MarkupFlags::PRC_MARKUP_ExtraDataType as u32) >> 21;
                //info!("e {}", extra_data_type);
                match extra_data_type {
                    // TODO: MarkupEntityCodes::Pattern
                    // TODO: MarkupEntityCodes::Picture
                    val if val == MarkupEntityCodes::Triangles as u32 => {
                        info!("tri {} {}", num_inner_codes, num_doubles);
                        let num_points = num_doubles / 3;
                        assert_eq!(num_doubles, num_points * 3);
                        let mut points = Vec::new();
                        for _j in 0..num_points {
                            points.push(self.next_point(&mut double_id)?);
                        }
                        debug!("{:?}", points);
                    }
                    // TODO: MarkupEntityCodes::Quads
                    val if val == MarkupEntityCodes::Face_view_model as u32 => {
                        if !inside_face_view_model {
                            if num_doubles != 0 {
                                let pt = self.next_point(&mut double_id)?;
                                info!(
                                    "+fvm {} {} [{}]",
                                    num_inner_codes,
                                    num_doubles,
                                    Vec3::from(pt)
                                );
                            } else {
                                // Only seen this in ...stream-153.prc, wondering if this is not a miscoded "-fdm" ... otherwise the stack is not played back.
                                info!("+fvm {} {}", num_inner_codes, num_doubles);
                            }
                        } else {
                            info!("-fvm end");
                            assert_eq!(0, num_inner_codes);
                            assert_eq!(0, num_doubles);
                        }
                        inside_face_view_model = !inside_face_view_model;
                    }
                    val if val == MarkupEntityCodes::Frame_draw_model as u32 => {
                        if !inside_frame_draw_model {
                            let pt = self.next_point(&mut double_id)?;
                            info!(
                                "+fdm {} {} [{}]",
                                num_inner_codes,
                                num_doubles,
                                Vec3::from(pt)
                            );
                        } else {
                            info!("-fdm end");
                            assert_eq!(0, num_inner_codes);
                            assert_eq!(0, num_doubles);
                        }
                        inside_frame_draw_model = !inside_frame_draw_model;
                    }
                    val if val == MarkupEntityCodes::Fixed_Size_Model as u32 => {
                        if !inside_fixed_size_model {
                            let x = self.next_double(&mut double_id)?;
                            let y = self.next_double(&mut double_id)?;
                            let z = self.next_double(&mut double_id)?;
                            info!(
                                "+fsm {} {} [{}]",
                                num_inner_codes,
                                num_doubles,
                                Vec3::new(x, y, z)
                            );
                        } else {
                            info!("-fsm end");
                            assert_eq!(0, num_inner_codes);
                            assert_eq!(0, num_doubles);
                        }
                        inside_fixed_size_model = !inside_fixed_size_model;
                    }
                    val if val == MarkupEntityCodes::Symbol as u32 => {
                        assert_eq!(num_doubles, 3);
                        assert_eq!(num_inner_codes, 1);
                        let x = self.next_double(&mut double_id)?;
                        let y = self.next_double(&mut double_id)?;
                        let z = self.next_double(&mut double_id)?;
                        let pic_id = self.next_code(&mut code_id)?;
                        info!("picture ref: {} [{}]", pic_id, Vec3::new(x, y, z));
                    }
                    val if val == MarkupEntityCodes::Cylinder as u32 => {
                        assert_eq!(num_doubles, 3);
                        assert_eq!(num_inner_codes, 0);
                        let x = self.next_double(&mut double_id)?;
                        let y = self.next_double(&mut double_id)?;
                        let z = self.next_double(&mut double_id)?;
                        info!("cylinder: [{}]", Vec3::new(x, y, z));
                    }
                    val if val == MarkupEntityCodes::Color as u32 => {
                        assert_eq!(num_doubles, 0);
                        assert_eq!(num_inner_codes, 1);
                        let color_id = self.next_code(&mut code_id)? as usize;
                        info!("color ref: {}", color_id);
                        current_color_id = color_id;
                    }
                    val if val == MarkupEntityCodes::Line_stipple as u32 => {
                        assert_eq!(num_doubles, 0);
                        if num_inner_codes == 1 {
                            assert_eq!(num_inner_codes, 1);
                            let line_stipple_id = self.next_code(&mut code_id)? as usize;
                            info!("+line stipple ref: {}", line_stipple_id);
                            let mut new_state = (*stack.last().unwrap()).clone();
                            new_state.mat = Matrix4x4::identity();
                            new_state.line_stipple_id = Some(line_stipple_id);
                            stack.push(new_state);
                        } else {
                            info!("-line stipple");
                            stack.pop();
                            assert_eq!(0, num_inner_codes);
                        }
                    }
                    val if val == MarkupEntityCodes::Font as u32 => {
                        assert_eq!(num_doubles, 0);
                        assert_eq!(num_inner_codes, 1);
                        let font_id = self.next_code(&mut code_id)?;
                        info!("font ref: {}", font_id);
                    }
                    val if val == MarkupEntityCodes::Text as u32 => {
                        assert_eq!(num_doubles, 2);
                        assert_eq!(num_inner_codes, 1);
                        let w = self.next_double(&mut double_id)?;
                        let h = self.next_double(&mut double_id)?;
                        let text_id = self.next_code(&mut code_id)?;
                        info!("text ref: {} {}x{}", text_id, w, h);
                    }
                    val if val == MarkupEntityCodes::Point as u32 => {
                        info!("point {} {}", num_inner_codes, num_doubles);
                        assert_eq!(num_inner_codes, 0);
                        let num_points = num_doubles / 3;
                        assert_eq!(num_doubles, num_points * 3);
                        let mut points = Vec::new();
                        for _j in 0..num_points {
                            let pt = self.next_point(&mut double_id)?;
                            points.push(pt);
                        }
                        debug!("{:?}", points);
                    }
                    val if val == MarkupEntityCodes::Polygon as u32 => {
                        info!("polygon {} {}", num_inner_codes, num_doubles);
                        assert_eq!(num_inner_codes, 0);
                        let num_points = num_doubles / 3;
                        assert_eq!(num_doubles, num_points * 3);
                        let mut points = Vec::new();
                        for _j in 0..num_points {
                            let pt = self.next_point(&mut double_id)?;
                            points.push(pt);
                        }
                        debug!("{:?}", points);
                    }
                    val if val == MarkupEntityCodes::Line_width as u32 => {
                        assert_eq!(num_inner_codes, 0);
                        if num_doubles == 1 {
                            let w = self.next_double(&mut double_id)?;
                            info!("+line_width: {}", w);
                            let mut new_state = (*stack.last().unwrap()).clone();
                            new_state.mat = Matrix4x4::identity();
                            new_state.line_width = Some(w);
                            stack.push(new_state);
                        } else {
                            stack.pop();
                            info!("-line_width");
                            assert_eq!(0, num_doubles);
                        }
                    }
                    _u => {
                        return Err(std::io::Error::other(format!(
                            "TODO: unimplemented tess markup: {}",
                            _u
                        )));
                    }
                }
            } else {
                // If none of these masks is set, the entity is a polyline
                info!("polyline {} {}", num_inner_codes, num_doubles);
                assert_eq!(0, num_inner_codes);
                let num_points = num_doubles / 3;
                assert_eq!(num_doubles, num_points * 3);
                let mut points = Vec::<Vec3>::new();
                for _j in 0..num_points {
                    let pt = self.next_point(&mut double_id)?;
                    points.push(pt.into());
                }
                debug!("{:?}", points);
                prims.push(RenderingPrimitive::LineStrip(RenPrimLineStrip {
                    points,
                    line_width: 1.0, //stack.last().unwrap().line_width.unwrap(),
                    rgb: Color::Ref(current_color_id),
                    transform: Self::get_current_transform(&stack),
                }));
            }
        }
        assert_eq!(self.code_numbers.len(), code_id);
        assert_eq!(self.tessellation_coordinates.coordinates.len(), double_id);
        Ok(prims)
    }
    fn get_current_transform(stack: &[MarkupGraphicsState]) -> Matrix4x4 {
        if stack.is_empty() {
            return Matrix4x4::identity();
        }
        let mut mat = Matrix4x4::identity();
        for s in stack.iter() {
            mat = Matrix4x4::mult(&mat, &s.mat);
        }
        mat
    }
}

#[derive(Debug, Copy, Clone)]
pub struct BBox {
    pub min: crate::vec3::Vec3,
    pub max: crate::vec3::Vec3,
}
impl Default for BBox {
    fn default() -> Self {
        Self {
            min: [-1.0, -1.0, -1.0].into(),
            max: [1.0, 1.0, 1.0].into(),
        }
    }
}
impl BBox {
    pub fn is_empty(&self) -> bool {
        self.min[0] <= self.max[0] && self.min[1] <= self.max[1] && self.min[2] <= self.max[2]
    }
    pub fn add(&mut self, pt: crate::vec3::Vec3) {
        self.min = crate::vec3::Vec3::min(&self.min, &pt);
        self.max = crate::vec3::Vec3::max(&self.max, &pt);
    }
    pub fn union(&self, rhs: &Self) -> Self {
        let min = crate::vec3::Vec3::min(&self.min, &rhs.min);
        let max = crate::vec3::Vec3::max(&self.max, &rhs.max);
        Self { min, max }
    }
}
/// Axis-aligned bounding box
pub trait Aabb {
    fn compute(&self) -> BBox;
}

impl Aabb for crate::prc_gen::PRC_TYPE_TESS_3D {
    fn compute(&self) -> BBox {
        let mut aabb = BBox::default();
        for i in 0..self.tessellation_coordinates.coordinates.len() / 3 {
            let c = &self.tessellation_coordinates.coordinates;
            let pt = [c[i * 3].value, c[i * 3 + 1].value, c[i * 3 + 2].value].into();
            aabb.add(pt);
        }
        aabb
    }
}

impl Aabb for crate::prc_gen::PRC_TYPE_TESS_3D_Wire {
    fn compute(&self) -> BBox {
        let mut aabb = BBox::default();
        for i in 0..self.tessellation_coordinates.coordinates.len() / 3 {
            let c = &self.tessellation_coordinates.coordinates;
            let pt = [c[i * 3].value, c[i * 3 + 1].value, c[i * 3 + 2].value].into();
            aabb.add(pt);
        }
        aabb
    }
}

impl Aabb for crate::prc_gen::PRC_TYPE_TESS_Markup {
    fn compute(&self) -> BBox {
        BBox::default()
    }
}

impl Aabb for crate::prc_gen::PRC_TYPE_TOPO_BrepData {
    fn compute(&self) -> BBox {
        BBox::default()
    }
}

impl Aabb for crate::prc_gen::PRC_TYPE_TOPO_SingleWireBody {
    fn compute(&self) -> BBox {
        BBox::default()
    }
}

#[cfg(test)]
mod tests {
    use crate::builtin;
    use crate::builtin::{Boolean, Character, Double, Integer, UnsignedInteger, UserData};
    use crate::common::{ParsedPrc, PrcParsingContext};
    use crate::constants::{PrcType, TextureMappingType};
    use crate::prc_gen::*;
    use crate::test_common::*;
    use bitstream_io::{BitReader, BitWriter};
    use std::io::Cursor;

    use crate::function;
    use crate::prc_gen_test::BBox;
    use crate::prc_gen_test::Matrix4x4;

    const ENDIAN: bitstream_io::BigEndian = bitstream_io::BigEndian;

    #[test]
    fn matlab() {
        let a = Matrix4x4::identity();
        let b = Matrix4x4::identity();
        let c = Matrix4x4::mult(&a, &b);
        assert_eq!(Matrix4x4::identity(), c);
    }

    #[test]
    fn io_globals() {
        let mut ctx: PrcParsingContext = Default::default();
        let mut bytes: Vec<u8> = vec![];
        let reference: PRC_TYPE_ASM_FileStructureGlobals = Default::default();
        assert_eq!(
            reference.id.value,
            PrcType::PRC_TYPE_ASM_FileStructureGlobals as u32
        );
        {
            let mut w = BitWriter::endian(Cursor::new(&mut bytes), ENDIAN);
            let _ = reference.to_writer(&mut w, &mut ctx);
            fill_partial_byte_at_end(&mut w, false).expect("failed to fill partial byte at end");
        }
        assert_eq!(bytes.len(), 5usize);

        let mut r = BitReader::endian(Cursor::new(&bytes), ENDIAN);
        let recovered = PRC_TYPE_ASM_FileStructureGlobals::from_reader(&mut r, &mut ctx).unwrap();
        assert_eq!(reference, recovered);
    }

    #[test]
    fn io_globals_all() {
        let mut ctx: PrcParsingContext = Default::default();
        let mut bytes: Vec<u8> = vec![];
        let mut reference: PRC_TYPE_ASM_FileStructureGlobals = Default::default();
        assert_eq!(
            reference.id.value,
            PrcType::PRC_TYPE_ASM_FileStructureGlobals as u32
        );
        reference.base.entity_name.name = Some(crate::builtin::String {
            value: "bla-bla".to_owned(),
        });
        reference.file_count.value = 1;
        reference.unique_ids.push(Default::default());
        reference.global_data.serialize_help.font_keys_count.value = 1;
        reference
            .global_data
            .serialize_help
            .font_keys_of_font
            .push(Default::default());
        reference.global_data.serialize_help.font_keys_of_font[0]
            .key_count
            .value = 1;
        reference.global_data.serialize_help.font_keys_of_font[0]
            .font_key_list
            .push(Default::default());
        reference.global_data.color_count.value = 1;
        reference.global_data.colors.push(Default::default());
        reference.global_data.picture_count.value = 1;
        reference.global_data.pictures.push(Default::default());
        reference.global_data.texture_count.value = 1;
        reference.global_data.textures.push(Default::default());
        reference.global_data.textures[0].texture_dimension.value = 2;
        reference.global_data.textures[0].texture_mapping_type.value =
            TextureMappingType::Operator as i32;
        reference.global_data.textures[0].texture_mapping_operator = Some(Integer { value: 1 });
        reference.global_data.textures[0].has_transformation = Some(Boolean { value: true });
        reference.global_data.textures[0].transformation = Some(Default::default());
        reference.global_data.textures[0]
            .number_of_texture_mapping_attributes_intensities
            .value = 1;
        reference.global_data.textures[0].texture_mapping_attributes_intensities =
            Some(vec![Double { value: 1.0 }]);
        reference.global_data.textures[0]
            .number_of_texture_mapping_attributes_components
            .value = 1;
        reference.global_data.textures[0].texture_mapping_attributes_components =
            Some(vec![Character { value: 127 }]);
        reference.global_data.textures[0].texture_wrapping_mode_t = Some(Integer { value: 1 });
        reference.global_data.textures[0]
            .has_texture_transformation
            .value = true;
        reference.global_data.textures[0].texture_transformation = Some(Default::default());
        reference.global_data.textures[0]
            .texture_transformation
            .as_mut()
            .unwrap()
            .transform_2d
            .value = true;
        reference.global_data.textures[0]
            .texture_transformation
            .as_mut()
            .unwrap()
            .transform = Some(Default::default());
        reference.global_data.material_count.value = 2;
        reference.global_data.materials.push(Default::default());
        reference.global_data.materials[0].id_concrete = Material_idConcrete::m(Default::default());
        reference.global_data.materials.push(Default::default());
        reference.global_data.materials[1].id_concrete =
            Material_idConcrete::ta(Default::default());
        reference.global_data.line_pattern_count.value = 1;
        reference.global_data.line_patterns.push(Default::default());
        reference.global_data.line_patterns[0]
            .number_of_elements
            .value = 1;
        reference.global_data.line_patterns[0]
            .length
            .push(Default::default());
        reference.global_data.style_count.value = 1;
        reference.global_data.styles.push(Default::default());
        reference.global_data.fill_count.value = 4;
        reference.global_data.fills.push(Default::default());
        reference.global_data.fills[0].data_concrete =
            PRC_TYPE_GRAPH_FillPattern_dataConcrete::dp(Default::default());
        reference.global_data.fills.push(Default::default());
        reference.global_data.fills[1].data_concrete =
            PRC_TYPE_GRAPH_FillPattern_dataConcrete::hp(Default::default());
        if let PRC_TYPE_GRAPH_FillPattern_dataConcrete::hp(hp) =
            &mut reference.global_data.fills[1].data_concrete
        {
            hp.number_of_hatching_lines.value = 1;
            hp.hatch.push(Default::default());
        }
        reference.global_data.fills.push(Default::default());
        reference.global_data.fills[2].data_concrete =
            PRC_TYPE_GRAPH_FillPattern_dataConcrete::sp(Default::default());
        reference.global_data.fills.push(Default::default());
        reference.global_data.fills[3].data_concrete =
            PRC_TYPE_GRAPH_FillPattern_dataConcrete::vpp(Default::default());
        if let PRC_TYPE_GRAPH_FillPattern_dataConcrete::vpp(vpp) =
            &mut reference.global_data.fills[3].data_concrete
        {
            vpp.markup
                .tessellation_coordinates
                .number_of_coordinates
                .value = 3;
            vpp.markup
                .tessellation_coordinates
                .coordinates
                .push(Double { value: 1.0 });
            vpp.markup
                .tessellation_coordinates
                .coordinates
                .push(Double { value: 2.0 });
            vpp.markup
                .tessellation_coordinates
                .coordinates
                .push(Double { value: 3.0 });
            vpp.markup.number_of_codes.value = 2;
            vpp.markup.code_numbers.push(UnsignedInteger { value: 0 });
            vpp.markup.code_numbers.push(UnsignedInteger { value: 3 });
            vpp.markup.number_of_text_strings.value = 1;
            vpp.markup.text_strings.push(crate::builtin::String {
                value: "vpp markup".to_owned(),
            });
            vpp.markup.tessellation_label.value = "label".to_string();
        }
        reference.global_data.ref_coord_count.value = 2;
        reference.global_data.ref_coords.push(Default::default());
        reference.global_data.ref_coords[0]
            .item_content
            .base
            .base
            .base
            .entity_name
            .same_name
            .value = false;
        reference.global_data.ref_coords[0]
            .item_content
            .base
            .base
            .base
            .entity_name
            .name = Some(builtin::String::from("bla"));
        reference.global_data.ref_coords[0]
            .item_content
            .base
            .base
            .base
            .attribute_data
            .attribute_count
            .value = 1;
        reference.global_data.ref_coords[0]
            .item_content
            .base
            .base
            .base
            .attribute_data
            .attributes
            .push(Default::default());
        reference.global_data.ref_coords[0]
            .item_content
            .base
            .base
            .base
            .attribute_data
            .attributes[0]
            .attribute_title
            .flag
            .value = false;
        reference.global_data.ref_coords[0]
            .item_content
            .base
            .base
            .base
            .attribute_data
            .attributes[0]
            .attribute_title
            .string_title = Some(builtin::String {
            value: "string".to_owned(),
        });
        reference.global_data.ref_coords[0]
            .item_content
            .base
            .base
            .base
            .attribute_data
            .attributes[0]
            .number_of_attributes
            .value = 1;
        reference.global_data.ref_coords[0]
            .item_content
            .base
            .base
            .base
            .attribute_data
            .attributes[0]
            .attributes
            .push(Default::default());
        reference.global_data.ref_coords[0]
            .item_content
            .base
            .base
            .base
            .attribute_data
            .attributes[0]
            .attributes[0]
            .title
            .flag
            .value = true;
        reference.global_data.ref_coords[0]
            .item_content
            .base
            .base
            .base
            .attribute_data
            .attributes[0]
            .attributes[0]
            .title
            .integer_title = Some(UnsignedInteger::from(500u32));
        reference.global_data.ref_coords[0]
            .item_content
            .base
            .base
            .base
            .attribute_data
            .attributes[0]
            .attributes[0]
            .title
            .string_title = None;
        reference.global_data.ref_coords[0]
            .item_content
            .base
            .base
            .base
            .attribute_data
            .attributes[0]
            .attributes[0]
            .type_
            .value = 2;
        reference.global_data.ref_coords[0]
            .item_content
            .base
            .base
            .base
            .attribute_data
            .attributes[0]
            .attributes[0]
            .valued = Some(Double::from(6.78));
        reference.global_data.ref_coords[0].transform_concrete =
            crate::prc_gen::PRC_TYPE_RI_CoordinateSystem_transformConcrete::ct(Default::default());
        reference.global_data.ref_coords[0]
            .user_data
            .data
            .push(true);
        reference.global_data.ref_coords.push(Default::default());
        reference.global_data.ref_coords[1].transform_concrete =
            crate::prc_gen::PRC_TYPE_RI_CoordinateSystem_transformConcrete::gt(Default::default());
        reference.global_data.ref_coords[1]
            .user_data
            .data
            .push(true);
        reference.user_data.data.push(true);
        reference.user_data.data.push(true);
        reference.user_data.data.push(false);
        println!("{:#?}", reference);
        println!("{}", serde_json::to_string_pretty(&reference).unwrap());
        {
            let mut w = BitWriter::endian(Cursor::new(&mut bytes), ENDIAN);
            let _ = reference.to_writer(&mut w, &mut ctx);
            fill_partial_byte_at_end(&mut w, false).expect("failed to fill partial byte at end");
        }
        assert_eq!(bytes.len(), 165usize);

        let mut r = BitReader::endian(Cursor::new(&bytes), ENDIAN);
        let recovered = PRC_TYPE_ASM_FileStructureGlobals::from_reader(&mut r, &mut ctx).unwrap();
        assert_eq!(reference, recovered);
    }

    #[allow(unused)]
    fn gen_tree_all() -> PRC_TYPE_ASM_FileStructureTree {
        //let mut ctx: PrcParsingContext = Default::default();
        //let mut bytes: Vec<u8> = vec![];
        let mut reference: PRC_TYPE_ASM_FileStructureTree = Default::default();
        assert_eq!(
            reference.id.value,
            PrcType::PRC_TYPE_ASM_FileStructureTree as u32
        );
        //reference.base = crate::prc_gen::ContentPRCBase::dummy();
        reference.user_data = UserData {
            data: vec![true, false, false],
        };
        reference
    }

    #[test]
    fn io_tree() {
        let mut ctx: PrcParsingContext = Default::default();
        let mut bytes: Vec<u8> = vec![];
        let reference = gen_tree_all();
        assert_eq!(
            reference.id.value,
            PrcType::PRC_TYPE_ASM_FileStructureTree as u32
        );
        assert_eq!(
            reference.internal_data.id.value,
            PrcType::PRC_TYPE_ASM_FileStructure as u32
        );
        {
            let mut w = BitWriter::endian(Cursor::new(&mut bytes), ENDIAN);
            let _ = reference.to_writer(&mut w, &mut ctx);
            fill_partial_byte_at_end(&mut w, false).expect("failed to fill partial byte at end");
        }
        assert_eq!(bytes.len(), 8usize);

        let mut ctx: PrcParsingContext = Default::default();
        let mut r = BitReader::endian(Cursor::new(&bytes), ENDIAN);
        let recovered = PRC_TYPE_ASM_FileStructureTree::from_reader(&mut r, &mut ctx).unwrap();
        assert_eq!(reference, recovered);
    }

    #[test]
    fn io_tess() {
        let mut ctx: PrcParsingContext = Default::default();
        let mut bytes: Vec<u8> = vec![];
        let reference: PRC_TYPE_ASM_FileStructureTessellation = Default::default();
        assert_eq!(
            reference.id.value,
            PrcType::PRC_TYPE_ASM_FileStructureTessellation as u32
        );
        {
            let mut w = BitWriter::endian(Cursor::new(&mut bytes), ENDIAN);
            let _ = reference.to_writer(&mut w, &mut ctx);
            fill_partial_byte_at_end(&mut w, false).expect("failed to fill partial byte at end");
        }
        assert_eq!(bytes.len(), 3usize);

        let mut ctx: PrcParsingContext = Default::default();
        let mut r = BitReader::endian(Cursor::new(&bytes), ENDIAN);
        let recovered =
            PRC_TYPE_ASM_FileStructureTessellation::from_reader(&mut r, &mut ctx).unwrap();
        assert_eq!(reference, recovered);
    }

    #[test]
    fn io_geom() {
        let mut ctx: PrcParsingContext = Default::default();
        let mut bytes: Vec<u8> = vec![];
        let reference: PRC_TYPE_ASM_FileStructureGeometry = Default::default();
        assert_eq!(
            reference.id.value,
            PrcType::PRC_TYPE_ASM_FileStructureGeometry as u32
        );
        {
            let mut w = BitWriter::endian(Cursor::new(&mut bytes), ENDIAN);
            let _ = reference.to_writer(&mut w, &mut ctx);
            fill_partial_byte_at_end(&mut w, false).expect("failed to fill partial byte at end");
        }
        assert_eq!(bytes.len(), 3usize);

        let mut ctx: PrcParsingContext = Default::default();
        let mut r = BitReader::endian(Cursor::new(&bytes), ENDIAN);
        let recovered = PRC_TYPE_ASM_FileStructureGeometry::from_reader(&mut r, &mut ctx).unwrap();
        assert_eq!(reference, recovered);
    }

    #[test]
    fn io_extgeom() {
        let mut ctx: PrcParsingContext = Default::default();
        let mut bytes: Vec<u8> = vec![];
        let reference: PRC_TYPE_ASM_FileStructureExtraGeometry = Default::default();
        assert_eq!(
            reference.id.value,
            PrcType::PRC_TYPE_ASM_FileStructureExtraGeometry as u32
        );
        {
            let mut w = BitWriter::endian(Cursor::new(&mut bytes), ENDIAN);
            let _ = reference.to_writer(&mut w, &mut ctx);
            fill_partial_byte_at_end(&mut w, false).expect("failed to fill partial byte at end");
        }
        assert_eq!(bytes.len(), 3usize);

        let mut ctx: PrcParsingContext = Default::default();
        let mut r = BitReader::endian(Cursor::new(&bytes), ENDIAN);
        let recovered =
            PRC_TYPE_ASM_FileStructureExtraGeometry::from_reader(&mut r, &mut ctx).unwrap();
        assert_eq!(reference, recovered);
    }

    #[test]
    fn io_mf() {
        let mut ctx: PrcParsingContext = Default::default();
        let mut bytes: Vec<u8> = vec![];
        let mut reference: PRC_TYPE_ASM_ModelFile = Default::default();
        assert_eq!(reference.id.value, PrcType::PRC_TYPE_ASM_ModelFile as u32);
        reference.units_from_cad_file.value = true;
        reference.units_in_mm.value = 0.01;
        reference
            .product_occurrences
            .push(ProductOccurrenceReference {
                unique_id: UniqueId {
                    unique_id0: builtin::UnsignedInteger { value: 0 },
                    unique_id1: builtin::UnsignedInteger { value: 1 },
                    unique_id2: builtin::UnsignedInteger { value: 2 },
                    unique_id3: builtin::UnsignedInteger { value: 3 },
                },
                root_index: UnsignedInteger { value: 9 },
                product_occurrence_is_active: Boolean { value: true },
            });
        reference.number_of_root_product_occurrences.value =
            reference.product_occurrences.len() as u32;
        {
            let mut w = BitWriter::endian(Cursor::new(&mut bytes), ENDIAN);
            let _ = reference.to_writer(&mut w, &mut ctx);
            fill_partial_byte_at_end(&mut w, false).expect("failed to fill partial byte at end");
        }
        assert_eq!(bytes.len(), 18usize);

        let mut ctx: PrcParsingContext = Default::default();
        let mut r = BitReader::endian(Cursor::new(&bytes), ENDIAN);
        let recovered = PRC_TYPE_ASM_ModelFile::from_reader(&mut r, &mut ctx).unwrap();
        assert_eq!(reference, recovered);
    }

    #[test]
    fn io_round_trip_prc_json() {
        let path = std::env::current_dir().unwrap();
        println!(
            "[{}] The current directory is {}",
            function!(),
            path.display()
        );
        let bytes_external =
            std::fs::read(std::string::String::from("testdata/yellowtri2.json")).unwrap();
        //#[cfg(not(target_os = "windows"))]
        //assert_eq!(bytes_external.len(), 28147usize);

        let mut parsed_prc: ParsedPrc = serde_json::from_slice(bytes_external.as_slice()).unwrap();
        assert_eq!(
            parsed_prc.json_schema_version,
            crate::LIBPRC_JSON_SCHEMA_VERSION
        );
        assert_eq!(parsed_prc.verread, 7094);
        assert_eq!(parsed_prc.fsi.len(), 1);
        assert_eq!(parsed_prc.uncompr_files.len(), 0);

        parsed_prc.verread = 7095;
        let ser = serde_json::to_string(&parsed_prc).unwrap();
        let bytes = ser.as_bytes();
        //#[cfg(not(target_os = "windows"))]
        //assert_eq!(bytes.len(), 11946usize);
        //#[cfg(not(target_os = "windows"))]
        //assert_eq!(bytes_external, bytes);
        let json: serde_json::Value = serde_json::from_slice(bytes).unwrap();
        let first_name = json.get("verread").unwrap();
        assert_eq!(first_name.as_i64().unwrap(), 7095);

        let parsed_prc2: ParsedPrc = serde_json::from_slice(bytes).unwrap();
        assert_eq!(parsed_prc, parsed_prc2);

        {
            let bytes_external3 = std::fs::read(std::string::String::from(
                "testdata/yellowtri2_with_uncompr_files.json",
            ))
            .unwrap();
            let parsed_prc3: ParsedPrc =
                serde_json::from_slice(bytes_external3.as_slice()).unwrap();

            let mut parsed_prc4 = parsed_prc2.clone();
            parsed_prc4.verread = 7094;
            parsed_prc4.uncompr_files.push(vec![1, 2, 3, 4, 255]);
            parsed_prc4.uncompr_files.push(vec![255, 128, 0, 1]);

            assert_eq!(parsed_prc3, parsed_prc4);
        }

        // TODO: roundtrip binary .prc
    }
    #[test]
    fn io_valid_default() {
        let n = crate::prc_gen::Name::default();
        assert!(!n.same_name.value);
        assert!(n.name.is_some());
    }
    #[test]
    fn io_generated_ctor_works() {
        let attr = crate::prc_gen::PRC_TYPE_MISC_Attribute::default();
        assert_eq!(
            attr.id.value,
            crate::constants::PrcType::PRC_TYPE_MISC_Attribute as u32
        );
    }

    #[test]
    fn io_all_prc_structs() {}

    #[test]
    fn aabb() {
        let aabb = BBox::default();
        assert!(aabb.is_empty());

        let a = BBox {
            min: [0.0, 0.0, 0.0].into(),
            max: [1.0, 1.0, 1.0].into(),
        };
        let b = BBox {
            min: [-3.0, -3.0, -3.0].into(),
            max: [-2.0, -2.0, -2.0].into(),
        };
        let u = a.union(&b);
        assert_eq!(u.min[0], -3.0);
        assert_eq!(u.min[1], -3.0);
        assert_eq!(u.min[2], -3.0);
        assert_eq!(u.max[0], 1.0);
        assert_eq!(u.max[1], 1.0);
        assert_eq!(u.max[2], 1.0);
    }
}
