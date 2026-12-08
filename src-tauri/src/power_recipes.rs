use crate::parse_docs::{ItemFlow, Recipe};

pub fn get_power_recipes() -> Vec<Recipe> {
    let entries: Vec<(&str, &str, &str, &str, f64, &str, &str, f64, f64)> = vec![
        ("Power_Biomass_SolidBiofuel", "Biomass Burner (Solid Biofuel)", "Build_GeneratorBiomass_Automated_C", "Biomass Burner (30 MW)", 30.0, "Solid Biofuel", "RF_SOLID", 4.0, 0.0),
        ("Power_Biomass_Biomass", "Biomass Burner (Biomass)", "Build_GeneratorBiomass_Automated_C", "Biomass Burner (30 MW)", 30.0, "Biomass", "RF_SOLID", 10.0, 0.0),
        ("Power_Coal_Coal", "Coal Generator (Coal)", "Build_GeneratorCoal_C", "Coal-Powered Generator (75 MW)", 75.0, "Coal", "RF_SOLID", 15.0, 45.0),
        ("Power_Coal_Compacted", "Coal Generator (Compacted Coal)", "Build_GeneratorCoal_C", "Coal-Powered Generator (75 MW)", 75.0, "Compacted Coal", "RF_SOLID", 7.1429, 45.0),
        ("Power_Coal_PetCoke", "Coal Generator (Petroleum Coke)", "Build_GeneratorCoal_C", "Coal-Powered Generator (75 MW)", 75.0, "Petroleum Coke", "RF_SOLID", 25.0, 45.0),
        ("Power_Fuel_Fuel", "Fuel Generator (Fuel)", "Build_GeneratorFuel_C", "Fuel-Powered Generator (250 MW)", 250.0, "Fuel", "RF_LIQUID", 20.0, 0.0),
        ("Power_Fuel_Turbofuel", "Fuel Generator (Turbofuel)", "Build_GeneratorFuel_C", "Fuel-Powered Generator (250 MW)", 250.0, "Turbofuel", "RF_LIQUID", 7.5, 0.0),
        ("Power_Fuel_RocketFuel", "Fuel Generator (Rocket Fuel)", "Build_GeneratorFuel_C", "Fuel-Powered Generator (250 MW)", 250.0, "Rocket Fuel", "RF_GAS", 4.1667, 0.0),
        ("Power_Fuel_IonizedFuel", "Fuel Generator (Ionized Fuel)", "Build_GeneratorFuel_C", "Fuel-Powered Generator (250 MW)", 250.0, "Ionized Fuel", "RF_GAS", 3.0, 0.0),
        ("Power_Nuclear_Uranium", "Nuclear Power Plant (Uranium Fuel Rod)", "Build_GeneratorNuclear_C", "Nuclear Power Plant (2500 MW)", 2500.0, "Uranium Fuel Rod", "RF_SOLID", 0.2, 240.0),
        ("Power_Nuclear_Plutonium", "Nuclear Power Plant (Plutonium Fuel Rod)", "Build_GeneratorNuclear_C", "Nuclear Power Plant (2500 MW)", 2500.0, "Plutonium Fuel Rod", "RF_SOLID", 0.1, 240.0),
        ("Power_Nuclear_Ficsonium", "Nuclear Power Plant (Ficsonium Fuel Rod)", "Build_GeneratorNuclear_C", "Nuclear Power Plant (2500 MW)", 2500.0, "Ficsonium Fuel Rod", "RF_SOLID", 1.0, 240.0),
    ];

    entries
        .into_iter()
        .map(|(cid, name, b_cls, b_name, mw, fuel_name, fuel_form, fuel_rate, water_rate)| {
            let mut ingredients = vec![ItemFlow {
                item_path: String::new(),
                class_name: fuel_name.replace(' ', ""),
                name: fuel_name.to_string(),
                form: fuel_form.to_string(),
                amount: fuel_rate,
                raw_amount: fuel_rate as i64,
                rate_per_min: fuel_rate,
            }];
            if water_rate > 0.0 {
                ingredients.push(ItemFlow {
                    item_path: String::new(),
                    class_name: "Desc_Water_C".to_string(),
                    name: "Water".to_string(),
                    form: "RF_LIQUID".to_string(),
                    amount: water_rate,
                    raw_amount: water_rate as i64,
                    rate_per_min: water_rate,
                });
            }
            Recipe {
                class_name: cid.to_string(),
                asset_path: cid.to_string(),
                name: name.to_string(),
                is_alternate: false,
                is_power: true,
                duration_sec: 60.0,
                building_class: b_cls.to_string(),
                building_path: String::new(),
                building_name: b_name.to_string(),
                power_mw: mw,
                power_exponent: 1.0,
                ingredients,
                products: vec![ItemFlow {
                    item_path: String::new(),
                    class_name: "PowerMW".to_string(),
                    name: "Power (MW)".to_string(),
                    form: "POWER_MW".to_string(),
                    amount: mw,
                    raw_amount: mw as i64,
                    rate_per_min: mw,
                }],
            }
        })
        .collect()
}
