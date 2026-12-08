use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::calculator::{compute_production_plan, ProductionPlan};
use crate::config_store::find_blueprints_root;
use crate::parse_docs::{Metadata, Recipe};
use crate::power_recipes::get_power_recipes;
use crate::sbp_format::{
    BinaryReader, BinaryWriter, BlueprintConfig, BlueprintFile, BlueprintObjectBody,
    BlueprintObjectHeader, PropertyTag, PropertyTypeNode,
};
use crate::sbp_props::{
    get_template_meta, make_built_by_prop, make_customization_prop, make_float_prop,
    make_object_prop, make_wire_instances_prop,
};
use crate::template_tiler::{
    rewrite_obj_props, shift_wire_instances, tile_from_template, POWER_LINE_PATH, POWER_LINE_RECIPE,
};
use crate::validator::{building_half_extents, validate_blueprint, ValidationResult};

pub fn foundation_template_file(style_key: &str) -> Option<&'static str> {
    match style_key {
        "ficsit" => Some("FICSIT_Foundation_ref.sbp"),
        "concrete" => Some("Concrete_Foundation_ref.sbp"),
        "grip_metal" => Some("Grip_Metal_Foundation_ref.sbp"),
        "coated_concrete" => Some("Coated_Concrete_Foundation_ref.sbp"),
        "asphalt" => Some("Asphalt_Foundation_ref.sbp"),
        _ => None,
    }
}

pub fn apply_foundation_layer(
    machine_ref_dir: &Path,
    mut bp: BlueprintFile,
    style_key: &str,
) -> Result<BlueprintFile, String> {
    let fname = foundation_template_file(style_key)
        .ok_or_else(|| format!("Unknown foundation style: {}", style_key))?;
    let tpl_bytes = std::fs::read(machine_ref_dir.join(fname))
        .map_err(|e| format!("Failed to read foundation template {}: {}", fname, e))?;
    let tpl = BlueprintFile::from_bytes(&tpl_bytes)?;
    let f_hdr_tpl = tpl.headers[0].clone();
    let f_body_tpl = tpl.bodies[0].clone();

    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;

    for (h, b) in bp.headers.iter_mut().zip(bp.bodies.iter_mut()) {
        if h.obj_type != 1 {
            continue;
        }
        h.translation[2] += 100.0;
        if h.type_path.contains("PowerLine") {
            if let Some(p) = b.get_prop_mut("mWireInstances") {
                shift_wire_instances(p, h.translation);
            }
        }
        let cls_name = h.type_path.rsplit('.').next().unwrap_or("");
        let [mut hx, mut hy, _] = building_half_extents(cls_name).unwrap_or([150.0, 150.0, 100.0]);
        if h.rotation[2].abs() > 0.5 && h.rotation[2].abs() < 0.9 && h.rotation[3].abs() > 0.5 {
            std::mem::swap(&mut hx, &mut hy);
        }
        let cx = h.translation[0];
        let mut cy = h.translation[1];
        if cls_name == "Build_HadronCollider_C" {
            cy -= 1200.0;
        }
        min_x = min_x.min(cx - hx);
        max_x = max_x.max(cx + hx);
        min_y = min_y.min(cy - hy);
        max_y = max_y.max(cy + hy);
    }

    let kx_min = (min_x / 800.0).floor() as i32;
    let kx_max = (max_x / 800.0).ceil() as i32;
    let ky_min = (min_y / 800.0).floor() as i32;
    let ky_max = (max_y / 800.0).ceil() as i32;

    let mut f_headers = Vec::new();
    let mut f_bodies = Vec::new();
    let mut idx = 0usize;
    for kx in kx_min..=kx_max {
        for ky in ky_min..=ky_max {
            idx += 1;
            let mut fh = f_hdr_tpl.clone();
            fh.instance_name = format!("{}__f{}", f_hdr_tpl.instance_name, idx);
            fh.translation = [kx as f32 * 800.0, ky as f32 * 800.0, 50.0];
            fh.scale = [1.0, 1.0, 1.0];
            f_headers.push(fh);
            f_bodies.push(f_body_tpl.clone());
        }
    }

    let mut actors_h = Vec::new();
    let mut actors_b = Vec::new();
    let mut comps_h = Vec::new();
    let mut comps_b = Vec::new();
    for (h, b) in bp.headers.into_iter().zip(bp.bodies.into_iter()) {
        if h.obj_type == 1 {
            actors_h.push(h);
            actors_b.push(b);
        } else {
            comps_h.push(h);
            comps_b.push(b);
        }
    }

    let mut headers = f_headers;
    headers.extend(actors_h);
    headers.extend(comps_h);
    let mut bodies = f_bodies;
    bodies.extend(actors_b);
    bodies.extend(comps_b);

    bp.headers = headers;
    bp.bodies = bodies;
    bp.dimensions = [
        (kx_max - kx_min + 1).max(1) as u32,
        (ky_max - ky_min + 1).max(1) as u32,
        bp.dimensions[2].max(1),
    ];
    Ok(bp)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GenerateParams {
    pub recipe_class: String,
    #[serde(default = "default_bp_name")]
    pub blueprint_name: String,
    #[serde(default = "default_mode")]
    pub mode: String,
    pub target_output_per_min: Option<f64>,
    pub machine_count: Option<usize>,
    #[serde(default = "default_clock")]
    pub clock_speed_pct: f64,
    #[serde(default)]
    pub reverse_inputs: bool,
    #[serde(default)]
    pub reverse_outputs: bool,
    #[serde(default)]
    pub linear_overclock: bool,
    pub max_belt_tier: Option<u32>,
    pub max_pipe_tier: Option<u32>,
    pub foundation_style: Option<String>,
    #[serde(default = "default_lanes")]
    pub lanes: usize,
}

fn default_bp_name() -> String {
    "Custom Blueprint".to_string()
}
fn default_mode() -> String {
    "target".to_string()
}
fn default_clock() -> f64 {
    100.0
}
fn default_lanes() -> usize {
    1
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GenerationOutput {
    pub blueprint_name: String,
    pub sbp_path: String,
    pub sbpcfg_path: String,
    pub dimensions: [u32; 3],
    pub object_count: usize,
    pub plan: ProductionPlan,
    pub validation: ValidationResult,
}

fn find_recipe(metadata: &Metadata, recipe_class: &str) -> Option<Recipe> {
    metadata
        .recipes
        .iter()
        .cloned()
        .chain(get_power_recipes())
        .find(|r| r.class_name == recipe_class || r.asset_path == recipe_class)
}

fn build_raw_level(
    machine_ref_dir: &Path,
    metadata: &Metadata,
    params: &GenerateParams,
) -> Result<(BlueprintFile, ProductionPlan, Recipe, ValidationResult), String> {
    let recipe = find_recipe(metadata, &params.recipe_class)
        .ok_or_else(|| format!("Unknown recipe: {}", params.recipe_class))?;
    let plan = compute_production_plan(
        &recipe,
        &metadata.conveyor_belts,
        if params.mode == "target" {
            params.target_output_per_min
        } else {
            None
        },
        if params.mode == "machines" {
            params.machine_count
        } else {
            None
        },
        params.clock_speed_pct,
        params.linear_overclock,
        params.max_belt_tier,
        params.max_pipe_tier,
    )?;

    let bp = tile_from_template(
        machine_ref_dir,
        &recipe,
        &plan,
        params.reverse_inputs,
        params.reverse_outputs,
        params.lanes,
    )?;

    let validation = validate_blueprint(&bp, &plan, metadata);
    if !validation.ok {
        return Err(format!(
            "{}: validation failed: {}",
            recipe.name,
            validation.errors.join("; ")
        ));
    }
    Ok((bp, plan, recipe, validation))
}

pub fn generate_blueprint(
    machine_ref_dir: &Path,
    output_dir: &Path,
    metadata: &Metadata,
    params: &GenerateParams,
) -> Result<GenerationOutput, String> {
    let (mut bp, plan, recipe, mut validation) = build_raw_level(machine_ref_dir, metadata, params)?;

    if let Some(ref style) = params.foundation_style {
        if !style.trim().is_empty() {
            bp = apply_foundation_layer(machine_ref_dir, bp, style)?;
            validation = validate_blueprint(&bp, &plan, metadata);
            if !validation.ok {
                return Err(format!(
                    "Blueprint validation failed: {}",
                    validation.errors.join("; ")
                ));
            }
        }
    }

    std::fs::create_dir_all(output_dir)
        .map_err(|e| format!("Failed to create output dir: {}", e))?;
    let safe_name = {
        let t = params.blueprint_name.trim();
        if t.is_empty() {
            "Custom Blueprint".to_string()
        } else {
            t.to_string()
        }
    };
    let sbp_path = output_dir.join(format!("{}.sbp", safe_name));
    let sbpcfg_path = output_dir.join(format!("{}.sbpcfg", safe_name));

    let cfg = BlueprintConfig {
        description: format!(
            "{} | {}x {} @ {:.1}% = {:.1}/min",
            recipe.name,
            plan.machine_count,
            recipe.building_name,
            plan.clock_speed_pct,
            plan.total_output_per_min
        ),
        ..BlueprintConfig::default()
    };

    std::fs::write(&sbp_path, bp.to_bytes()?)
        .map_err(|e| format!("Failed to write {}: {}", sbp_path.display(), e))?;
    std::fs::write(&sbpcfg_path, cfg.to_bytes())
        .map_err(|e| format!("Failed to write {}: {}", sbpcfg_path.display(), e))?;

    Ok(GenerationOutput {
        blueprint_name: safe_name,
        sbp_path: sbp_path.display().to_string(),
        sbpcfg_path: sbpcfg_path.display().to_string(),
        dimensions: bp.dimensions,
        object_count: bp.headers.len(),
        plan,
        validation,
    })
}

fn estimate_level_height(bp: &BlueprintFile) -> f32 {
    let mut max_h = 400.0f32;
    for h in &bp.headers {
        if h.obj_type != 1 {
            continue;
        }
        let cls_name = h.type_path.rsplit('.').next().unwrap_or("");
        let z = h.translation[2];
        let top = if let Some([_, _, hz]) = building_half_extents(cls_name) {
            z + 2.0 * hz
        } else if cls_name.contains("PowerPole") {
            z + 700.0
        } else {
            z + 200.0
        };
        if top > max_h {
            max_h = top;
        }
    }
    max_h
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LevelSummary {
    pub level: usize,
    pub foundation_layer: i32,
    pub floor_z_m: f32,
    pub recipe: String,
    pub machines: usize,
    pub clock_pct: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MultiLevelOutput {
    pub blueprint_name: String,
    pub sbp_path: String,
    pub sbpcfg_path: String,
    pub dimensions: [u32; 3],
    pub object_count: usize,
    pub levels: Vec<LevelSummary>,
}

pub fn generate_multi_level_blueprint(
    machine_ref_dir: &Path,
    output_dir: &Path,
    metadata: &Metadata,
    levels: &[GenerateParams],
    blueprint_name: &str,
    foundation_style: &str,
) -> Result<MultiLevelOutput, String> {
    if levels.is_empty() {
        return Err("Multi-level queue is empty.".to_string());
    }
    let style = if foundation_template_file(foundation_style).is_some() {
        foundation_style
    } else {
        "ficsit"
    };
    let fname = foundation_template_file(style).unwrap();
    let f_tpl = BlueprintFile::from_bytes(
        &std::fs::read(machine_ref_dir.join(fname))
            .map_err(|e| format!("Failed to read {}: {}", fname, e))?,
    )?;
    let f_hdr_tpl = f_tpl.headers[0].clone();
    let f_body_tpl = f_tpl.bodies[0].clone();

    let mut built_levels = Vec::with_capacity(levels.len());
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;

    for lv in levels {
        let (bp_lv, plan_lv, recipe_lv, _) = build_raw_level(machine_ref_dir, metadata, lv)?;
        for h in &bp_lv.headers {
            if h.obj_type != 1 {
                continue;
            }
            let cls_name = h.type_path.rsplit('.').next().unwrap_or("");
            let [mut hx, mut hy, _] =
                building_half_extents(cls_name).unwrap_or([150.0, 150.0, 100.0]);
            if h.rotation[2].abs() > 0.5 && h.rotation[2].abs() < 0.9 && h.rotation[3].abs() > 0.5 {
                std::mem::swap(&mut hx, &mut hy);
            }
            let cx = h.translation[0];
            let mut cy = h.translation[1];
            if cls_name == "Build_HadronCollider_C" {
                cy -= 1200.0;
            }
            min_x = min_x.min(cx - hx);
            max_x = max_x.max(cx + hx);
            min_y = min_y.min(cy - hy);
            max_y = max_y.max(cy + hy);
        }
        built_levels.push((bp_lv, plan_lv, recipe_lv));
    }

    let kx_min = (min_x / 800.0).floor() as i32;
    let kx_max = (max_x / 800.0).ceil() as i32;
    let ky_min = (min_y / 800.0).floor() as i32;
    let ky_max = (max_y / 800.0).ceil() as i32;

    let mut all_actors_h: Vec<BlueprintObjectHeader> = Vec::new();
    let mut all_actors_b: Vec<BlueprintObjectBody> = Vec::new();
    let mut all_comps_h: Vec<BlueprintObjectHeader> = Vec::new();
    let mut all_comps_b: Vec<BlueprintObjectBody> = Vec::new();
    let mut comp_idx_by_inst: HashMap<String, usize> = HashMap::new();
    let mut level_poles: Vec<(String, [f32; 3])> = Vec::new();
    let mut used_recipes: HashSet<String> = HashSet::new();
    let mut level_summaries: Vec<LevelSummary> = Vec::new();

    let mut current_layer = 1i32;
    let mut f_counter = 0usize;
    let mut max_tower_z = 100.0f32;

    for (lv_idx, (bp_lv, plan_lv, recipe_lv)) in built_levels.into_iter().enumerate() {
        let floor_z = current_layer as f32 * 100.0;
        let found_center_z = (current_layer - 1) as f32 * 100.0 + 50.0;
        let lv_height = estimate_level_height(&bp_lv);

        for kx in kx_min..=kx_max {
            for ky in ky_min..=ky_max {
                f_counter += 1;
                let mut fh = f_hdr_tpl.clone();
                fh.instance_name = format!("{}__mlf{}", f_hdr_tpl.instance_name, f_counter);
                fh.translation = [kx as f32 * 800.0, ky as f32 * 800.0, found_center_z];
                fh.scale = [1.0, 1.0, 1.0];
                all_actors_h.push(fh);
                all_actors_b.push(f_body_tpl.clone());
            }
        }

        let prefix = format!("Lv{}_", lv_idx + 1);
        let mut inst_map: HashMap<String, String> = HashMap::new();
        for h in &bp_lv.headers {
            if let Some((lvl_part, name_part)) = h.instance_name.split_once('.') {
                inst_map.insert(h.instance_name.clone(), format!("{}.{}{}", lvl_part, prefix, name_part));
            }
        }
        if !recipe_lv.is_power {
            used_recipes.insert(recipe_lv.asset_path.clone());
        }

        let mut first_pole: Option<(String, [f32; 3])> = None;
        for (h, b) in bp_lv.headers.into_iter().zip(bp_lv.bodies.into_iter()) {
            let mut nh = h.clone();
            let mut nb = b.clone();
            nh.instance_name = inst_map.get(&h.instance_name).cloned().unwrap_or(h.instance_name.clone());
            if h.obj_type == 1 {
                nh.translation[2] += floor_z;
                for (_, rf) in &mut nb.component_refs {
                    if let Some(m) = inst_map.get(rf) {
                        *rf = m.clone();
                    }
                }
                rewrite_obj_props(&mut nb.properties, &inst_map);
                if h.type_path.contains("PowerLine") {
                    if let Some(p) = nb.get_prop_mut("mWireInstances") {
                        shift_wire_instances(p, nh.translation);
                    }
                    if nb.trailing_bytes.len() >= 12 {
                        let mut tr = BinaryReader::new(&nb.trailing_bytes);
                        if let (Ok(z), Ok((l1, r1)), Ok((l2, r2))) =
                            (tr.u32(), tr.fobj_ref(), tr.fobj_ref())
                        {
                            let mut tw = BinaryWriter::new();
                            tw.u32(z);
                            tw.fobj_ref(&(l1, inst_map.get(&r1).cloned().unwrap_or(r1)));
                            tw.fobj_ref(&(l2, inst_map.get(&r2).cloned().unwrap_or(r2)));
                            nb.trailing_bytes = tw.into_bytes();
                        }
                    }
                }
                if first_pole.is_none() && h.type_path.contains("PowerPole") {
                    first_pole = Some((
                        format!("{}.PowerConnection", nh.instance_name),
                        [nh.translation[0], nh.translation[1], nh.translation[2] + 700.0],
                    ));
                }
                all_actors_h.push(nh);
                all_actors_b.push(nb);
            } else {
                if let Some((lvl, rf)) = nb.parent_ref.take() {
                    nb.parent_ref = Some((lvl, inst_map.get(&rf).cloned().unwrap_or(rf)));
                }
                rewrite_obj_props(&mut nb.properties, &inst_map);
                let ci = all_comps_h.len();
                comp_idx_by_inst.insert(nh.instance_name.clone(), ci);
                all_comps_h.push(nh);
                all_comps_b.push(nb);
            }
        }

        if let Some(fp) = first_pole {
            level_poles.push(fp);
        }

        let level_top_z = floor_z + lv_height;
        if level_top_z > max_tower_z {
            max_tower_z = level_top_z;
        }
        level_summaries.push(LevelSummary {
            level: lv_idx + 1,
            foundation_layer: current_layer,
            floor_z_m: floor_z / 100.0,
            recipe: recipe_lv.name,
            machines: plan_lv.machine_count,
            clock_pct: plan_lv.clock_speed_pct,
        });

        let mut next_layer = current_layer + 4;
        while ((next_layer - 1) as f32) * 100.0 < level_top_z - 1e-3 {
            next_layer += 4;
        }
        current_layer = next_layer;
    }

    for i in 0..level_poles.len().saturating_sub(1) {
        let (comp_a, pos_a) = &level_poles[i];
        let (comp_b, pos_b) = &level_poles[i + 1];
        let inst = format!("Persistent_Level:PersistentLevel.Build_PowerLine_C_ml_{}", i);
        for target_comp in [comp_a, comp_b] {
            if let Some(&ti) = comp_idx_by_inst.get(target_comp.as_str()) {
                let mut refs: Vec<(String, String)> = Vec::new();
                if let Some(mw) = all_comps_b[ti].get_prop("mWires") {
                    let mut rr = BinaryReader::new(&mw.raw_value);
                    if let Ok(cnt) = rr.u32() {
                        for _ in 0..cnt {
                            if let Ok(rf) = rr.fobj_ref() {
                                refs.push(rf);
                            }
                        }
                    }
                }
                refs.push(("Persistent_Level".to_string(), inst.clone()));
                let mut ww = BinaryWriter::new();
                ww.u32(refs.len() as u32);
                for rf in &refs {
                    ww.fobj_ref(rf);
                }
                let raw = ww.into_bytes();
                let tag = PropertyTag {
                    name: "mWires".to_string(),
                    prop_type: PropertyTypeNode::new(
                        "ArrayProperty",
                        vec![PropertyTypeNode::new("ObjectProperty", vec![])],
                    ),
                    size: raw.len() as u32,
                    flags: 0,
                    raw_value: raw,
                };
                if let Some(existing) = all_comps_b[ti].get_prop_mut("mWires") {
                    *existing = tag;
                } else {
                    all_comps_b[ti].properties.push(tag);
                }
            }
        }
        let (wire_prop, length) = make_wire_instances_prop(
            [pos_a[0] as f64, pos_a[1] as f64, pos_a[2] as f64],
            [pos_b[0] as f64, pos_b[1] as f64, pos_b[2] as f64],
        );
        let mut tw = BinaryWriter::new();
        tw.u32(0);
        tw.fobj_ref(&("Persistent_Level".to_string(), comp_a.clone()));
        tw.fobj_ref(&("Persistent_Level".to_string(), comp_b.clone()));

        all_actors_h.push(BlueprintObjectHeader {
            obj_type: 1,
            type_path: POWER_LINE_PATH.to_string(),
            root_object: "Persistent_Level".to_string(),
            instance_name: inst,
            flags: 8,
            need_transform: 1,
            rotation: [0.0, 0.0, 0.0, 1.0],
            translation: *pos_b,
            scale: [1.0, 1.0, 1.0],
            was_placed_in_level: 0,
            outer_path_name: String::new(),
        });
        all_actors_b.push(BlueprintObjectBody {
            obj_type: 1,
            parent_ref: Some((
                "Persistent_Level".to_string(),
                "Persistent_Level:PersistentLevel.BuildableSubsystem".to_string(),
            )),
            component_refs: Vec::new(),
            leading_byte: 0,
            properties: vec![
                wire_prop,
                make_float_prop("mCachedLength", (length * 10000.0).round() / 10000.0),
                make_built_by_prop()?,
                make_customization_prop()?,
                make_object_prop("mBuiltWithRecipe", "", POWER_LINE_RECIPE),
            ],
            trailing_bytes: tw.into_bytes(),
            raw_fallback: None,
        });
    }

    let tm = get_template_meta()?;
    let dims = [
        (kx_max - kx_min + 1).max(1) as u32,
        (ky_max - ky_min + 1).max(1) as u32,
        (max_tower_z / 800.0).ceil().max(1.0) as u32,
    ];
    let mut sorted_recipes: Vec<String> = used_recipes.into_iter().collect();
    sorted_recipes.sort();

    let mut headers = all_actors_h;
    headers.extend(all_comps_h);
    let mut bodies = all_actors_b;
    bodies.extend(all_comps_b);

    let bp_final = BlueprintFile {
        header_version: tm.header_version,
        save_version: tm.save_version,
        build_version: tm.build_version,
        dimensions: dims,
        item_costs: Vec::new(),
        recipes: sorted_recipes.into_iter().map(|r| (String::new(), r)).collect(),
        extra_header_bytes: tm.extra_header_bytes.clone(),
        headers,
        bodies,
    };

    std::fs::create_dir_all(output_dir)
        .map_err(|e| format!("Failed to create output dir: {}", e))?;
    let safe_name = {
        let t = blueprint_name.trim();
        if t.is_empty() {
            "Multi-Level Tower".to_string()
        } else {
            t.to_string()
        }
    };
    let sbp_path = output_dir.join(format!("{}.sbp", safe_name));
    let sbpcfg_path = output_dir.join(format!("{}.sbpcfg", safe_name));
    let desc: String = level_summaries
        .iter()
        .map(|s| format!("L{}: {}x {}", s.foundation_layer, s.machines, s.recipe))
        .collect::<Vec<_>>()
        .join(" | ");
    let cfg = BlueprintConfig {
        description: desc.chars().take(240).collect(),
        ..BlueprintConfig::default()
    };

    std::fs::write(&sbp_path, bp_final.to_bytes()?)
        .map_err(|e| format!("Failed to write {}: {}", sbp_path.display(), e))?;
    std::fs::write(&sbpcfg_path, cfg.to_bytes())
        .map_err(|e| format!("Failed to write {}: {}", sbpcfg_path.display(), e))?;

    Ok(MultiLevelOutput {
        blueprint_name: safe_name,
        sbp_path: sbp_path.display().to_string(),
        sbpcfg_path: sbpcfg_path.display().to_string(),
        dimensions: dims,
        object_count: bp_final.headers.len(),
        levels: level_summaries,
    })
}

pub fn list_save_blueprint_folders(data_dir: &Path) -> Vec<String> {
    let Some(root) = find_blueprints_root(data_dir) else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(&root) else {
        return Vec::new();
    };
    let mut folders: Vec<String> = entries
        .filter_map(|e| e.ok())
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    folders.sort();
    folders
}

pub fn deploy_blueprint(
    data_dir: &Path,
    output_dir: &Path,
    blueprint_name: &str,
    save_folder: Option<&str>,
) -> Result<(PathBuf, PathBuf), String> {
    let safe_name = {
        let t = blueprint_name.trim();
        if t.is_empty() {
            "Custom Blueprint".to_string()
        } else {
            t.to_string()
        }
    };
    let src_sbp = output_dir.join(format!("{}.sbp", safe_name));
    let src_cfg = output_dir.join(format!("{}.sbpcfg", safe_name));
    if !src_sbp.is_file() || !src_cfg.is_file() {
        return Err(format!(
            "Staged blueprint '{}' not found in {}",
            safe_name,
            output_dir.display()
        ));
    }

    let root = find_blueprints_root(data_dir).ok_or_else(|| {
        "Satisfactory blueprints folder is not configured. Open Settings to set it.".to_string()
    })?;

    let target_dir = if let Some(sf) = save_folder.map(|s| s.trim()).filter(|s| !s.is_empty()) {
        if sf.contains('/') || sf.contains('\\') || sf == ".." {
            return Err(format!("Invalid save folder name: {}", sf));
        }
        root.join(sf)
    } else {
        let folders = list_save_blueprint_folders(data_dir);
        if let Some(first) = folders.first() {
            root.join(first)
        } else {
            root
        }
    };

    std::fs::create_dir_all(&target_dir)
        .map_err(|e| format!("Failed to create target dir: {}", e))?;
    let dst_sbp = target_dir.join(format!("{}.sbp", safe_name));
    let dst_cfg = target_dir.join(format!("{}.sbpcfg", safe_name));
    std::fs::copy(&src_sbp, &dst_sbp)
        .map_err(|e| format!("Failed to copy .sbp: {}", e))?;
    std::fs::copy(&src_cfg, &dst_cfg)
        .map_err(|e| format!("Failed to copy .sbpcfg: {}", e))?;
    Ok((dst_sbp, dst_cfg))
}
