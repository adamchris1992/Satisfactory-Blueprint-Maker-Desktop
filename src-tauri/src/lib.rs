pub mod calculator;
pub mod config_store;
pub mod embedded_resources;
pub mod generator;
pub mod parse_docs;
pub mod power_recipes;
pub mod sbp_format;
pub mod sbp_props;
pub mod template_tiler;
pub mod validator;

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::RwLock;
use tauri::State;

use calculator::{compute_production_plan, ProductionPlan};
use config_store::{
    find_blueprints_root, find_docs_path, load_config, resolve_data_dir, resolve_resources_dir,
    save_config,
};
use generator::{
    deploy_blueprint, generate_blueprint, generate_multi_level_blueprint,
    list_save_blueprint_folders, GenerateParams, GenerationOutput, MultiLevelOutput,
};
use parse_docs::{default_conveyor_belts, parse_docs, ConveyorBeltTier, Metadata, Recipe};
use power_recipes::get_power_recipes;
use sbp_props::init_template_meta;

pub struct AppState {
    pub data_dir: PathBuf,
    pub resources_dir: PathBuf,
    pub output_dir: PathBuf,
    pub metadata: RwLock<Metadata>,
    pub missing_docs: RwLock<bool>,
}

fn load_or_init_metadata(data_dir: &PathBuf, resources_dir: &PathBuf) -> (Metadata, bool) {
    let user_meta_path = data_dir.join("metadata.json");
    let bundled_meta_path = resources_dir.join("data").join("metadata.json");

    if user_meta_path.is_file() {
        if let Ok(text) = std::fs::read_to_string(&user_meta_path) {
            if let Ok(mut meta) = serde_json::from_str::<Metadata>(&text) {
                meta.recipes.extend(get_power_recipes());
                return (meta, false);
            }
        }
    }

    if let Some(docs) = find_docs_path(data_dir) {
        if let Ok(mut meta) = parse_docs(&docs, &user_meta_path) {
            meta.recipes.extend(get_power_recipes());
            return (meta, false);
        }
    }

    if bundled_meta_path.is_file() {
        if let Ok(text) = std::fs::read_to_string(&bundled_meta_path) {
            if let Ok(mut meta) = serde_json::from_str::<Metadata>(&text) {
                meta.recipes.extend(get_power_recipes());
                return (meta, false);
            }
        }
    }

    if let Ok(mut meta) = serde_json::from_str::<Metadata>(embedded_resources::BUNDLED_METADATA_JSON) {
        meta.recipes.extend(get_power_recipes());
        return (meta, false);
    }

    (
        Metadata {
            source: String::new(),
            conveyor_belts: default_conveyor_belts(),
            buildings: Vec::new(),
            building_recipes: Default::default(),
            items: Default::default(),
            recipes: get_power_recipes(),
        },
        true,
    )
}

#[derive(Serialize)]
pub struct MetadataResponse {
    pub recipes: Vec<Recipe>,
    pub conveyor_belts: Vec<ConveyorBeltTier>,
    pub output_dir: String,
    pub blueprints_dir: String,
    pub docs_path: String,
    pub save_folders: Vec<String>,
    pub default_save_folder: String,
    pub needs_setup: bool,
    pub missing_docs: bool,
    pub missing_blueprints: bool,
}

#[tauri::command]
async fn get_metadata(state: State<'_, AppState>) -> Result<MetadataResponse, String> {
    let bp_root = find_blueprints_root(&state.data_dir);
    let docs_path = find_docs_path(&state.data_dir);
    let folders = list_save_blueprint_folders(&state.data_dir);
    let missing_docs = *state.missing_docs.read().map_err(|e| e.to_string())?;
    let missing_bp = bp_root.is_none();
    let meta = state.metadata.read().map_err(|e| e.to_string())?;
    Ok(MetadataResponse {
        recipes: meta.recipes.clone(),
        conveyor_belts: meta.conveyor_belts.clone(),
        output_dir: state.output_dir.display().to_string(),
        blueprints_dir: bp_root.map(|p| p.display().to_string()).unwrap_or_default(),
        docs_path: docs_path.map(|p| p.display().to_string()).unwrap_or_default(),
        default_save_folder: folders.first().cloned().unwrap_or_default(),
        save_folders: folders,
        needs_setup: missing_docs || missing_bp,
        missing_docs,
        missing_blueprints: missing_bp,
    })
}

#[derive(Deserialize)]
pub struct PreviewRequest {
    pub recipe_class: String,
    #[serde(default = "default_mode")]
    pub mode: String,
    pub target_output_per_min: Option<f64>,
    pub machine_count: Option<usize>,
    #[serde(default = "default_clock")]
    pub clock_speed_pct: f64,
    #[serde(default)]
    pub linear_overclock: bool,
    pub max_belt_tier: Option<u32>,
    pub max_pipe_tier: Option<u32>,
}

fn default_mode() -> String {
    "target".to_string()
}
fn default_clock() -> f64 {
    100.0
}

#[tauri::command]
async fn preview_plan(
    state: State<'_, AppState>,
    req: PreviewRequest,
) -> Result<ProductionPlan, String> {
    let meta = state.metadata.read().map_err(|e| e.to_string())?;
    let recipe = meta
        .recipes
        .iter()
        .find(|r| r.class_name == req.recipe_class)
        .ok_or_else(|| format!("Recipe not found: {}", req.recipe_class))?;
    compute_production_plan(
        recipe,
        &meta.conveyor_belts,
        if req.mode == "target" {
            req.target_output_per_min
        } else {
            None
        },
        if req.mode == "machines" {
            req.machine_count
        } else {
            None
        },
        req.clock_speed_pct,
        req.linear_overclock,
        req.max_belt_tier,
        req.max_pipe_tier,
    )
}

#[tauri::command]
async fn generate_bp(
    state: State<'_, AppState>,
    req: GenerateParams,
) -> Result<GenerationOutput, String> {
    let machine_ref_dir = state.resources_dir.join("Machine_ref");
    let output_dir = state.output_dir.clone();
    let meta = state.metadata.read().map_err(|e| e.to_string())?.clone();
    tokio::task::spawn_blocking(move || {
        generate_blueprint(&machine_ref_dir, &output_dir, &meta, &req)
    })
    .await
    .map_err(|e| format!("Worker task error: {}", e))?
}

#[derive(Deserialize)]
pub struct MultiLevelRequest {
    #[serde(default = "default_ml_name")]
    pub blueprint_name: String,
    #[serde(default = "default_fstyle")]
    pub foundation_style: String,
    pub levels: Vec<GenerateParams>,
}

fn default_ml_name() -> String {
    "Multi-Level Tower".to_string()
}
fn default_fstyle() -> String {
    "ficsit".to_string()
}

#[tauri::command]
async fn generate_multilevel_bp(
    state: State<'_, AppState>,
    req: MultiLevelRequest,
) -> Result<MultiLevelOutput, String> {
    let machine_ref_dir = state.resources_dir.join("Machine_ref");
    let output_dir = state.output_dir.clone();
    let meta = state.metadata.read().map_err(|e| e.to_string())?.clone();
    tokio::task::spawn_blocking(move || {
        generate_multi_level_blueprint(
            &machine_ref_dir,
            &output_dir,
            &meta,
            &req.levels,
            &req.blueprint_name,
            &req.foundation_style,
        )
    })
    .await
    .map_err(|e| format!("Worker task error: {}", e))?
}

#[derive(Deserialize)]
pub struct DeployRequest {
    pub blueprint_name: String,
    pub save_folder: Option<String>,
}

#[derive(Serialize)]
pub struct DeployResponse {
    pub deployed_sbp: String,
    pub deployed_sbpcfg: String,
}

#[tauri::command]
async fn deploy_bp(
    state: State<'_, AppState>,
    req: DeployRequest,
) -> Result<DeployResponse, String> {
    let (dst_sbp, dst_cfg) = deploy_blueprint(
        &state.data_dir,
        &state.output_dir,
        &req.blueprint_name,
        req.save_folder.as_deref(),
    )?;
    Ok(DeployResponse {
        deployed_sbp: dst_sbp.display().to_string(),
        deployed_sbpcfg: dst_cfg.display().to_string(),
    })
}

#[tauri::command]
async fn browse_path(kind: String) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        if kind == "docs" {
            rfd::FileDialog::new()
                .set_title("Select Satisfactory en-US.json")
                .add_filter("JSON files", &["json"])
                .pick_file()
                .map(|p| p.display().to_string())
                .unwrap_or_default()
        } else {
            rfd::FileDialog::new()
                .set_title("Select Satisfactory blueprints folder (Saved/SaveGames/blueprints)")
                .pick_folder()
                .map(|p| p.display().to_string())
                .unwrap_or_default()
        }
    })
    .await
    .map_err(|e| format!("Dialog error: {}", e))
}

#[derive(Deserialize)]
pub struct ConfigUpdateRequest {
    pub blueprints_dir: Option<String>,
    pub docs_path: Option<String>,
}

#[derive(Serialize)]
pub struct ConfigUpdateResponse {
    pub ok: bool,
    pub needs_setup: bool,
}

#[tauri::command]
async fn save_user_config(
    state: State<'_, AppState>,
    req: ConfigUpdateRequest,
) -> Result<ConfigUpdateResponse, String> {
    let mut cfg = load_config(&state.data_dir);
    if let Some(bp_dir) = req.blueprints_dir.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
        let p = PathBuf::from(&bp_dir);
        if !p.is_dir() {
            return Err(format!("Blueprints folder not found: {}", bp_dir));
        }
        cfg.blueprints_dir = Some(bp_dir);
    }
    if let Some(dp) = req.docs_path.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
        let p = PathBuf::from(&dp);
        if !p.is_file() {
            return Err(format!("en-US.json file not found: {}", dp));
        }
        cfg.docs_path = Some(dp.clone());
        let out_meta = state.data_dir.join("metadata.json");
        parse_docs(&p, &out_meta)?;
    }
    save_config(&state.data_dir, &cfg)?;

    let (new_meta, missing_docs) = load_or_init_metadata(&state.data_dir, &state.resources_dir);
    *state.metadata.write().map_err(|e| e.to_string())? = new_meta;
    *state.missing_docs.write().map_err(|e| e.to_string())? = missing_docs;
    let missing_bp = find_blueprints_root(&state.data_dir).is_none();

    Ok(ConfigUpdateResponse {
        ok: true,
        needs_setup: missing_docs || missing_bp,
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let data_dir = resolve_data_dir();
    let resources_dir = resolve_resources_dir();
    let output_dir = data_dir.join("output");
    let _ = std::fs::create_dir_all(&output_dir);

    if let Err(e) = init_template_meta(&resources_dir.join("Machine_ref")) {
        eprintln!("Warning: init_template_meta: {}", e);
    }
    let (metadata, missing_docs) = load_or_init_metadata(&data_dir, &resources_dir);

    tauri::Builder::default()
        .manage(AppState {
            data_dir,
            resources_dir,
            output_dir,
            metadata: RwLock::new(metadata),
            missing_docs: RwLock::new(missing_docs),
        })
        .invoke_handler(tauri::generate_handler![
            get_metadata,
            preview_plan,
            generate_bp,
            generate_multilevel_bp,
            deploy_bp,
            browse_path,
            save_user_config,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Satisfactory Blueprint Maker");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sbp_format::BlueprintFile;

    #[test]
    fn test_sbp_roundtrip_and_generate() {
        let res_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join("resources");
        let machine_ref = res_dir.join("Machine_ref");
        init_template_meta(&machine_ref).unwrap();

        let smelter_bytes = std::fs::read(machine_ref.join("Smelter_ref.sbp")).unwrap();
        let bp = BlueprintFile::from_bytes(&smelter_bytes).unwrap();
        let re_bytes = bp.to_bytes().unwrap();
        let bp2 = BlueprintFile::from_bytes(&re_bytes).unwrap();
        assert_eq!(bp.headers.len(), bp2.headers.len());
        assert_eq!(bp.to_raw_body(), bp2.to_raw_body());

        let meta_text = std::fs::read_to_string(res_dir.join("data").join("metadata.json")).unwrap();
        let mut meta: Metadata = serde_json::from_str(&meta_text).unwrap();
        meta.recipes.extend(get_power_recipes());

        let rec = meta
            .recipes
            .iter()
            .find(|r| r.class_name == "Recipe_IronPlate_C")
            .unwrap();
        let p_under =
            compute_production_plan(rec, &meta.conveyor_belts, None, Some(1), 50.0, true, None, None)
                .unwrap();
        let p_van =
            compute_production_plan(rec, &meta.conveyor_belts, None, Some(1), 50.0, false, None, None)
                .unwrap();
        assert_eq!(p_under.power_per_machine_mw, p_van.power_per_machine_mw);

        let p_over = compute_production_plan(
            rec,
            &meta.conveyor_belts,
            None,
            Some(1),
            250.0,
            true,
            None,
            None,
        )
        .unwrap();
        assert_eq!(p_over.power_per_machine_mw, 10.0);

        let out_dir = std::env::temp_dir().join("sbm_rust_test_out");
        let _ = std::fs::remove_dir_all(&out_dir);
        let gen_res = generate_blueprint(
            &machine_ref,
            &out_dir,
            &meta,
            &GenerateParams {
                recipe_class: "Recipe_IronPlate_C".to_string(),
                blueprint_name: "RustTest".to_string(),
                mode: "target".to_string(),
                target_output_per_min: Some(120.0),
                machine_count: None,
                clock_speed_pct: 100.0,
                reverse_inputs: false,
                reverse_outputs: false,
                linear_overclock: true,
                max_belt_tier: None,
                max_pipe_tier: None,
                foundation_style: Some("ficsit".to_string()),
                lanes: 1,
            },
        )
        .unwrap();
        assert!(gen_res.validation.ok);
        assert!(PathBuf::from(&gen_res.sbp_path).is_file());
        assert!(PathBuf::from(&gen_res.sbpcfg_path).is_file());

        // Verify every supported building class (all 11 factory machines + 4 power generators)
        let test_buildings = [
            "Build_SmelterMk1_C",
            "Build_ConstructorMk1_C",
            "Build_FoundryMk1_C",
            "Build_AssemblerMk1_C",
            "Build_ManufacturerMk1_C",
            "Build_Packager_C",
            "Build_OilRefinery_C",
            "Build_Blender_C",
            "Build_HadronCollider_C",
            "Build_Converter_C",
            "Build_QuantumEncoder_C",
            "Build_GeneratorBiomass_Automated_C",
            "Build_GeneratorCoal_C",
            "Build_GeneratorFuel_C",
            "Build_GeneratorNuclear_C",
        ];
        for b_cls in test_buildings {
            let rec = meta
                .recipes
                .iter()
                .find(|r| r.building_class == b_cls)
                .unwrap_or_else(|| panic!("No recipe found for {}", b_cls));
            let res = generate_blueprint(
                &machine_ref,
                &out_dir,
                &meta,
                &GenerateParams {
                    recipe_class: rec.class_name.clone(),
                    blueprint_name: format!("Test_{}", b_cls),
                    mode: "machines".to_string(),
                    target_output_per_min: None,
                    machine_count: Some(3),
                    clock_speed_pct: 100.0,
                    reverse_inputs: false,
                    reverse_outputs: false,
                    linear_overclock: false,
                    max_belt_tier: None,
                    max_pipe_tier: None,
                    foundation_style: Some("ficsit".to_string()),
                    lanes: 1,
                },
            )
            .unwrap_or_else(|e| panic!("{} ({}) failed: {}", b_cls, rec.name, e));
            assert!(res.validation.ok, "{} validation failed", b_cls);
        }

        let _ = std::fs::remove_dir_all(&out_dir);
    }
}
