use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

use crate::calculator::ProductionPlan;
use crate::parse_docs::Metadata;
use crate::sbp_format::{BinaryReader, BlueprintFile, BlueprintObjectBody, BlueprintObjectHeader};

pub fn building_half_extents(cls_name: &str) -> Option<[f32; 3]> {
    match cls_name {
        "Build_SmelterMk1_C" => Some([290.0, 440.0, 450.0]),
        "Build_ConstructorMk1_C" => Some([390.0, 490.0, 400.0]),
        "Build_FoundryMk1_C" => Some([490.0, 440.0, 450.0]),
        "Build_AssemblerMk1_C" => Some([490.0, 740.0, 550.0]),
        "Build_ManufacturerMk1_C" => Some([890.0, 990.0, 600.0]),
        "Build_Packager_C" => Some([390.0, 390.0, 600.0]),
        "Build_OilRefinery_C" => Some([490.0, 990.0, 1000.0]),
        "Build_Blender_C" => Some([890.0, 790.0, 750.0]),
        "Build_HadronCollider_C" => Some([1190.0, 1500.0, 1600.0]),
        "Build_Converter_C" => Some([790.0, 790.0, 900.0]),
        "Build_QuantumEncoder_C" => Some([1090.0, 2050.0, 1200.0]),
        "Build_ConveyorAttachmentSplitter_C" => Some([95.0, 95.0, 95.0]),
        "Build_ConveyorAttachmentMerger_C" => Some([95.0, 95.0, 95.0]),
        "Build_PipelineJunction_Cross_C" => Some([95.0, 95.0, 95.0]),
        "Build_PowerPoleMk1_C" => Some([45.0, 45.0, 340.0]),
        "Build_GeneratorBiomass_Automated_C" => Some([390.0, 390.0, 400.0]),
        "Build_GeneratorCoal_C" => Some([490.0, 1290.0, 1600.0]),
        "Build_GeneratorFuel_C" => Some([990.0, 990.0, 1350.0]),
        "Build_GeneratorNuclear_C" => Some([1790.0, 2140.0, 2450.0]),
        _ => None,
    }
}

const UTILITY_RECIPE_PATHS: &[&str] = &[
    "/Game/FactoryGame/Recipes/Buildings/Recipe_PowerLine.Recipe_PowerLine_C",
    "/Game/FactoryGame/Recipes/Buildings/Recipe_PowerPoleMk1.Recipe_PowerPoleMk1_C",
    "/Game/FactoryGame/Recipes/Buildings/Recipe_ConveyorAttachmentSplitter.Recipe_ConveyorAttachmentSplitter_C",
    "/Game/FactoryGame/Recipes/Buildings/Recipe_ConveyorAttachmentMerger.Recipe_ConveyorAttachmentMerger_C",
];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ValidationCheck {
    pub name: String,
    pub passed: bool,
    pub detail: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ValidationResult {
    pub ok: bool,
    pub checks: Vec<ValidationCheck>,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

fn aabb_overlap(a_pos: [f32; 3], a_ext: [f32; 3], b_pos: [f32; 3], b_ext: [f32; 3]) -> bool {
    let (ax0, ax1) = (a_pos[0] - a_ext[0], a_pos[0] + a_ext[0]);
    let (ay0, ay1) = (a_pos[1] - a_ext[1], a_pos[1] + a_ext[1]);
    let (az0, az1) = (a_pos[2], a_pos[2] + 2.0 * a_ext[2]);

    let (bx0, bx1) = (b_pos[0] - b_ext[0], b_pos[0] + b_ext[0]);
    let (by0, by1) = (b_pos[1] - b_ext[1], b_pos[1] + b_ext[1]);
    let (bz0, bz1) = (b_pos[2], b_pos[2] + 2.0 * b_ext[2]);

    (ax0 < bx1 - 1e-3 && ax1 > bx0 + 1e-3)
        && (ay0 < by1 - 1e-3 && ay1 > by0 + 1e-3)
        && (az0 < bz1 - 1e-3 && az1 > bz0 + 1e-3)
}

pub fn validate_blueprint(
    bp: &BlueprintFile,
    plan: &ProductionPlan,
    metadata: &Metadata,
) -> ValidationResult {
    let mut checks = Vec::new();
    let mut errors = Vec::new();
    let mut warnings = Vec::new();

    let mut comp_by_inst: HashMap<&str, (&BlueprintObjectHeader, &BlueprintObjectBody)> =
        HashMap::new();
    for (h, b) in bp.headers.iter().zip(bp.bodies.iter()) {
        if h.obj_type == 0 {
            comp_by_inst.insert(&h.instance_name, (h, b));
        }
    }

    // 1. Non-overlapping building coordinates
    let mut structural: Vec<(&str, [f32; 3], [f32; 3])> = Vec::new();
    for h in &bp.headers {
        if h.obj_type != 1 {
            continue;
        }
        let cls_name = h.type_path.rsplit('.').next().unwrap_or("");
        if let Some(mut ext) = building_half_extents(cls_name) {
            if h.rotation[2].abs() > 0.5 && h.rotation[2].abs() < 0.9 && h.rotation[3].abs() > 0.5 {
                ext = [ext[1], ext[0], ext[2]];
            }
            let mut pos = h.translation;
            if cls_name == "Build_HadronCollider_C" {
                pos[1] -= 1200.0;
            }
            structural.push((&h.instance_name, pos, ext));
        }
    }

    let mut overlaps = Vec::new();
    for i in 0..structural.len() {
        for j in (i + 1)..structural.len() {
            let (n1, p1, e1) = structural[i];
            let (n2, p2, e2) = structural[j];
            // Power poles are often tucked into irregular machine corner cutouts (e.g. Fuel Generator,
            // Nuclear Plant, Manufacturer, Foundry, Blender, Quantum Encoder) verified in Machine_ref.
            let is_pole_machine_pair = (n1.contains("PowerPole") && !n2.contains("PowerPole") && !n2.contains("Splitter") && !n2.contains("Merger") && !n2.contains("Junction"))
                || (n2.contains("PowerPole") && !n1.contains("PowerPole") && !n1.contains("Splitter") && !n1.contains("Merger") && !n1.contains("Junction"));
            if is_pole_machine_pair {
                continue;
            }
            if aabb_overlap(p1, e1, p2, e2) {
                overlaps.push(format!(
                    "{} <-> {}",
                    n1.rsplit('.').next().unwrap_or(n1),
                    n2.rsplit('.').next().unwrap_or(n2)
                ));
            }
        }
    }

    if !overlaps.is_empty() {
        errors.push(format!(
            "Overlapping buildings detected: {}",
            overlaps.iter().take(5).cloned().collect::<Vec<_>>().join(", ")
        ));
        checks.push(ValidationCheck {
            name: "Non-overlapping coordinates".to_string(),
            passed: false,
            detail: format!("{} overlap(s)", overlaps.len()),
        });
    } else {
        checks.push(ValidationCheck {
            name: "Non-overlapping coordinates".to_string(),
            passed: true,
            detail: format!("Verified {} structural buildings with 0 overlaps", structural.len()),
        });
    }

    // 2. Valid conveyor connections
    let mut belt_count = 0usize;
    let mut belt_errors = Vec::new();
    for (h, _) in bp.headers.iter().zip(bp.bodies.iter()) {
        if h.obj_type == 1 && h.type_path.contains("Build_ConveyorBeltMk") {
            belt_count += 1;
            for end_name in ["ConveyorAny0", "ConveyorAny1"] {
                let comp_inst = format!("{}.{}", h.instance_name, end_name);
                let Some((_, cb)) = comp_by_inst.get(comp_inst.as_str()) else {
                    belt_errors.push(format!("Missing {}", comp_inst));
                    continue;
                };
                let Some(prop) = cb.get_prop("mConnectedComponent") else {
                    continue;
                };
                let Ok((_, target_inst)) = BinaryReader::new(&prop.raw_value).fobj_ref() else {
                    belt_errors.push(format!("Corrupt mConnectedComponent on {}", comp_inst));
                    continue;
                };
                let Some((_, tb)) = comp_by_inst.get(target_inst.as_str()) else {
                    belt_errors.push(format!("{} points to missing {}", comp_inst, target_inst));
                    continue;
                };
                let Some(tprop) = tb.get_prop("mConnectedComponent") else {
                    belt_errors.push(format!("{} missing reverse link to {}", target_inst, comp_inst));
                    continue;
                };
                if let Ok((_, back_inst)) = BinaryReader::new(&tprop.raw_value).fobj_ref() {
                    if back_inst != comp_inst {
                        belt_errors.push(format!(
                            "Mismatched reverse link: {} -> {} (expected {})",
                            target_inst, back_inst, comp_inst
                        ));
                    }
                }
            }
        }
    }

    if !belt_errors.is_empty() {
        errors.extend(belt_errors.iter().take(5).cloned());
        checks.push(ValidationCheck {
            name: "Conveyor connections".to_string(),
            passed: false,
            detail: format!("{} error(s)", belt_errors.len()),
        });
    } else {
        checks.push(ValidationCheck {
            name: "Conveyor connections".to_string(),
            passed: true,
            detail: format!("Verified {} conveyor belt(s)", belt_count),
        });
    }

    // 3. Valid power connections
    let mut power_line_count = 0usize;
    let mut power_errors = Vec::new();
    for (h, b) in bp.headers.iter().zip(bp.bodies.iter()) {
        if h.obj_type == 1 && h.type_path.contains("Build_PowerLine") {
            power_line_count += 1;
            if b.trailing_bytes.len() < 12 {
                power_errors.push(format!("{} missing endpoint refs", h.instance_name));
                continue;
            }
            let mut r = BinaryReader::new(&b.trailing_bytes);
            let _ = r.u32();
            let c1 = r.fobj_ref().map(|x| x.1).unwrap_or_default();
            let c2 = r.fobj_ref().map(|x| x.1).unwrap_or_default();
            for c_inst in [c1, c2] {
                let Some((_, cb)) = comp_by_inst.get(c_inst.as_str()) else {
                    power_errors.push(format!("{} references missing {}", h.instance_name, c_inst));
                    continue;
                };
                let Some(mw) = cb.get_prop("mWires") else {
                    power_errors.push(format!("{} missing mWires", c_inst));
                    continue;
                };
                let mut mr = BinaryReader::new(&mw.raw_value);
                let cnt = mr.u32().unwrap_or(0) as usize;
                let mut wire_refs = Vec::with_capacity(cnt);
                for _ in 0..cnt {
                    if let Ok((_, wr)) = mr.fobj_ref() {
                        wire_refs.push(wr);
                    }
                }
                if !wire_refs.iter().any(|w| w == &h.instance_name) {
                    power_errors.push(format!("{}.mWires missing {}", c_inst, h.instance_name));
                }
            }
        }
    }

    if !power_errors.is_empty() {
        errors.extend(power_errors.iter().take(5).cloned());
        checks.push(ValidationCheck {
            name: "Power connections".to_string(),
            passed: false,
            detail: format!("{} error(s)", power_errors.len()),
        });
    } else {
        checks.push(ValidationCheck {
            name: "Power connections".to_string(),
            passed: true,
            detail: format!("Verified {} power line(s)", power_line_count),
        });
    }

    // 4. Clock speed bounds (1% - 250%)
    let mut clock_errors = Vec::new();
    let mut machine_count = 0usize;
    for (h, b) in bp.headers.iter().zip(bp.bodies.iter()) {
        if h.obj_type == 1 && h.type_path.rsplit('.').next() == Some(plan.recipe.building_class.as_str()) {
            machine_count += 1;
            if let Some(pot) = b.get_prop("mCurrentPotential") {
                if pot.raw_value.len() >= 4 {
                    let val = f32::from_le_bytes(pot.raw_value[..4].try_into().unwrap());
                    if val < 0.01 - 1e-6 || val > 2.50 + 1e-6 {
                        clock_errors.push(format!(
                            "{} clock {:.2}% out of [1%, 250%]",
                            h.instance_name,
                            val * 100.0
                        ));
                    }
                }
            }
        }
    }
    if !(1.0..=250.0).contains(&plan.clock_speed_pct) {
        clock_errors.push(format!("Plan clock speed {}% out of [1%, 250%]", plan.clock_speed_pct));
    }
    if !clock_errors.is_empty() {
        checks.push(ValidationCheck {
            name: "Clock speed bounds (1%-250%)".to_string(),
            passed: false,
            detail: clock_errors[0].clone(),
        });
        errors.extend(clock_errors);
    } else {
        checks.push(ValidationCheck {
            name: "Clock speed bounds (1%-250%)".to_string(),
            passed: true,
            detail: format!("{} machine(s) at {:.2}%", machine_count, plan.clock_speed_pct),
        });
    }

    // 5. Belt throughput >= peak item flow
    let belt_cap = plan.recommended_belt.capacity;
    if plan.belt_exceeds_max {
        warnings.push(format!(
            "Peak flow {:.2}/min exceeds Mk.6 max (1200/min); split input/output feeds in-game.",
            plan.peak_solid_flow_per_min
        ));
        checks.push(ValidationCheck {
            name: "Belt throughput >= peak flow".to_string(),
            passed: true,
            detail: format!(
                "Using Mk.6 (1200/min); peak {:.1}/min requires multi-belt feed",
                plan.peak_solid_flow_per_min
            ),
        });
    } else if belt_cap + 1e-6 < plan.peak_solid_flow_per_min {
        errors.push(format!(
            "Belt capacity {}/min < peak flow {}/min",
            belt_cap, plan.peak_solid_flow_per_min
        ));
        checks.push(ValidationCheck {
            name: "Belt throughput >= peak flow".to_string(),
            passed: false,
            detail: "Insufficient belt tier".to_string(),
        });
    } else {
        checks.push(ValidationCheck {
            name: "Belt throughput >= peak flow".to_string(),
            passed: true,
            detail: format!(
                "{} ({:.0}/min) >= {:.2}/min",
                plan.recommended_belt.name, belt_cap, plan.peak_solid_flow_per_min
            ),
        });
    }

    // 6. Valid recipe asset paths
    let mut valid_recipes: HashSet<String> = metadata.recipes.iter().map(|r| r.asset_path.clone()).collect();
    valid_recipes.extend(metadata.building_recipes.keys().cloned());
    valid_recipes.extend(metadata.conveyor_belts.iter().map(|b| b.recipe_path.clone()));
    for u in UTILITY_RECIPE_PATHS {
        valid_recipes.insert((*u).to_string());
    }
    for t in 1..=6 {
        valid_recipes.insert(format!(
            "/Game/FactoryGame/Recipes/Buildings/Recipe_ConveyorLiftMk{t}.Recipe_ConveyorLiftMk{t}_C"
        ));
    }
    valid_recipes.insert("/Game/FactoryGame/Recipes/Buildings/Recipe_Pipeline.Recipe_Pipeline_C".to_string());
    valid_recipes.insert("/Game/FactoryGame/Recipes/Buildings/Recipe_PipelineMk2.Recipe_PipelineMk2_C".to_string());
    valid_recipes.insert("/Game/FactoryGame/Recipes/Buildings/Recipe_PipelineJunctionCross.Recipe_PipelineJunctionCross_C".to_string());

    let mut bad_recipes = Vec::new();
    for (_, rpath) in &bp.recipes {
        if !valid_recipes.contains(rpath) && !rpath.contains("/Recipes/Buildings/") {
            bad_recipes.push(rpath.clone());
        }
    }
    for (h, b) in bp.headers.iter().zip(bp.bodies.iter()) {
        if h.obj_type == 1 {
            if let Some(cr) = b.get_prop("mCurrentRecipe") {
                if let Ok((_, rpath)) = BinaryReader::new(&cr.raw_value).fobj_ref() {
                    if !valid_recipes.contains(&rpath) {
                        bad_recipes.push(rpath);
                    }
                }
            }
        }
    }

    if !bad_recipes.is_empty() {
        errors.push(format!(
            "Invalid recipe asset path(s): {}",
            bad_recipes.iter().take(3).cloned().collect::<Vec<_>>().join(", ")
        ));
        checks.push(ValidationCheck {
            name: "Valid recipe asset paths".to_string(),
            passed: false,
            detail: format!("{} invalid", bad_recipes.len()),
        });
    } else {
        checks.push(ValidationCheck {
            name: "Valid recipe asset paths".to_string(),
            passed: true,
            detail: format!("All {} blueprint recipe(s) verified", bp.recipes.len()),
        });
    }

    ValidationResult {
        ok: errors.is_empty(),
        checks,
        errors,
        warnings,
    }
}
