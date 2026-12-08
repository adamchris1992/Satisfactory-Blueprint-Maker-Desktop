use std::collections::{HashMap, HashSet};
use std::path::Path;

use crate::calculator::ProductionPlan;
use crate::parse_docs::Recipe;
use crate::sbp_format::{
    BinaryReader, BinaryWriter, BlueprintFile, BlueprintObjectBody, BlueprintObjectHeader,
    PropertyTag, PropertyTypeNode,
};
use crate::sbp_props::{
    get_template_meta, make_built_by_prop, make_customization_prop, make_float_prop,
    make_object_prop, make_spline_data_prop, make_wire_instances_prop,
};

pub const POWER_LINE_PATH: &str =
    "/Game/FactoryGame/Buildable/Factory/PowerLine/Build_PowerLine.Build_PowerLine_C";
pub const POWER_LINE_RECIPE: &str =
    "/Game/FactoryGame/Recipes/Buildings/Recipe_PowerLine.Recipe_PowerLine_C";
pub const PIPELINE_MK1_PATH: &str =
    "/Game/FactoryGame/Buildable/Factory/Pipeline/Build_Pipeline.Build_Pipeline_C";
pub const PIPELINE_MK1_RECIPE: &str =
    "/Game/FactoryGame/Recipes/Buildings/Recipe_Pipeline.Recipe_Pipeline_C";
pub const PIPELINE_MK2_PATH: &str =
    "/Game/FactoryGame/Buildable/Factory/PipelineMk2/Build_PipelineMk2.Build_PipelineMk2_C";
pub const PIPELINE_MK2_RECIPE: &str =
    "/Game/FactoryGame/Recipes/Buildings/Recipe_PipelineMk2.Recipe_PipelineMk2_C";

pub fn template_spec(b_cls: &str) -> Option<(&'static str, f32, f32)> {
    match b_cls {
        "Build_SmelterMk1_C" => Some(("Smelter_ref.sbp", 600.0, 2200.0)),
        "Build_ConstructorMk1_C" => Some(("Constructor_ref.sbp", 800.0, 2200.0)),
        "Build_FoundryMk1_C" => Some(("Foundry_ref.sbp", 1000.0, 2200.0)),
        "Build_AssemblerMk1_C" => Some(("Assembler_ref.sbp", 1000.0, 2800.0)),
        "Build_ManufacturerMk1_C" => Some(("Manufacturer_ref.sbp", 1800.0, 3200.0)),
        "Build_Packager_C" => Some(("Packager_ref.sbp", 800.0, 2000.0)),
        "Build_OilRefinery_C" => Some(("Refinery_ref.sbp", 1000.0, 3600.0)),
        "Build_Blender_C" => Some(("Blender_ref.sbp", 2000.0, 3000.0)),
        "Build_HadronCollider_C" => Some(("Particle_accelerator_ref.sbp", 2400.0, 3800.0)),
        "Build_Converter_C" => Some(("Converter_ref.sbp", 1600.0, 3000.0)),
        "Build_QuantumEncoder_C" => Some(("Quantum_Encoder_ref.sbp", 2200.0, 6200.0)),
        "Build_GeneratorBiomass_Automated_C" => Some(("Biomass_Burner_ref.sbp", 800.0, 1400.0)),
        "Build_GeneratorCoal_C" => Some(("Coal-Powered_Generator_ref.sbp", 1000.0, 3600.0)),
        "Build_GeneratorFuel_C" => Some(("Fuel-Powered_Generator_ref.sbp", 2000.0, 2600.0)),
        "Build_GeneratorNuclear_C" => Some(("Nuclear_Power_Plant_ref.sbp", 3600.0, 5600.0)),
        _ => None,
    }
}

fn lift_paths(tier: u32) -> (String, String) {
    let t = tier.clamp(1, 6);
    (
        format!("/Game/FactoryGame/Buildable/Factory/ConveyorLiftMk{t}/Build_ConveyorLiftMk{t}.Build_ConveyorLiftMk{t}_C"),
        format!("/Game/FactoryGame/Recipes/Buildings/Recipe_ConveyorLiftMk{t}.Recipe_ConveyorLiftMk{t}_C"),
    )
}

pub fn read_obj_ref(prop: &PropertyTag) -> Result<(String, String), String> {
    BinaryReader::new(&prop.raw_value).fobj_ref()
}

pub fn write_obj_ref(level: &str, path: &str) -> Vec<u8> {
    let mut w = BinaryWriter::new();
    w.fobj_ref(&(level.to_string(), path.to_string()));
    w.into_bytes()
}

pub fn set_prop(props: &mut Vec<PropertyTag>, new_prop: PropertyTag) {
    for p in props.iter_mut() {
        if p.name == new_prop.name {
            *p = new_prop;
            return;
        }
    }
    props.push(new_prop);
}

pub fn remove_prop(props: &mut Vec<PropertyTag>, name: &str) {
    props.retain(|p| p.name != name);
}

pub fn rewrite_obj_props(props: &mut [PropertyTag], inst_map: &HashMap<String, String>) {
    for p in props.iter_mut() {
        if p.prop_type.name == "ObjectProperty" {
            if let Ok((lvl, path)) = read_obj_ref(p) {
                if let Some(mapped) = inst_map.get(&path) {
                    p.raw_value = write_obj_ref(&lvl, mapped);
                    p.size = p.raw_value.len() as u32;
                }
            }
        } else if p.prop_type.name == "ArrayProperty"
            && p.prop_type
                .inner
                .first()
                .map(|n| n.name == "ObjectProperty")
                .unwrap_or(false)
        {
            let mut r = BinaryReader::new(&p.raw_value);
            if let Ok(cnt) = r.u32() {
                let mut refs = Vec::with_capacity(cnt as usize);
                for _ in 0..cnt {
                    if let Ok(rf) = r.fobj_ref() {
                        refs.push(rf);
                    }
                }
                let mut w = BinaryWriter::new();
                w.u32(refs.len() as u32);
                for (lvl, path) in refs {
                    let mapped = inst_map.get(&path).cloned().unwrap_or(path);
                    w.fobj_ref(&(lvl, mapped));
                }
                p.raw_value = w.into_bytes();
                p.size = p.raw_value.len() as u32;
            }
        }
    }
}

pub fn shift_wire_instances(prop: &mut PropertyTag, new_p2: [f32; 3]) {
    let mut r = BinaryReader::new(&prop.raw_value);
    if r.u32().is_err() {
        return;
    }
    while r.remaining() > 0 {
        let Ok(name) = r.fstr() else { break };
        if name == "None" {
            break;
        }
        if PropertyTypeNode::read(&mut r).is_err() {
            break;
        }
        let Ok(size) = r.u32() else { break };
        let Ok(flags) = r.u8() else { break };
        if (flags & 0x01) != 0 && r.u32().is_err() {
            break;
        }
        let Ok(val) = r.read_bytes(size as usize) else { break };
        if name == "CachedRelativeLocations" && val.len() == 24 {
            let rx = f64::from_le_bytes(val[0..8].try_into().unwrap());
            let ry = f64::from_le_bytes(val[8..16].try_into().unwrap());
            let rz = f64::from_le_bytes(val[16..24].try_into().unwrap());
            let p2 = [new_p2[0] as f64, new_p2[1] as f64, new_p2[2] as f64];
            let p1 = [p2[0] + rx, p2[1] + ry, p2[2] + rz];
            let (new_prop, _) = make_wire_instances_prop(p1, p2);
            prop.raw_value = new_prop.raw_value;
            prop.size = new_prop.size;
            return;
        }
    }
}

#[derive(Clone, Debug)]
struct StubInfo {
    stub_inst: String,
    node_inst: String,
    node_port_inst: String,
    diff_x: f32,
    diff_y: f32,
    kind: &'static str,
    node_pos: [f32; 3],
    direction: i32,
}

fn find_stub_info(bp: &BlueprintFile) -> (usize, Vec<StubInfo>) {
    let by_inst: HashMap<&str, &BlueprintObjectHeader> = bp
        .headers
        .iter()
        .map(|h| (h.instance_name.as_str(), h))
        .collect();
    let mut conns: HashMap<String, String> = HashMap::new();
    for (h, b) in bp.headers.iter().zip(bp.bodies.iter()) {
        if h.obj_type == 0 && b.raw_fallback.is_none() {
            if let Some(p) = b.get_prop("mConnectedComponent") {
                if let Ok((_, target)) = read_obj_ref(p) {
                    conns.insert(h.instance_name.clone(), target);
                }
            }
        }
    }

    let mut stubs = Vec::new();
    let mut dx_votes = 0usize;
    let mut dy_votes = 0usize;
    for h in &bp.headers {
        if h.obj_type != 1 {
            continue;
        }
        let is_belt = h.type_path.contains("ConveyorBelt");
        let is_pipe = h.type_path.contains("Pipeline_C");
        if !is_belt && !is_pipe {
            continue;
        }
        let p0_name = if is_belt { "ConveyorAny0" } else { "PipelineConnection0" };
        let p1_name = if is_belt { "ConveyorAny1" } else { "PipelineConnection1" };
        let c0 = conns.get(&format!("{}.{}", h.instance_name, p0_name));
        let c1 = conns.get(&format!("{}.{}", h.instance_name, p1_name));
        if c0.is_some() == c1.is_some() {
            continue;
        }
        let connected_comp = c0.or(c1).unwrap().clone();
        let node_inst = connected_comp
            .rsplit_once('.')
            .map(|(a, _)| a.to_string())
            .unwrap_or_default();
        let Some(node_hdr) = by_inst.get(node_inst.as_str()) else {
            continue;
        };
        let diff_x = h.translation[0] - node_hdr.translation[0];
        let diff_y = h.translation[1] - node_hdr.translation[1];
        if diff_x.abs() >= diff_y.abs() {
            dx_votes += 1;
        } else {
            dy_votes += 1;
        }
        stubs.push(StubInfo {
            stub_inst: h.instance_name.clone(),
            node_inst,
            node_port_inst: connected_comp,
            diff_x,
            diff_y,
            kind: if is_belt { "belt" } else { "pipe" },
            node_pos: node_hdr.translation,
            direction: 1,
        });
    }

    let axis = if dx_votes > dy_votes { 0 } else { 1 };
    for s in &mut stubs {
        let diff = if axis == 0 { s.diff_x } else { s.diff_y };
        s.direction = if diff >= 0.0 { 1 } else { -1 };
    }
    (axis, stubs)
}

fn trailing_num(name: &str) -> u32 {
    let digits: String = name
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit())
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    digits.parse().unwrap_or(0)
}

fn find_pruned_branch(
    bp: &BlueprintFile,
    axis: usize,
    stubs: &[StubInfo],
    recipe: &Recipe,
    plan: &ProductionPlan,
) -> (HashSet<String>, HashSet<String>) {
    if recipe.is_power {
        return (HashSet::new(), HashSet::new());
    }
    let by_inst: HashMap<&str, (&BlueprintObjectHeader, &BlueprintObjectBody)> = bp
        .headers
        .iter()
        .zip(bp.bodies.iter())
        .map(|(h, b)| (h.instance_name.as_str(), (h, b)))
        .collect();
    let mut conns: HashMap<String, String> = HashMap::new();
    for (h, b) in bp.headers.iter().zip(bp.bodies.iter()) {
        if h.obj_type == 0 && b.raw_fallback.is_none() {
            if let Some(p) = b.get_prop("mConnectedComponent") {
                if let Ok((_, target)) = read_obj_ref(p) {
                    conns.insert(h.instance_name.clone(), target);
                }
            }
        }
    }

    let (main_hdr, main_body) = (&bp.headers[0], &bp.bodies[0]);

    let walk_to_node = |start_comp: &str| -> (HashSet<String>, Option<String>) {
        let mut branch_actors = HashSet::new();
        let mut frontier = Vec::new();
        if let Some(t) = conns.get(start_comp) {
            frontier.push(t.clone());
        }
        let mut visited_actors = HashSet::new();
        visited_actors.insert(main_hdr.instance_name.clone());
        let mut node_inst = None;
        while let Some(cur_comp) = frontier.pop() {
            let actor_inst = cur_comp.rsplit_once('.').map(|(a, _)| a).unwrap_or("");
            if actor_inst.is_empty() || visited_actors.contains(actor_inst) {
                continue;
            }
            let Some((ah, ab)) = by_inst.get(actor_inst) else {
                continue;
            };
            visited_actors.insert(actor_inst.to_string());
            if ah.type_path.contains("Splitter")
                || ah.type_path.contains("Merger")
                || ah.type_path.contains("PipelineJunction")
            {
                node_inst = Some(actor_inst.to_string());
                branch_actors.insert(actor_inst.to_string());
                continue;
            }
            if ah.type_path.contains("Belt")
                || ah.type_path.contains("Lift")
                || ah.type_path.contains("Pipeline")
            {
                branch_actors.insert(actor_inst.to_string());
                for (_, cref) in &ab.component_refs {
                    if cref != &cur_comp {
                        if let Some(next_c) = conns.get(cref) {
                            frontier.push(next_c.clone());
                        }
                    }
                }
            }
        }
        (branch_actors, node_inst)
    };

    let mut solid_in: Vec<(u32, String)> = Vec::new();
    let mut solid_out: Vec<(u32, String)> = Vec::new();
    let mut fluid_in: Vec<(u32, String)> = Vec::new();
    let mut fluid_out: Vec<(u32, String)> = Vec::new();

    for (_, cref) in &main_body.component_refs {
        let Some((ch, _)) = by_inst.get(cref.as_str()) else {
            continue;
        };
        let cname = cref.rsplit('.').next().unwrap_or("");
        let low = cname.to_lowercase();
        if ch.type_path.contains("FactoryConnection") {
            if low.starts_with("input") {
                solid_in.push((trailing_num(cname), cref.clone()));
            } else if low.starts_with("output") {
                solid_out.push((trailing_num(cname), cref.clone()));
            }
        } else if ch.type_path.contains("PipeConnection") {
            if low.contains("input") {
                fluid_in.push((trailing_num(cname), cref.clone()));
            } else if low.contains("output") {
                fluid_out.push((trailing_num(cname), cref.clone()));
            } else {
                let (_, n_inst) = walk_to_node(cref);
                if let Some(ni) = n_inst {
                    if let Some((nh, _)) = by_inst.get(ni.as_str()) {
                        let is_in = if axis == 1 {
                            nh.translation[0] < 0.0
                        } else {
                            nh.translation[1] > 0.0
                        };
                        if is_in {
                            fluid_in.push((trailing_num(cname), cref.clone()));
                        } else {
                            fluid_out.push((trailing_num(cname), cref.clone()));
                        }
                    }
                }
            }
        }
    }

    solid_in.sort();
    solid_out.sort();
    fluid_in.sort();
    fluid_out.sort();

    let n_solid_in = plan.inputs.iter().filter(|x| x.form == "RF_SOLID").count();
    let n_fluid_in = plan
        .inputs
        .iter()
        .filter(|x| x.form == "RF_LIQUID" || x.form == "RF_GAS")
        .count();
    let n_solid_out = plan.outputs.iter().filter(|x| x.form == "RF_SOLID").count();
    let n_fluid_out = plan
        .outputs
        .iter()
        .filter(|x| x.form == "RF_LIQUID" || x.form == "RF_GAS")
        .count();

    let mut to_prune_ports = Vec::new();
    to_prune_ports.extend(solid_in.into_iter().skip(n_solid_in).map(|(_, c)| c));
    to_prune_ports.extend(fluid_in.into_iter().skip(n_fluid_in).map(|(_, c)| c));
    to_prune_ports.extend(solid_out.into_iter().skip(n_solid_out).map(|(_, c)| c));
    to_prune_ports.extend(fluid_out.into_iter().skip(n_fluid_out).map(|(_, c)| c));

    let mut pruned_actors = HashSet::new();
    let pruned_ports: HashSet<String> = to_prune_ports.iter().cloned().collect();
    let mut stubs_by_node: HashMap<&str, Vec<&str>> = HashMap::new();
    for s in stubs {
        stubs_by_node.entry(&s.node_inst).or_default().push(&s.stub_inst);
    }

    for p_comp in to_prune_ports {
        let (branch_actors, node_inst) = walk_to_node(&p_comp);
        pruned_actors.extend(branch_actors);
        if let Some(ni) = node_inst {
            if let Some(list) = stubs_by_node.get(ni.as_str()) {
                for st in list {
                    pruned_actors.insert((*st).to_string());
                }
            }
        }
    }

    (pruned_actors, pruned_ports)
}

#[derive(Clone)]
struct NodePortRef {
    port_inst: String,
    pos: [f32; 3],
    kind: &'static str,
}

pub fn tile_from_template(
    machine_ref_dir: &Path,
    recipe: &Recipe,
    plan: &ProductionPlan,
    reverse_inputs: bool,
    reverse_outputs: bool,
    lanes: usize,
) -> Result<BlueprintFile, String> {
    let (tpl_name, pitch, row_pitch) = template_spec(&recipe.building_class).ok_or_else(|| {
        format!(
            "No Machine_ref template available for {} ({})",
            recipe.building_name, recipe.building_class
        )
    })?;
    let tpl_path = machine_ref_dir.join(tpl_name);
    let tpl_bytes = std::fs::read(&tpl_path)
        .map_err(|e| format!("Template not found {}: {}", tpl_path.display(), e))?;
    let tpl_bp = BlueprintFile::from_bytes(&tpl_bytes)?;

    let (axis, stubs) = find_stub_info(&tpl_bp);
    let (pruned_actors, pruned_machine_ports) =
        find_pruned_branch(&tpl_bp, axis, &stubs, recipe, plan);

    let belt_meta = &plan.recommended_belt;
    let (lift_asset, lift_recipe) = lift_paths(belt_meta.tier);

    let use_mk2_pipe = plan
        .inputs
        .iter()
        .chain(plan.outputs.iter())
        .filter(|x| x.form == "RF_LIQUID" || x.form == "RF_GAS")
        .any(|x| x.total_rate_per_min > 300.0 + 1e-3);
    let pipe_asset = if use_mk2_pipe {
        PIPELINE_MK2_PATH
    } else {
        PIPELINE_MK1_PATH
    };
    let pipe_recipe = if use_mk2_pipe {
        PIPELINE_MK2_RECIPE
    } else {
        PIPELINE_MK1_RECIPE
    };

    let stubs_by_inst: HashMap<String, &StubInfo> = stubs
        .iter()
        .filter(|s| !pruned_actors.contains(&s.stub_inst))
        .map(|s| (s.stub_inst.clone(), s))
        .collect();

    let mut node_ports: HashMap<String, HashMap<i32, &StubInfo>> = HashMap::new();
    let mut node_reversed: HashMap<String, bool> = HashMap::new();
    for s in &stubs {
        if pruned_actors.contains(&s.stub_inst) || pruned_actors.contains(&s.node_inst) {
            continue;
        }
        node_ports
            .entry(s.node_inst.clone())
            .or_default()
            .insert(s.direction, s);
        if !node_reversed.contains_key(&s.node_inst) {
            let is_input_side = if axis == 1 {
                s.node_pos[0] < 0.0
            } else {
                s.node_pos[1] > 0.0
            };
            node_reversed.insert(
                s.node_inst.clone(),
                if is_input_side {
                    reverse_inputs
                } else {
                    reverse_outputs
                },
            );
        }
    }

    let n_machines = plan.machine_count;
    let num_lanes = lanes.max(1).min(n_machines);
    let per_lane = (n_machines + num_lanes - 1) / num_lanes;

    let mut actor_headers: Vec<BlueprintObjectHeader> = Vec::new();
    let mut actor_bodies: Vec<BlueprintObjectBody> = Vec::new();
    let mut comp_headers: Vec<BlueprintObjectHeader> = Vec::new();
    let mut comp_bodies: Vec<BlueprintObjectBody> = Vec::new();
    let mut comp_idx_by_inst: HashMap<String, usize> = HashMap::new();

    let mut cell_nodes: Vec<HashMap<String, HashMap<i32, NodePortRef>>> = Vec::new();
    let mut cell_poles: Vec<Option<(String, [f32; 3])>> = Vec::new();

    let tpl_pole_inst = tpl_bp
        .headers
        .iter()
        .find(|h| h.obj_type == 1 && h.type_path.contains("PowerPole"))
        .map(|h| h.instance_name.clone());
    let tpl_main_inst = tpl_bp.headers[0].instance_name.clone();

    let mut rows: Vec<Vec<usize>> = Vec::new();
    let mut cell_coords: Vec<(usize, usize)> = Vec::new();
    for idx in 0..n_machines {
        let r_idx = idx / per_lane;
        let c_idx = idx % per_lane;
        if r_idx >= rows.len() {
            rows.push(Vec::new());
        }
        rows[r_idx].push(idx);
        cell_coords.push((r_idx, c_idx));
    }

    let omitted_actors: HashSet<String> = stubs_by_inst
        .keys()
        .cloned()
        .chain(pruned_actors.iter().cloned())
        .collect();
    let omitted_node_ports: HashSet<String> = stubs_by_inst
        .values()
        .map(|s| s.node_port_inst.clone())
        .chain(pruned_machine_ports.iter().cloned())
        .collect();

    for idx in 0..n_machines {
        let (r_idx, c_idx) = cell_coords[idx];
        let dx = if axis == 0 {
            -(c_idx as f32) * pitch
        } else {
            (r_idx as f32) * row_pitch
        };
        let dy = if axis == 1 {
            -(c_idx as f32) * pitch
        } else {
            (r_idx as f32) * row_pitch
        };
        let dz = 0.0f32;

        let mut inst_map: HashMap<String, String> = HashMap::new();
        for h in &tpl_bp.headers {
            if h.obj_type == 1 {
                inst_map.insert(h.instance_name.clone(), format!("{}__c{}", h.instance_name, idx));
            } else if let Some((actor_part, comp_part)) = h.instance_name.rsplit_once('.') {
                let mut cp = comp_part;
                if *node_reversed.get(actor_part).unwrap_or(&false)
                    && (actor_part.contains("Splitter") || actor_part.contains("Merger"))
                {
                    cp = match comp_part {
                        "Input1" => "Output1",
                        "Output1" => "Input1",
                        "Output2" => "Output3",
                        "Output3" => "Output2",
                        "Input2" => "InPut3",
                        "InPut3" => "Input2",
                        other => other,
                    };
                }
                inst_map.insert(h.instance_name.clone(), format!("{}__c{}.{}", actor_part, idx, cp));
            }
        }

        let mut cloned_pole_hdr: Option<BlueprintObjectHeader> = None;
        let mut cloned_pole_body: Option<BlueprintObjectBody> = None;

        for (orig_h, orig_b) in tpl_bp.headers.iter().zip(tpl_bp.bodies.iter()) {
            if orig_h.obj_type == 1 {
                if omitted_actors.contains(&orig_h.instance_name) {
                    continue;
                }
                let mut h = orig_h.clone();
                let mut b = orig_b.clone();
                h.instance_name = inst_map[&orig_h.instance_name].clone();
                h.translation = [
                    orig_h.translation[0] + dx,
                    orig_h.translation[1] + dy,
                    orig_h.translation[2] + dz,
                ];
                if *node_reversed.get(&orig_h.instance_name).unwrap_or(&false)
                    && (h.type_path.contains("Splitter") || h.type_path.contains("Merger"))
                {
                    let [rx, ry, rz, rw] = h.rotation;
                    h.rotation = [rx, ry, rw, -rz];
                }
                for (lvl, rf) in &mut b.component_refs {
                    if let Some(mapped) = inst_map.get(rf) {
                        *rf = mapped.clone();
                    }
                    let _ = lvl;
                }
                rewrite_obj_props(&mut b.properties, &inst_map);

                if h.type_path.contains("ConveyorBelt") {
                    h.type_path = belt_meta.asset_path.clone();
                    set_prop(
                        &mut b.properties,
                        make_object_prop("mBuiltWithRecipe", "", &belt_meta.recipe_path),
                    );
                } else if h.type_path.contains("ConveyorLift") {
                    h.type_path = lift_asset.clone();
                    set_prop(
                        &mut b.properties,
                        make_object_prop("mBuiltWithRecipe", "", &lift_recipe),
                    );
                } else if h.type_path.contains("Pipeline_C") {
                    h.type_path = pipe_asset.to_string();
                    set_prop(
                        &mut b.properties,
                        make_object_prop("mBuiltWithRecipe", "", pipe_recipe),
                    );
                } else if h.type_path.contains("PowerLine") {
                    if let Some(p) = b.get_prop_mut("mWireInstances") {
                        shift_wire_instances(p, h.translation);
                    }
                    if b.trailing_bytes.len() >= 12 {
                        let mut tr = BinaryReader::new(&b.trailing_bytes);
                        if let (Ok(z), Ok((l1, r1)), Ok((l2, r2))) =
                            (tr.u32(), tr.fobj_ref(), tr.fobj_ref())
                        {
                            let mut tw = BinaryWriter::new();
                            tw.u32(z);
                            tw.fobj_ref(&(l1, inst_map.get(&r1).cloned().unwrap_or(r1)));
                            tw.fobj_ref(&(l2, inst_map.get(&r2).cloned().unwrap_or(r2)));
                            b.trailing_bytes = tw.into_bytes();
                        }
                    }
                }

                if orig_h.instance_name == tpl_main_inst {
                    let potential = (((plan.clock_speed_pct / 100.0) * 1_000_000.0).round()
                        / 1_000_000.0) as f32;
                    if !recipe.is_power {
                        set_prop(
                            &mut b.properties,
                            make_object_prop("mCurrentRecipe", "", &recipe.asset_path),
                        );
                    }
                    set_prop(&mut b.properties, make_float_prop("mCurrentPotential", potential));
                    set_prop(&mut b.properties, make_float_prop("mPendingPotential", potential));
                }

                if tpl_pole_inst.as_deref() == Some(orig_h.instance_name.as_str()) {
                    cloned_pole_hdr = Some(h.clone());
                    cloned_pole_body = Some(b.clone());
                }
                actor_headers.push(h);
                actor_bodies.push(b);
            } else {
                let parent_inst = orig_h.instance_name.rsplit_once('.').map(|(a, _)| a).unwrap_or("");
                if omitted_actors.contains(parent_inst) {
                    continue;
                }
                let mut h = orig_h.clone();
                let mut b = orig_b.clone();
                h.instance_name = inst_map[&orig_h.instance_name].clone();
                if let Some((lvl, rf)) = b.parent_ref.take() {
                    let mapped = inst_map.get(&rf).cloned().unwrap_or(rf);
                    b.parent_ref = Some((lvl, mapped));
                }
                rewrite_obj_props(&mut b.properties, &inst_map);
                if omitted_node_ports.contains(&orig_h.instance_name) {
                    remove_prop(&mut b.properties, "mConnectedComponent");
                }
                let c_idx = comp_headers.len();
                comp_idx_by_inst.insert(h.instance_name.clone(), c_idx);
                comp_headers.push(h);
                comp_bodies.push(b);
            }
        }

        let mut c_nodes: HashMap<String, HashMap<i32, NodePortRef>> = HashMap::new();
        for (node_inst, dirs) in &node_ports {
            let mut dmap = HashMap::new();
            for (&d_val, s) in dirs {
                let np_pos = [
                    s.node_pos[0] + dx + if axis == 0 { 100.0 * d_val as f32 } else { 0.0 },
                    s.node_pos[1] + dy + if axis == 1 { 100.0 * d_val as f32 } else { 0.0 },
                    s.node_pos[2] + dz,
                ];
                dmap.insert(
                    d_val,
                    NodePortRef {
                        port_inst: inst_map[&s.node_port_inst].clone(),
                        pos: np_pos,
                        kind: s.kind,
                    },
                );
            }
            c_nodes.insert(node_inst.clone(), dmap);
        }
        cell_nodes.push(c_nodes);

        if let (Some(ph), Some(pb)) = (cloned_pole_hdr, cloned_pole_body) {
            let pole_comp = pb
                .component_refs
                .iter()
                .find(|(_, rf)| {
                    comp_idx_by_inst
                        .get(rf)
                        .map(|&ci| comp_headers[ci].type_path.contains("PowerConnection"))
                        .unwrap_or(false)
                })
                .map(|(_, rf)| rf.clone());
            if let Some(pc) = pole_comp {
                cell_poles.push(Some((
                    pc,
                    [ph.translation[0], ph.translation[1], ph.translation[2] + 700.0],
                )));
            } else {
                cell_poles.push(None);
            }
        } else {
            cell_poles.push(None);
        }
    }

    struct TilerBuffers {
        actor_headers: Vec<BlueprintObjectHeader>,
        actor_bodies: Vec<BlueprintObjectBody>,
        comp_headers: Vec<BlueprintObjectHeader>,
        comp_bodies: Vec<BlueprintObjectBody>,
        comp_idx_by_inst: HashMap<String, usize>,
        inter_counter: usize,
    }

    let mut bufs = TilerBuffers {
        actor_headers,
        actor_bodies,
        comp_headers,
        comp_bodies,
        comp_idx_by_inst,
        inter_counter: 0,
    };

    fn add_inter_link(
        bufs: &mut TilerBuffers,
        belt_meta: &crate::parse_docs::ConveyorBeltTier,
        use_mk2_pipe: bool,
        pipe_asset: &str,
        pipe_recipe: &str,
        kind: &str,
        comp_a: &str,
        pos_a: [f32; 3],
        comp_b: &str,
        pos_b: [f32; 3],
    ) -> Result<(), String> {
        bufs.inter_counter += 1;
        let (inst, type_path, recipe_path, p0_name, p1_name, comp_type) = if kind == "belt" {
            (
                format!("Persistent_Level:PersistentLevel.{}_inter_{}", belt_meta.class_name, bufs.inter_counter),
                belt_meta.asset_path.clone(),
                belt_meta.recipe_path.clone(),
                "ConveyorAny0",
                "ConveyorAny1",
                "/Script/FactoryGame.FGFactoryConnectionComponent",
            )
        } else {
            let cls_short = if use_mk2_pipe {
                "Build_PipelineMK2_C"
            } else {
                "Build_Pipeline_C"
            };
            (
                format!("Persistent_Level:PersistentLevel.{}_inter_{}", cls_short, bufs.inter_counter),
                pipe_asset.to_string(),
                pipe_recipe.to_string(),
                "PipelineConnection0",
                "PipelineConnection1",
                "/Script/FactoryGame.FGPipeConnectionComponent",
            )
        };
        let c0_inst = format!("{}.{}", inst, p0_name);
        let c1_inst = format!("{}.{}", inst, p1_name);

        for (c_inst, target_comp) in [(&c0_inst, comp_a), (&c1_inst, comp_b)] {
            let ch = BlueprintObjectHeader {
                obj_type: 0,
                type_path: comp_type.to_string(),
                root_object: "Persistent_Level".to_string(),
                instance_name: c_inst.clone(),
                flags: 0x0000_0008,
                need_transform: 0,
                rotation: [0.0, 0.0, 0.0, 1.0],
                translation: [0.0, 0.0, 0.0],
                scale: [1.0, 1.0, 1.0],
                was_placed_in_level: 0,
                outer_path_name: inst.clone(),
            };
            let cb = BlueprintObjectBody {
                obj_type: 0,
                parent_ref: Some(("Persistent_Level".to_string(), inst.clone())),
                component_refs: Vec::new(),
                leading_byte: 0,
                properties: vec![make_object_prop("mConnectedComponent", "Persistent_Level", target_comp)],
                trailing_bytes: vec![0, 0, 0, 0],
                raw_fallback: None,
            };
            let ci = bufs.comp_headers.len();
            bufs.comp_idx_by_inst.insert(c_inst.clone(), ci);
            bufs.comp_headers.push(ch);
            bufs.comp_bodies.push(cb);
        }

        for (target_comp, self_comp) in [(comp_a, &c0_inst), (comp_b, &c1_inst)] {
            if let Some(&ti) = bufs.comp_idx_by_inst.get(target_comp) {
                set_prop(
                    &mut bufs.comp_bodies[ti].properties,
                    make_object_prop("mConnectedComponent", "Persistent_Level", self_comp),
                );
            }
        }

        let delta = [
            (pos_b[0] - pos_a[0]) as f64,
            (pos_b[1] - pos_a[1]) as f64,
            (pos_b[2] - pos_a[2]) as f64,
        ];
        let mut props = vec![make_spline_data_prop([0.0, 0.0, 0.0], delta)];
        if kind == "pipe" {
            props.push(PropertyTag {
                name: "mSnappedPassthroughs".to_string(),
                prop_type: PropertyTypeNode::new(
                    "ArrayProperty",
                    vec![PropertyTypeNode::new("ObjectProperty", vec![])],
                ),
                size: 4,
                flags: 0,
                raw_value: vec![0, 0, 0, 0],
            });
        }
        props.push(make_built_by_prop()?);
        props.push(make_customization_prop()?);
        props.push(make_object_prop("mBuiltWithRecipe", "", &recipe_path));

        bufs.actor_headers.push(BlueprintObjectHeader {
            obj_type: 1,
            type_path,
            root_object: "Persistent_Level".to_string(),
            instance_name: inst.clone(),
            flags: 0x0000_0008,
            need_transform: 1,
            rotation: [0.0, 0.0, 0.0, 1.0],
            translation: pos_a,
            scale: [1.0, 1.0, 1.0],
            was_placed_in_level: 0,
            outer_path_name: String::new(),
        });
        bufs.actor_bodies.push(BlueprintObjectBody {
            obj_type: 1,
            parent_ref: Some((
                "Persistent_Level".to_string(),
                "Persistent_Level:PersistentLevel.BuildableSubsystem".to_string(),
            )),
            component_refs: vec![
                ("Persistent_Level".to_string(), c0_inst),
                ("Persistent_Level".to_string(), c1_inst),
            ],
            leading_byte: 0,
            properties: props,
            trailing_bytes: vec![0, 0, 0, 0],
            raw_fallback: None,
        });
        Ok(())
    }

    fn add_inter_power_line(
        bufs: &mut TilerBuffers,
        comp_a: &str,
        pos_a: [f32; 3],
        comp_b: &str,
        pos_b: [f32; 3],
    ) -> Result<(), String> {
        bufs.inter_counter += 1;
        let inst = format!("Persistent_Level:PersistentLevel.Build_PowerLine_C_inter_{}", bufs.inter_counter);
        for target_comp in [comp_a, comp_b] {
            if let Some(&ti) = bufs.comp_idx_by_inst.get(target_comp) {
                let mut refs: Vec<(String, String)> = Vec::new();
                if let Some(wp) = bufs.comp_bodies[ti].get_prop("mWires") {
                    let mut rr = BinaryReader::new(&wp.raw_value);
                    if let Ok(cnt) = rr.u32() {
                        for _ in 0..cnt {
                            if let Ok(rf) = rr.fobj_ref() {
                                refs.push(rf);
                            }
                        }
                    }
                }
                refs.push(("Persistent_Level".to_string(), inst.clone()));
                let mut w = BinaryWriter::new();
                w.u32(refs.len() as u32);
                for rf in &refs {
                    w.fobj_ref(rf);
                }
                let raw = w.into_bytes();
                set_prop(
                    &mut bufs.comp_bodies[ti].properties,
                    PropertyTag {
                        name: "mWires".to_string(),
                        prop_type: PropertyTypeNode::new(
                            "ArrayProperty",
                            vec![PropertyTypeNode::new("ObjectProperty", vec![])],
                        ),
                        size: raw.len() as u32,
                        flags: 0,
                        raw_value: raw,
                    },
                );
            }
        }

        let (wire_prop, length) = make_wire_instances_prop(
            [pos_a[0] as f64, pos_a[1] as f64, pos_a[2] as f64],
            [pos_b[0] as f64, pos_b[1] as f64, pos_b[2] as f64],
        );
        let mut tw = BinaryWriter::new();
        tw.u32(0);
        tw.fobj_ref(&("Persistent_Level".to_string(), comp_a.to_string()));
        tw.fobj_ref(&("Persistent_Level".to_string(), comp_b.to_string()));

        bufs.actor_headers.push(BlueprintObjectHeader {
            obj_type: 1,
            type_path: POWER_LINE_PATH.to_string(),
            root_object: "Persistent_Level".to_string(),
            instance_name: inst,
            flags: 0x0000_0008,
            need_transform: 1,
            rotation: [0.0, 0.0, 0.0, 1.0],
            translation: pos_b,
            scale: [1.0, 1.0, 1.0],
            was_placed_in_level: 0,
            outer_path_name: String::new(),
        });
        bufs.actor_bodies.push(BlueprintObjectBody {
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
        Ok(())
    }

    for r_cells in &rows {
        for i in 0..r_cells.len().saturating_sub(1) {
            let c_a = r_cells[i];
            let c_b = r_cells[i + 1];
            for node_inst in node_ports.keys() {
                let p_a = cell_nodes[c_a].get(node_inst).and_then(|m| m.get(&-1));
                let p_b = cell_nodes[c_b].get(node_inst).and_then(|m| m.get(&1));
                if let (Some(pa), Some(pb)) = (p_a, p_b) {
                    if *node_reversed.get(node_inst).unwrap_or(&false) {
                        add_inter_link(&mut bufs, belt_meta, use_mk2_pipe, pipe_asset, pipe_recipe, pb.kind, &pb.port_inst, pb.pos, &pa.port_inst, pa.pos)?;
                    } else {
                        add_inter_link(&mut bufs, belt_meta, use_mk2_pipe, pipe_asset, pipe_recipe, pa.kind, &pa.port_inst, pa.pos, &pb.port_inst, pb.pos)?;
                    }
                }
            }
            if let (Some((ca, pa)), Some((cb, pb))) = (&cell_poles[c_a], &cell_poles[c_b]) {
                add_inter_power_line(&mut bufs, ca, *pa, cb, *pb)?;
            }
        }
    }

    for r_idx in 0..rows.len().saturating_sub(1) {
        if let (Some((ca, pa)), Some((cb, pb))) =
            (&cell_poles[rows[r_idx][0]], &cell_poles[rows[r_idx + 1][0]])
        {
            add_inter_power_line(&mut bufs, ca, *pa, cb, *pb)?;
        }
    }

    let actor_headers = bufs.actor_headers;
    let actor_bodies = bufs.actor_bodies;
    let comp_headers = bufs.comp_headers;
    let comp_bodies = bufs.comp_bodies;

    let min_x = actor_headers.iter().map(|h| h.translation[0]).fold(f32::INFINITY, f32::min);
    let max_x = actor_headers.iter().map(|h| h.translation[0]).fold(f32::NEG_INFINITY, f32::max);
    let min_y = actor_headers.iter().map(|h| h.translation[1]).fold(f32::INFINITY, f32::min);
    let max_y = actor_headers.iter().map(|h| h.translation[1]).fold(f32::NEG_INFINITY, f32::max);
    let min_z = actor_headers.iter().map(|h| h.translation[2]).fold(f32::INFINITY, f32::min);
    let max_z = actor_headers.iter().map(|h| h.translation[2]).fold(f32::NEG_INFINITY, f32::max);

    let dx_dim = ((max_x - min_x + 800.0) / 800.0).ceil().max(1.0) as u32;
    let dy_dim = ((max_y - min_y + 800.0) / 800.0).ceil().max(1.0) as u32;
    let dz_dim = ((max_z - min_z + 800.0) / 800.0).ceil().max(1.0) as u32;

    let tm = get_template_meta()?;
    let mut headers = actor_headers;
    headers.extend(comp_headers);
    let mut bodies = actor_bodies;
    bodies.extend(comp_bodies);

    Ok(BlueprintFile {
        header_version: tm.header_version,
        save_version: tm.save_version,
        build_version: tm.build_version,
        dimensions: [dx_dim, dy_dim, dz_dim],
        item_costs: tpl_bp.item_costs,
        recipes: if recipe.is_power {
            Vec::new()
        } else {
            vec![(String::new(), recipe.asset_path.clone())]
        },
        extra_header_bytes: tm.extra_header_bytes.clone(),
        headers,
        bodies,
    })
}
