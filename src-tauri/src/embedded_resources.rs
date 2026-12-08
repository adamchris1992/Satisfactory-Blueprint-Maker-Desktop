use std::path::Path;

pub const BUNDLED_METADATA_JSON: &str = include_str!("../../resources/data/metadata.json");

pub fn embedded_machine_ref(filename: &str) -> Option<&'static [u8]> {
    match filename {
        "Asphalt_Foundation_ref.sbp" => Some(include_bytes!("../../resources/Machine_ref/Asphalt_Foundation_ref.sbp")),
        "Assembler_ref.sbp" => Some(include_bytes!("../../resources/Machine_ref/Assembler_ref.sbp")),
        "Biomass_Burner_ref.sbp" => Some(include_bytes!("../../resources/Machine_ref/Biomass_Burner_ref.sbp")),
        "Blender_ref.sbp" => Some(include_bytes!("../../resources/Machine_ref/Blender_ref.sbp")),
        "Coal-Powered_Generator_ref.sbp" => Some(include_bytes!("../../resources/Machine_ref/Coal-Powered_Generator_ref.sbp")),
        "Coated_Concrete_Foundation_ref.sbp" => Some(include_bytes!("../../resources/Machine_ref/Coated_Concrete_Foundation_ref.sbp")),
        "Concrete_Foundation_ref.sbp" => Some(include_bytes!("../../resources/Machine_ref/Concrete_Foundation_ref.sbp")),
        "Constructor_ref.sbp" => Some(include_bytes!("../../resources/Machine_ref/Constructor_ref.sbp")),
        "Converter_ref.sbp" => Some(include_bytes!("../../resources/Machine_ref/Converter_ref.sbp")),
        "FICSIT_Foundation_ref.sbp" => Some(include_bytes!("../../resources/Machine_ref/FICSIT_Foundation_ref.sbp")),
        "Foundry_ref.sbp" => Some(include_bytes!("../../resources/Machine_ref/Foundry_ref.sbp")),
        "Fuel-Powered_Generator_ref.sbp" => Some(include_bytes!("../../resources/Machine_ref/Fuel-Powered_Generator_ref.sbp")),
        "Grip_Metal_Foundation_ref.sbp" => Some(include_bytes!("../../resources/Machine_ref/Grip_Metal_Foundation_ref.sbp")),
        "Manufacturer_ref.sbp" => Some(include_bytes!("../../resources/Machine_ref/Manufacturer_ref.sbp")),
        "Nuclear_Power_Plant_ref.sbp" => Some(include_bytes!("../../resources/Machine_ref/Nuclear_Power_Plant_ref.sbp")),
        "Packager_ref.sbp" => Some(include_bytes!("../../resources/Machine_ref/Packager_ref.sbp")),
        "Particle_accelerator_ref.sbp" => Some(include_bytes!("../../resources/Machine_ref/Particle_accelerator_ref.sbp")),
        "Quantum_Encoder_ref.sbp" => Some(include_bytes!("../../resources/Machine_ref/Quantum_Encoder_ref.sbp")),
        "Refinery_ref.sbp" => Some(include_bytes!("../../resources/Machine_ref/Refinery_ref.sbp")),
        "Smelter_ref.sbp" => Some(include_bytes!("../../resources/Machine_ref/Smelter_ref.sbp")),
        _ => None,
    }
}

pub fn load_machine_ref_bytes(machine_ref_dir: &Path, filename: &str) -> Result<Vec<u8>, String> {
    let disk_path = machine_ref_dir.join(filename);
    if disk_path.is_file() {
        return std::fs::read(&disk_path)
            .map_err(|e| format!("Failed to read {}: {}", disk_path.display(), e));
    }
    embedded_machine_ref(filename)
        .map(|b| b.to_vec())
        .ok_or_else(|| format!("Template not found: {}", filename))
}
