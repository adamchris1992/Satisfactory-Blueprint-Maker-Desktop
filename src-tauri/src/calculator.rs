use serde::{Deserialize, Serialize};

use crate::parse_docs::{ConveyorBeltTier, ItemFlow, Recipe};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PipeTier {
    pub tier: u32,
    pub name: String,
    pub capacity: f64,
}

pub fn pipeline_tiers() -> Vec<PipeTier> {
    vec![
        PipeTier {
            tier: 1,
            name: "Pipeline Mk.1".to_string(),
            capacity: 300.0,
        },
        PipeTier {
            tier: 2,
            name: "Pipeline Mk.2".to_string(),
            capacity: 600.0,
        },
    ]
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlannedItemFlow {
    pub item_path: String,
    pub class_name: String,
    pub name: String,
    pub form: String,
    pub amount: f64,
    pub raw_amount: i64,
    pub rate_per_min: f64,
    pub total_rate_per_min: f64,
    pub per_machine_rate_per_min: f64,
}

impl PlannedItemFlow {
    fn from_item(item: &ItemFlow, scale: f64, clock_pct: f64) -> Self {
        let total = ((item.rate_per_min * scale) * 10000.0).round() / 10000.0;
        let per_m = ((item.rate_per_min * (clock_pct / 100.0)) * 10000.0).round() / 10000.0;
        Self {
            item_path: item.item_path.clone(),
            class_name: item.class_name.clone(),
            name: item.name.clone(),
            form: item.form.clone(),
            amount: item.amount,
            raw_amount: item.raw_amount,
            rate_per_min: item.rate_per_min,
            total_rate_per_min: total,
            per_machine_rate_per_min: per_m,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProductionPlan {
    pub recipe: Recipe,
    pub machine_count: usize,
    pub clock_speed_pct: f64,
    pub total_output_per_min: f64,
    pub outputs: Vec<PlannedItemFlow>,
    pub inputs: Vec<PlannedItemFlow>,
    pub peak_solid_flow_per_min: f64,
    pub recommended_belt: ConveyorBeltTier,
    pub belt_exceeds_max: bool,
    pub peak_fluid_flow_per_min: f64,
    pub recommended_pipe: Option<PipeTier>,
    pub pipe_exceeds_max: bool,
    pub power_per_machine_mw: f64,
    pub total_power_mw: f64,
    pub was_capped: bool,
    pub cap_reason: String,
    pub max_output_for_caps: Option<f64>,
}

pub fn select_belt_tier(flow_per_min: f64, belts: &[ConveyorBeltTier]) -> (ConveyorBeltTier, bool) {
    let mut sorted = belts.to_vec();
    sorted.sort_by(|a, b| a.capacity.partial_cmp(&b.capacity).unwrap());
    for b in &sorted {
        if b.capacity >= flow_per_min - 1e-6 {
            return (b.clone(), false);
        }
    }
    (sorted.last().unwrap().clone(), true)
}

pub fn select_pipe_tier(flow_per_min: f64) -> (Option<PipeTier>, bool) {
    if flow_per_min <= 1e-6 {
        return (None, false);
    }
    let tiers = pipeline_tiers();
    for p in &tiers {
        if p.capacity >= flow_per_min - 1e-6 {
            return (Some(p.clone()), false);
        }
    }
    (tiers.last().cloned(), true)
}

#[allow(clippy::too_many_arguments)]
pub fn compute_production_plan(
    recipe: &Recipe,
    belts: &[ConveyorBeltTier],
    target_output_per_min: Option<f64>,
    machine_count: Option<usize>,
    clock_speed_pct: f64,
    linear_overclock: bool,
    max_belt_tier: Option<u32>,
    max_pipe_tier: Option<u32>,
) -> Result<ProductionPlan, String> {
    let primary_out = recipe
        .products
        .first()
        .ok_or_else(|| format!("Recipe {} has no products", recipe.name))?;
    let base_out_rate = primary_out.rate_per_min;
    if base_out_rate <= 0.0 {
        return Err(format!("Recipe {} has non-positive base output rate", recipe.name));
    }

    let mut count: usize;
    let mut clock: f64;
    if let Some(target) = target_output_per_min.filter(|&t| t > 0.0) {
        let cap_clock = clock_speed_pct.clamp(1.0, 250.0);
        let max_per_machine = base_out_rate * (cap_clock / 100.0);
        count = ((target - 1e-9) / max_per_machine).ceil().max(1.0) as usize;
        let raw_clock = (target / (count as f64 * base_out_rate)) * 100.0;
        clock = ((raw_clock * 10000.0).round() / 10000.0).clamp(1.0, 250.0);
    } else {
        count = machine_count.unwrap_or(1).max(1);
        clock = clock_speed_pct.clamp(1.0, 250.0);
    }
    let mut scale = count as f64 * (clock / 100.0);

    let max_belt_cap = if let Some(tier) = max_belt_tier {
        belts
            .iter()
            .find(|b| b.tier == tier)
            .map(|b| b.capacity)
            .unwrap_or_else(|| belts.iter().map(|b| b.capacity).fold(0.0, f64::max))
    } else {
        belts.iter().map(|b| b.capacity).fold(0.0, f64::max)
    };

    let pipes = pipeline_tiers();
    let max_pipe_cap = if let Some(tier) = max_pipe_tier {
        pipes
            .iter()
            .find(|p| p.tier == tier)
            .map(|p| p.capacity)
            .unwrap_or_else(|| pipes.last().unwrap().capacity)
    } else {
        pipes.last().unwrap().capacity
    };

    let mut max_scale = f64::INFINITY;
    let mut bottleneck_desc = String::new();
    let mut bottleneck_limit = 0.0;
    let mut bottleneck_unit = String::new();
    let mut bottleneck_rate = 0.0;

    for item in recipe.ingredients.iter().chain(recipe.products.iter()) {
        let r100 = item.rate_per_min;
        if r100 <= 0.0 {
            continue;
        }
        let (limit, unit) = match item.form.as_str() {
            "RF_SOLID" => {
                let t = max_belt_tier.unwrap_or(6);
                (max_belt_cap, format!("/min (Mk.{} Belt cap)", t))
            }
            "RF_LIQUID" | "RF_GAS" => {
                let t = max_pipe_tier.unwrap_or(2);
                (max_pipe_cap, format!(" m³/min (Pipeline Mk.{} cap)", t))
            }
            _ => continue,
        };
        let s_lim = limit / r100;
        if s_lim < max_scale {
            max_scale = s_lim;
            bottleneck_desc = item.name.clone();
            bottleneck_limit = limit;
            bottleneck_unit = unit;
            bottleneck_rate = r100;
        }
    }

    let max_output_for_caps = if max_scale.is_finite() {
        Some(((max_scale * base_out_rate) * 10000.0).round() / 10000.0)
    } else {
        None
    };

    let mut was_capped = false;
    let mut cap_reason = String::new();
    if scale > max_scale + 1e-6 {
        was_capped = true;
        let req_flow = bottleneck_rate * scale;
        let capped_out = ((max_scale * base_out_rate) * 100.0).round() / 100.0;
        let unit_out = if recipe.is_power { "MW" } else { "/min" };
        cap_reason = format!(
            "{} flow ({:.1}) exceeded {:.0}{}. Capped output to {:.2} {}.",
            bottleneck_desc, req_flow, bottleneck_limit, bottleneck_unit, capped_out, unit_out
        );
        if target_output_per_min.filter(|&t| t > 0.0).is_some() {
            let cap_clock = clock_speed_pct.clamp(1.0, 250.0);
            let max_per_machine = base_out_rate * (cap_clock / 100.0);
            let capped_target = max_scale * base_out_rate;
            count = ((capped_target - 1e-9) / max_per_machine).ceil().max(1.0) as usize;
            let raw_clock = (capped_target / (count as f64 * base_out_rate)) * 100.0;
            clock = ((raw_clock * 10000.0).round() / 10000.0).clamp(1.0, 250.0);
        } else {
            let per_m = clock / 100.0;
            if max_scale >= per_m {
                count = (max_scale / per_m + 1e-9).floor().max(1.0) as usize;
            } else {
                count = 1;
                clock = ((max_scale * 1000000.0).round() / 10000.0).clamp(1.0, 250.0);
            }
        }
        scale = count as f64 * (clock / 100.0);
    }

    let outputs: Vec<PlannedItemFlow> = recipe
        .products
        .iter()
        .map(|p| PlannedItemFlow::from_item(p, scale, clock))
        .collect();
    let inputs: Vec<PlannedItemFlow> = recipe
        .ingredients
        .iter()
        .map(|i| PlannedItemFlow::from_item(i, scale, clock))
        .collect();

    let peak_solid = inputs
        .iter()
        .chain(outputs.iter())
        .filter(|x| x.form == "RF_SOLID")
        .map(|x| x.total_rate_per_min)
        .fold(0.0, f64::max);
    let (recommended_belt, belt_exceeds_max) = select_belt_tier(peak_solid, belts);

    let peak_fluid = inputs
        .iter()
        .chain(outputs.iter())
        .filter(|x| x.form == "RF_LIQUID" || x.form == "RF_GAS")
        .map(|x| x.total_rate_per_min)
        .fold(0.0, f64::max);
    let (recommended_pipe, pipe_exceeds_max) = select_pipe_tier(peak_fluid);

    let base_mw = recipe.power_mw;
    let exp = if linear_overclock && clock > 100.0 {
        1.0
    } else {
        recipe.power_exponent
    };
    let power_each = base_mw * (clock / 100.0).powf(exp);
    let total_mw = power_each * count as f64;

    Ok(ProductionPlan {
        recipe: recipe.clone(),
        machine_count: count,
        clock_speed_pct: (clock * 10000.0).round() / 10000.0,
        total_output_per_min: outputs[0].total_rate_per_min,
        outputs,
        inputs,
        peak_solid_flow_per_min: (peak_solid * 10000.0).round() / 10000.0,
        recommended_belt,
        belt_exceeds_max,
        peak_fluid_flow_per_min: (peak_fluid * 10000.0).round() / 10000.0,
        recommended_pipe,
        pipe_exceeds_max,
        power_per_machine_mw: (power_each * 100.0).round() / 100.0,
        total_power_mw: (total_mw * 100.0).round() / 100.0,
        was_capped,
        cap_reason,
        max_output_for_caps,
    })
}
