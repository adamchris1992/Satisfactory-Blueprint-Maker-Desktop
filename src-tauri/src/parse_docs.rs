use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ConveyorBeltTier {
    pub tier: u32,
    pub name: String,
    pub capacity: f64,
    pub class_name: String,
    pub asset_path: String,
    pub recipe_path: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ItemInfo {
    pub class_name: String,
    pub name: String,
    pub form: String,
    pub stack_size: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ItemCost {
    pub item_path: String,
    pub amount: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BuildingInfo {
    pub class_name: String,
    pub asset_path: String,
    pub name: String,
    pub power_mw: f64,
    pub power_exponent: f64,
    pub variable_power: bool,
    pub build_recipe_path: Option<String>,
    pub build_cost: Vec<ItemCost>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BuildingRecipe {
    pub recipe_path: String,
    pub class_name: String,
    pub name: String,
    pub products: Vec<String>,
    pub costs: Vec<ItemCost>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ItemFlow {
    pub item_path: String,
    pub class_name: String,
    pub name: String,
    pub form: String,
    pub amount: f64,
    pub raw_amount: i64,
    pub rate_per_min: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Recipe {
    pub class_name: String,
    pub asset_path: String,
    pub name: String,
    #[serde(default)]
    pub is_alternate: bool,
    #[serde(default)]
    pub is_power: bool,
    pub duration_sec: f64,
    pub building_class: String,
    pub building_path: String,
    pub building_name: String,
    pub power_mw: f64,
    pub power_exponent: f64,
    pub ingredients: Vec<ItemFlow>,
    pub products: Vec<ItemFlow>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Metadata {
    #[serde(default)]
    pub source: String,
    pub conveyor_belts: Vec<ConveyorBeltTier>,
    #[serde(default)]
    pub buildings: Vec<BuildingInfo>,
    #[serde(default)]
    pub building_recipes: HashMap<String, BuildingRecipe>,
    #[serde(default)]
    pub items: HashMap<String, ItemInfo>,
    pub recipes: Vec<Recipe>,
}

pub fn default_conveyor_belts() -> Vec<ConveyorBeltTier> {
    vec![
        ConveyorBeltTier {
            tier: 1,
            name: "Conveyor Belt Mk.1".to_string(),
            capacity: 60.0,
            class_name: "Build_ConveyorBeltMk1_C".to_string(),
            asset_path: "/Game/FactoryGame/Buildable/Factory/ConveyorBeltMk1/Build_ConveyorBeltMk1.Build_ConveyorBeltMk1_C".to_string(),
            recipe_path: "/Game/FactoryGame/Recipes/Buildings/Recipe_ConveyorBeltMk1.Recipe_ConveyorBeltMk1_C".to_string(),
        },
        ConveyorBeltTier {
            tier: 2,
            name: "Conveyor Belt Mk.2".to_string(),
            capacity: 120.0,
            class_name: "Build_ConveyorBeltMk2_C".to_string(),
            asset_path: "/Game/FactoryGame/Buildable/Factory/ConveyorBeltMk2/Build_ConveyorBeltMk2.Build_ConveyorBeltMk2_C".to_string(),
            recipe_path: "/Game/FactoryGame/Recipes/Buildings/Recipe_ConveyorBeltMk2.Recipe_ConveyorBeltMk2_C".to_string(),
        },
        ConveyorBeltTier {
            tier: 3,
            name: "Conveyor Belt Mk.3".to_string(),
            capacity: 270.0,
            class_name: "Build_ConveyorBeltMk3_C".to_string(),
            asset_path: "/Game/FactoryGame/Buildable/Factory/ConveyorBeltMk3/Build_ConveyorBeltMk3.Build_ConveyorBeltMk3_C".to_string(),
            recipe_path: "/Game/FactoryGame/Recipes/Buildings/Recipe_ConveyorBeltMk3.Recipe_ConveyorBeltMk3_C".to_string(),
        },
        ConveyorBeltTier {
            tier: 4,
            name: "Conveyor Belt Mk.4".to_string(),
            capacity: 480.0,
            class_name: "Build_ConveyorBeltMk4_C".to_string(),
            asset_path: "/Game/FactoryGame/Buildable/Factory/ConveyorBeltMk4/Build_ConveyorBeltMk4.Build_ConveyorBeltMk4_C".to_string(),
            recipe_path: "/Game/FactoryGame/Recipes/Buildings/Recipe_ConveyorBeltMk4.Recipe_ConveyorBeltMk4_C".to_string(),
        },
        ConveyorBeltTier {
            tier: 5,
            name: "Conveyor Belt Mk.5".to_string(),
            capacity: 780.0,
            class_name: "Build_ConveyorBeltMk5_C".to_string(),
            asset_path: "/Game/FactoryGame/Buildable/Factory/ConveyorBeltMk5/Build_ConveyorBeltMk5.Build_ConveyorBeltMk5_C".to_string(),
            recipe_path: "/Game/FactoryGame/Recipes/Buildings/Recipe_ConveyorBeltMk5.Recipe_ConveyorBeltMk5_C".to_string(),
        },
        ConveyorBeltTier {
            tier: 6,
            name: "Conveyor Belt Mk.6".to_string(),
            capacity: 1200.0,
            class_name: "Build_ConveyorBeltMk6_C".to_string(),
            asset_path: "/Game/FactoryGame/Buildable/Factory/ConveyorBeltMk6/Build_ConveyorBeltMk6.Build_ConveyorBeltMk6_C".to_string(),
            recipe_path: "/Game/FactoryGame/Recipes/Buildings/Recipe_ConveyorBeltMk6.Recipe_ConveyorBeltMk6_C".to_string(),
        },
    ]
}

fn decode_docs_json(bytes: &[u8]) -> Result<String, String> {
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let u16s: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16(&u16s).map_err(|e| format!("UTF-16LE decode error: {}", e))
    } else if bytes.starts_with(&[0xFE, 0xFF]) {
        let u16s: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16(&u16s).map_err(|e| format!("UTF-16BE decode error: {}", e))
    } else if bytes.len() >= 2 && bytes[1] == 0 {
        let u16s: Vec<u16> = bytes
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16(&u16s).map_err(|e| format!("UTF-16LE decode error: {}", e))
    } else {
        String::from_utf8(bytes.to_vec()).map_err(|e| format!("UTF-8 decode error: {}", e))
    }
}

fn strip_full_name(s: &str) -> String {
    if let Some((_, rest)) = s.split_once(' ') {
        rest.to_string()
    } else {
        s.to_string()
    }
}

pub fn parse_docs(docs_path: &Path, output_path: &Path) -> Result<Metadata, String> {
    let raw_bytes = std::fs::read(docs_path)
        .map_err(|e| format!("Failed to read {}: {}", docs_path.display(), e))?;
    let text = decode_docs_json(&raw_bytes)?;
    let sections: Vec<Value> =
        serde_json::from_str(&text).map_err(|e| format!("Invalid Docs JSON: {}", e))?;

    let mut by_nc: HashMap<String, Vec<Value>> = HashMap::new();
    for sec in sections {
        let nc = sec
            .get("NativeClass")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim_end_matches('\'')
            .rsplit('.')
            .next()
            .unwrap_or("")
            .to_string();
        if let Some(classes) = sec.get("Classes").and_then(|v| v.as_array()) {
            by_nc.entry(nc).or_default().extend(classes.iter().cloned());
        }
    }

    let item_classes = [
        "FGItemDescriptor",
        "FGResourceDescriptor",
        "FGItemDescriptorBiomass",
        "FGItemDescriptorNuclearFuel",
        "FGItemDescriptorPowerBoosterFuel",
        "FGPowerShardDescriptor",
        "FGConsumableDescriptor",
        "FGEquipmentDescriptor",
        "FGAmmoTypeProjectile",
        "FGAmmoTypeSpreadshot",
        "FGAmmoTypeInstantHit",
    ];
    let mut items_by_class: HashMap<String, ItemInfo> = HashMap::new();
    for nc in item_classes {
        if let Some(entries) = by_nc.get(nc) {
            for entry in entries {
                let cls_name = entry
                    .get("ClassName")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                if cls_name.is_empty() {
                    continue;
                }
                let name = entry
                    .get("mDisplayName")
                    .and_then(|v| v.as_str())
                    .unwrap_or(&cls_name)
                    .to_string();
                let form = entry
                    .get("mForm")
                    .and_then(|v| v.as_str())
                    .unwrap_or("RF_SOLID")
                    .to_string();
                let stack_size = entry
                    .get("mStackSize")
                    .and_then(|v| v.as_str())
                    .unwrap_or("SS_MEDIUM")
                    .to_string();
                items_by_class.insert(
                    cls_name.clone(),
                    ItemInfo {
                        class_name: cls_name,
                        name,
                        form,
                        stack_size,
                    },
                );
            }
        }
    }

    let mut buildings_by_path: HashMap<String, BuildingInfo> = HashMap::new();
    for nc in ["FGBuildableManufacturer", "FGBuildableManufacturerVariablePower"] {
        if let Some(entries) = by_nc.get(nc) {
            for entry in entries {
                let class_name = entry
                    .get("ClassName")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let mut fn_path = strip_full_name(
                    entry.get("FullName").and_then(|v| v.as_str()).unwrap_or(""),
                );
                if fn_path.is_empty() && !class_name.is_empty() {
                    let folder = class_name
                        .strip_prefix("Build_")
                        .unwrap_or(&class_name)
                        .strip_suffix("_C")
                        .unwrap_or(&class_name);
                    let stem = class_name.strip_suffix("_C").unwrap_or(&class_name);
                    fn_path = format!("/Game/FactoryGame/Buildable/Factory/{folder}/{stem}.{class_name}");
                }
                let power_mw: f64 = entry
                    .get("mPowerConsumption")
                    .and_then(|v| v.as_str())
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0.0);
                let power_exponent: f64 = entry
                    .get("mPowerConsumptionExponent")
                    .and_then(|v| v.as_str())
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(1.321929);
                let name = entry
                    .get("mDisplayName")
                    .and_then(|v| v.as_str())
                    .unwrap_or(&class_name)
                    .to_string();
                buildings_by_path.insert(
                    fn_path.clone(),
                    BuildingInfo {
                        class_name,
                        asset_path: fn_path,
                        name,
                        power_mw,
                        power_exponent,
                        variable_power: nc == "FGBuildableManufacturerVariablePower",
                        build_recipe_path: None,
                        build_cost: Vec::new(),
                    },
                );
            }
        }
    }

    let item_pair_re = Regex::new(r#"ItemClass="[^"]*?'([^']+)'"\s*,\s*Amount=(\d+)"#).unwrap();
    let quoted_re = Regex::new(r#""([^"]+)""#).unwrap();

    let all_recipes_raw = by_nc.get("FGRecipe").cloned().unwrap_or_default();
    let mut building_recipes: HashMap<String, BuildingRecipe> = HashMap::new();

    for entry in &all_recipes_raw {
        let produced_in = entry.get("mProducedIn").and_then(|v| v.as_str()).unwrap_or("");
        if produced_in.contains("BP_BuildGun") || produced_in.contains("BuildGun") {
            let recipe_path =
                strip_full_name(entry.get("FullName").and_then(|v| v.as_str()).unwrap_or(""));
            let prod_raw = entry.get("mProduct").and_then(|v| v.as_str()).unwrap_or("");
            let ing_raw = entry.get("mIngredients").and_then(|v| v.as_str()).unwrap_or("");
            let products = item_pair_re
                .captures_iter(prod_raw)
                .map(|c| c[1].to_string())
                .collect();
            let costs = item_pair_re
                .captures_iter(ing_raw)
                .map(|c| ItemCost {
                    item_path: c[1].to_string(),
                    amount: c[2].parse().unwrap_or(1),
                })
                .collect();
            building_recipes.insert(
                recipe_path.clone(),
                BuildingRecipe {
                    recipe_path,
                    class_name: entry.get("ClassName").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    name: entry.get("mDisplayName").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    products,
                    costs,
                },
            );
        }
    }

    for b in buildings_by_path.values_mut() {
        for (r_path, r_info) in &building_recipes {
            if r_info.name == b.name {
                b.build_recipe_path = Some(r_path.clone());
                b.build_cost = r_info.costs.clone();
                break;
            }
        }
    }

    let parse_flows = |raw: &str, dur: f64| -> Vec<ItemFlow> {
        if raw.is_empty() || dur <= 0.0 {
            return Vec::new();
        }
        item_pair_re
            .captures_iter(raw)
            .map(|c| {
                let asset_path = c[1].to_string();
                let raw_amt: i64 = c[2].parse().unwrap_or(0);
                let cls_name = asset_path.rsplit('.').next().unwrap_or("").to_string();
                let info = items_by_class.get(&cls_name);
                let form = info.map(|i| i.form.clone()).unwrap_or_else(|| "RF_SOLID".to_string());
                let name = info.map(|i| i.name.clone()).unwrap_or_else(|| cls_name.clone());
                let eff_amt = if form == "RF_LIQUID" || form == "RF_GAS" {
                    raw_amt as f64 / 1000.0
                } else {
                    raw_amt as f64
                };
                let rate = ((eff_amt * (60.0 / dur)) * 10000.0).round() / 10000.0;
                ItemFlow {
                    item_path: asset_path,
                    class_name: cls_name,
                    name,
                    form,
                    amount: eff_amt,
                    raw_amount: raw_amt,
                    rate_per_min: rate,
                }
            })
            .collect()
    };

    let mut recipes: Vec<Recipe> = Vec::new();
    for entry in &all_recipes_raw {
        let produced_in = entry.get("mProducedIn").and_then(|v| v.as_str()).unwrap_or("");
        let factory_producers: Vec<String> = quoted_re
            .captures_iter(produced_in)
            .map(|c| c[1].to_string())
            .filter(|p| buildings_by_path.contains_key(p))
            .collect();
        if factory_producers.is_empty() {
            continue;
        }
        let duration: f64 = entry
            .get("mManufactoringDuration")
            .and_then(|v| v.as_str())
            .and_then(|s| s.parse().ok())
            .unwrap_or(0.0);
        if duration <= 0.0 {
            continue;
        }
        let recipe_path =
            strip_full_name(entry.get("FullName").and_then(|v| v.as_str()).unwrap_or(""));
        let ingredients = parse_flows(
            entry.get("mIngredients").and_then(|v| v.as_str()).unwrap_or(""),
            duration,
        );
        let products = parse_flows(
            entry.get("mProduct").and_then(|v| v.as_str()).unwrap_or(""),
            duration,
        );
        if products.is_empty() {
            continue;
        }
        let primary_bldg_path = &factory_producers[0];
        let bldg = &buildings_by_path[primary_bldg_path];
        let var_const: f64 = entry
            .get("mVariablePowerConsumptionConstant")
            .and_then(|v| v.as_str())
            .and_then(|s| s.parse().ok())
            .unwrap_or(0.0);
        let var_factor: f64 = entry
            .get("mVariablePowerConsumptionFactor")
            .and_then(|v| v.as_str())
            .and_then(|s| s.parse().ok())
            .unwrap_or(0.0);
        let avg_power = if bldg.variable_power {
            var_const + var_factor * 0.5
        } else {
            bldg.power_mw
        };
        let cls_name = entry
            .get("ClassName")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let name = entry
            .get("mDisplayName")
            .and_then(|v| v.as_str())
            .unwrap_or(&cls_name)
            .to_string();
        let is_alt = cls_name.contains("Alternate") || name.starts_with("Alternate:");

        recipes.push(Recipe {
            class_name: cls_name,
            asset_path: recipe_path,
            name,
            is_alternate: is_alt,
            is_power: false,
            duration_sec: duration,
            building_class: bldg.class_name.clone(),
            building_path: primary_bldg_path.clone(),
            building_name: bldg.name.clone(),
            power_mw: avg_power,
            power_exponent: bldg.power_exponent,
            ingredients,
            products,
        });
    }

    recipes.sort_by(|a, b| a.is_alternate.cmp(&b.is_alternate).then_with(|| a.name.cmp(&b.name)));

    let dataset = Metadata {
        source: docs_path.display().to_string(),
        conveyor_belts: default_conveyor_belts(),
        buildings: buildings_by_path.into_values().collect(),
        building_recipes,
        items: items_by_class,
        recipes,
    };

    if let Some(parent) = output_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create metadata dir: {}", e))?;
    }
    let json_text = serde_json::to_string_pretty(&dataset)
        .map_err(|e| format!("Failed to serialize metadata: {}", e))?;
    std::fs::write(output_path, json_text)
        .map_err(|e| format!("Failed to write {}: {}", output_path.display(), e))?;

    Ok(dataset)
}
