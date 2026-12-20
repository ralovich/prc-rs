// -*- mode: rust; coding: utf-8-unix -*-
//
// SPDX-License-Identifier: MIT
//
// SPDX-FileCopyrightText: Copyright Kristóf Ralovich (C) 2025-2026. All rights reserved.
//

use crate::prc_gen_test::Matrix4x4;
use crate::vec3::Vec3;

#[derive(Clone, Default)]
pub enum Color {
    #[default]
    Invalid,
    Ref(usize),
    Rgb([f32; 3]),
    Rgba([f32; 4]),
}

#[derive(Clone, Default)]
pub struct RenPrimLineStrip {
    pub points: Vec<Vec3>,
    //pub indices
    pub rgb: Color,
    pub line_width: f64,
    pub transform: Matrix4x4,
}

#[derive(Clone, Default)]
#[allow(unused)]
pub struct RenPrimTriangles {
    pub points: Vec<Vec3>,
    //pub indices
    pub rgb: Vec3,
    pub line_width: f64,
    pub transform: Matrix4x4,
}

pub enum RenderingPrimitive {
    Invalid,
    LineStrip(RenPrimLineStrip),
    Triangles(RenPrimTriangles),
}
impl RenderingPrimitive {
    pub fn save_gltf(&self, _file_name: String) -> std::io::Result<()> {
        // https://github.khronos.org/glTF-Tutorials/gltfTutorial/gltfTutorial_003_MinimalGltfFile.html
        let _simple = r#"{
  "scene": 0,
  "scenes" : [
    {
      "nodes" : [ 0 ]
    }
  ],

  "nodes" : [
    {
      "mesh" : 0
    }
  ],

  "meshes" : [
    {
      "primitives" : [ {
        "attributes" : {
          "POSITION" : 1
        },
        "indices" : 0
      } ]
    }
  ],

  "buffers" : [
    {
      "uri" : "data:application/octet-stream;base64,AAABAAIAAAAAAAAAAAAAAAAAAAAAAIA/AAAAAAAAAAAAAAAAAACAPwAAAAA=",
      "byteLength" : 44
    }
  ],
  "bufferViews" : [
    {
      "buffer" : 0,
      "byteOffset" : 0,
      "byteLength" : 6,
      "target" : 34963
    },
    {
      "buffer" : 0,
      "byteOffset" : 8,
      "byteLength" : 36,
      "target" : 34962
    }
  ],
  "accessors" : [
    {
      "bufferView" : 0,
      "byteOffset" : 0,
      "componentType" : 5123,
      "count" : 3,
      "type" : "SCALAR",
      "max" : [ 2 ],
      "min" : [ 0 ]
    },
    {
      "bufferView" : 1,
      "byteOffset" : 0,
      "componentType" : 5126,
      "count" : 3,
      "type" : "VEC3",
      "max" : [ 1.0, 1.0, 0.0 ],
      "min" : [ 0.0, 0.0, 0.0 ]
    }
  ],

  "asset" : {
    "version" : "2.0"
  }
}

"#;
        Ok(())
    }
}
