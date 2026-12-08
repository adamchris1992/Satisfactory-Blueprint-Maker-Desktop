use std::path::Path;
use std::sync::OnceLock;

use crate::sbp_format::{BinaryWriter, BlueprintFile, PropertyTag, PropertyTypeNode};

#[derive(Clone)]
pub struct TemplateMeta {
    pub header_version: u32,
    pub save_version: u32,
    pub build_version: u32,
    pub extra_header_bytes: Vec<u8>,
    pub built_by: Vec<u8>,
    pub customization_data: Vec<u8>,
}

static TEMPLATE_CACHE: OnceLock<TemplateMeta> = OnceLock::new();

pub fn init_template_meta(machine_ref_dir: &Path) -> Result<&'static TemplateMeta, String> {
    if let Some(m) = TEMPLATE_CACHE.get() {
        return Ok(m);
    }
    let smelter_path = machine_ref_dir.join("Smelter_ref.sbp");
    let data = std::fs::read(&smelter_path)
        .map_err(|e| format!("Failed to read {}: {}", smelter_path.display(), e))?;
    let bp = BlueprintFile::from_bytes(&data)?;
    let mut built_by = Vec::new();
    let mut customization_data = Vec::new();
    if let Some(body0) = bp.bodies.first() {
        if let Some(p) = body0.get_prop("BuiltBy") {
            built_by = p.raw_value.clone();
        }
        if let Some(p) = body0.get_prop("mCustomizationData") {
            customization_data = p.raw_value.clone();
        }
    }
    let meta = TemplateMeta {
        header_version: bp.header_version,
        save_version: bp.save_version,
        build_version: bp.build_version,
        extra_header_bytes: bp.extra_header_bytes,
        built_by,
        customization_data,
    };
    let _ = TEMPLATE_CACHE.set(meta);
    Ok(TEMPLATE_CACHE.get().unwrap())
}

pub fn get_template_meta() -> Result<&'static TemplateMeta, String> {
    TEMPLATE_CACHE
        .get()
        .ok_or_else(|| "Template metadata not initialized".to_string())
}

pub fn make_object_prop(name: &str, level: &str, path: &str) -> PropertyTag {
    let mut w = BinaryWriter::new();
    w.fobj_ref(&(level.to_string(), path.to_string()));
    let raw = w.into_bytes();
    PropertyTag {
        name: name.to_string(),
        prop_type: PropertyTypeNode::new("ObjectProperty", vec![]),
        size: raw.len() as u32,
        flags: 0,
        raw_value: raw,
    }
}

pub fn make_float_prop(name: &str, value: f32) -> PropertyTag {
    let raw = value.to_le_bytes().to_vec();
    PropertyTag {
        name: name.to_string(),
        prop_type: PropertyTypeNode::new("FloatProperty", vec![]),
        size: raw.len() as u32,
        flags: 0,
        raw_value: raw,
    }
}

pub fn make_int_prop(name: &str, value: i32) -> PropertyTag {
    let raw = value.to_le_bytes().to_vec();
    PropertyTag {
        name: name.to_string(),
        prop_type: PropertyTypeNode::new("IntProperty", vec![]),
        size: raw.len() as u32,
        flags: 0,
        raw_value: raw,
    }
}

pub fn make_object_array_prop(name: &str, refs: &[(String, String)]) -> PropertyTag {
    let mut w = BinaryWriter::new();
    w.u32(refs.len() as u32);
    for r in refs {
        w.fobj_ref(r);
    }
    let raw = w.into_bytes();
    PropertyTag {
        name: name.to_string(),
        prop_type: PropertyTypeNode::new(
            "ArrayProperty",
            vec![PropertyTypeNode::new("ObjectProperty", vec![])],
        ),
        size: raw.len() as u32,
        flags: 0,
        raw_value: raw,
    }
}

pub fn make_built_by_prop() -> Result<PropertyTag, String> {
    let raw = get_template_meta()?.built_by.clone();
    Ok(PropertyTag {
        name: "BuiltBy".to_string(),
        prop_type: PropertyTypeNode::new(
            "StructProperty",
            vec![PropertyTypeNode::new(
                "PlayerInfoHandle",
                vec![PropertyTypeNode::new("/Script/FactoryGame", vec![])],
            )],
        ),
        size: raw.len() as u32,
        flags: 8,
        raw_value: raw,
    })
}

pub fn make_customization_prop() -> Result<PropertyTag, String> {
    let raw = get_template_meta()?.customization_data.clone();
    Ok(PropertyTag {
        name: "mCustomizationData".to_string(),
        prop_type: PropertyTypeNode::new(
            "StructProperty",
            vec![PropertyTypeNode::new(
                "FactoryCustomizationData",
                vec![PropertyTypeNode::new("/Script/FactoryGame", vec![])],
            )],
        ),
        size: raw.len() as u32,
        flags: 0,
        raw_value: raw,
    })
}

fn write_vector_prop(w: &mut BinaryWriter, name: &str, vec: [f64; 3], array_index: Option<u32>) {
    let mut raw = Vec::with_capacity(24);
    for v in vec {
        raw.extend_from_slice(&v.to_le_bytes());
    }
    let flags = 0x08 | if array_index.is_some() { 0x01 } else { 0x00 };
    let prop_type = PropertyTypeNode::new(
        "StructProperty",
        vec![PropertyTypeNode::new(
            "Vector",
            vec![PropertyTypeNode::new("/Script/CoreUObject", vec![])],
        )],
    );
    w.fstr(name);
    prop_type.write(w);
    w.u32(raw.len() as u32);
    w.u8(flags);
    if let Some(idx) = array_index {
        w.u32(idx);
    }
    w.write_bytes(&raw);
}

pub fn make_spline_data_prop(start_loc: [f64; 3], end_loc: [f64; 3]) -> PropertyTag {
    let tangent = [
        end_loc[0] - start_loc[0],
        end_loc[1] - start_loc[1],
        end_loc[2] - start_loc[2],
    ];
    let mut w = BinaryWriter::new();
    w.u32(2);
    for loc in [start_loc, end_loc] {
        write_vector_prop(&mut w, "Location", loc, None);
        write_vector_prop(&mut w, "ArriveTangent", tangent, None);
        write_vector_prop(&mut w, "LeaveTangent", tangent, None);
        w.fstr("None");
    }
    let raw = w.into_bytes();
    PropertyTag {
        name: "mSplineData".to_string(),
        prop_type: PropertyTypeNode::new(
            "ArrayProperty",
            vec![PropertyTypeNode::new(
                "StructProperty",
                vec![PropertyTypeNode::new(
                    "SplinePointData",
                    vec![PropertyTypeNode::new("/Script/Engine", vec![])],
                )],
            )],
        ),
        size: raw.len() as u32,
        flags: 0,
        raw_value: raw,
    }
}

pub fn make_wire_instances_prop(p1: [f64; 3], p2: [f64; 3]) -> (PropertyTag, f32) {
    let dx = p1[0] - p2[0];
    let dy = p1[1] - p2[1];
    let dz = p1[2] - p2[2];
    let length = (dx * dx + dy * dy + dz * dz).sqrt() as f32;

    let mut w = BinaryWriter::new();
    w.u32(1);
    write_vector_prop(&mut w, "Locations", p1, None);
    write_vector_prop(&mut w, "Locations", p2, Some(1));
    write_vector_prop(&mut w, "CachedRelativeLocations", [dx, dy, dz], None);
    write_vector_prop(&mut w, "CachedRelativeLocations", [0.0, 0.0, 0.0], Some(1));
    w.fstr("None");
    let raw = w.into_bytes();
    let tag = PropertyTag {
        name: "mWireInstances".to_string(),
        prop_type: PropertyTypeNode::new(
            "ArrayProperty",
            vec![PropertyTypeNode::new(
                "StructProperty",
                vec![PropertyTypeNode::new(
                    "WireInstance",
                    vec![PropertyTypeNode::new("/Script/FactoryGame", vec![])],
                )],
            )],
        ),
        size: raw.len() as u32,
        flags: 0,
        raw_value: raw,
    };
    (tag, length)
}
