//! Cost calculation. All amounts are whole cents.

#[derive(Clone, Debug)]
pub struct CostSettings {
    pub include_electricity: bool,
    pub include_machine: bool,
    pub include_extra: bool,
    pub electricity_price_cents_per_kwh: i64,
    pub printer_power_watts: i64,
    pub machine_rate_cents_per_hour: i64,
    pub extra_cost_cents: i64,
}

impl Default for CostSettings {
    fn default() -> Self {
        Self {
            include_electricity: false,
            include_machine: false,
            include_extra: false,
            electricity_price_cents_per_kwh: 30,
            printer_power_watts: 100,
            machine_rate_cents_per_hour: 0,
            extra_cost_cents: 0,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct CostBreakdown {
    pub material_cents: i64,
    pub energy_cents: i64,
    pub machine_cents: i64,
    pub extra_cents: i64,
    pub total_cents: i64,
    pub energy_kwh: f64,
    pub print_hours: f64,
}

pub fn material_cost_cents(grams: f64, price_per_kg_cents: i64) -> i64 {
    if grams <= 0.0 || price_per_kg_cents <= 0 {
        return 0;
    }
    (grams / 1000.0 * price_per_kg_cents as f64).round() as i64
}

pub fn energy_kwh(print_time_seconds: f64, power_watts: i64) -> f64 {
    if print_time_seconds <= 0.0 || power_watts <= 0 {
        return 0.0;
    }
    print_time_seconds / 3600.0 * (power_watts as f64 / 1000.0)
}

pub fn calculate(filaments: &[(f64, i64)], print_time_seconds: i64, settings: &CostSettings) -> CostBreakdown {
    let material: i64 = filaments
        .iter()
        .map(|(grams, price)| material_cost_cents(*grams, *price))
        .sum();
    let kwh = energy_kwh(print_time_seconds as f64, settings.printer_power_watts);
    let energy = (kwh * settings.electricity_price_cents_per_kwh.max(0) as f64).round() as i64;
    let machine = if print_time_seconds > 0 && settings.machine_rate_cents_per_hour > 0 {
        (print_time_seconds as f64 / 3600.0 * settings.machine_rate_cents_per_hour as f64).round() as i64
    } else {
        0
    };
    let extra = settings.extra_cost_cents.max(0);
    let mut total = material;
    if settings.include_electricity {
        total += energy;
    }
    if settings.include_machine {
        total += machine;
    }
    if settings.include_extra {
        total += extra;
    }
    CostBreakdown {
        material_cents: material,
        energy_cents: energy,
        machine_cents: machine,
        extra_cents: extra,
        total_cents: total,
        energy_kwh: kwh,
        print_hours: print_time_seconds as f64 / 3600.0,
    }
}

/// Recalculate all components of an open print from its own filament rows.
pub fn recalculate_job(job: &mut crate::models::PrintJob, settings: &CostSettings) {
    let mut pairs: Vec<(f64, i64)> = Vec::new();
    for filament in job.filaments.iter_mut() {
        if !filament.price_set {
            filament.material_cost_cents = 0;
        } else {
            filament.material_cost_cents = material_cost_cents(filament.grams, filament.price_per_kg_cents);
        }
        pairs.push((
            filament.grams,
            if filament.price_set { filament.price_per_kg_cents } else { 0 },
        ));
    }
    let fixed_extra = job.extra_cost_cents.max(0);
    let breakdown = calculate(
        &pairs,
        job.print_time_seconds,
        &CostSettings { extra_cost_cents: fixed_extra, ..settings.clone() },
    );
    job.material_cost_cents = breakdown.material_cents;
    job.energy_cost_cents = breakdown.energy_cents;
    job.machine_cost_cents = breakdown.machine_cents;
    job.extra_cost_cents = fixed_extra;
    // Custom cost items are actual costs linked to this print. They are always
    // added, independent of the optional fixed "other costs" switch.
    job.total_cost_cents = breakdown.total_cents + job.custom_cost_cents.max(0);
    job.energy_kwh = breakdown.energy_kwh;
    job.electricity_price_cents_per_kwh = settings.electricity_price_cents_per_kwh;
    job.printer_power_watts = settings.printer_power_watts;
    job.machine_rate_cents_per_hour = settings.machine_rate_cents_per_hour;
}

/// Totals for a set of prints that will go on one invoice.
#[derive(Clone, Debug, Default)]
pub struct CombinedTotals {
    pub count: i64,
    pub grams: f64,
    pub time_seconds: i64,
    pub material_cents: i64,
    pub energy_cents: i64,
    pub machine_cents: i64,
    pub extra_cents: i64,
    pub custom_cents: i64,
    pub total_cents: i64,
}

pub fn combine(
    prints: &[crate::models::PrintJob],
    include_electricity: bool,
    include_machine: bool,
    include_extra: bool,
) -> CombinedTotals {
    let mut totals = CombinedTotals::default();
    for job in prints {
        let copies = job.copies();
        totals.count += copies;
        let grams: f64 = if !job.filaments.is_empty() {
            job.filaments.iter().map(|f| f.grams).sum()
        } else {
            job.total_grams
        };
        totals.grams += grams * copies as f64;
        totals.time_seconds += job.print_time_seconds * copies;
        let material: i64 = if !job.filaments.is_empty() {
            job.filaments.iter().filter(|f| f.price_set).map(|f| f.material_cost_cents).sum()
        } else {
            job.material_cost_cents
        };
        totals.material_cents += material * copies;
        if include_electricity {
            totals.energy_cents += job.energy_cost_cents * copies;
        }
        if include_machine {
            totals.machine_cents += job.machine_cost_cents * copies;
        }
        if include_extra {
            totals.extra_cents += job.extra_cost_cents * copies;
        }
        let custom = job.custom_cost_cents.max(0) * copies;
        totals.custom_cents += custom;
        totals.extra_cents += custom;
        totals.total_cents += material * copies + custom + totals_extra(job, copies, include_electricity, include_machine, include_extra);
    }
    totals
}

fn totals_extra(
    job: &crate::models::PrintJob,
    copies: i64,
    include_electricity: bool,
    include_machine: bool,
    include_extra: bool,
) -> i64 {
    let mut total = 0;
    if include_electricity {
        total += job.energy_cost_cents * copies;
    }
    if include_machine {
        total += job.machine_cost_cents * copies;
    }
    if include_extra {
        total += job.extra_cost_cents * copies;
    }
    total
}

pub fn invoice_item_from_print(
    job: &crate::models::PrintJob,
    position: i64,
    include_electricity: bool,
    include_machine: bool,
    include_extra: bool,
) -> crate::models::InvoiceItem {
    let copies = job.copies();
    let grams: f64 = if !job.filaments.is_empty() {
        job.filaments.iter().map(|f| f.grams).sum()
    } else {
        job.total_grams
    } * copies as f64;
    let material: i64 = if !job.filaments.is_empty() {
        job.filaments.iter().filter(|f| f.price_set).map(|f| f.material_cost_cents).sum()
    } else {
        job.material_cost_cents
    } * copies;
    let energy = if include_electricity { job.energy_cost_cents * copies } else { 0 };
    let machine = if include_machine { job.machine_cost_cents * copies } else { 0 };
    let custom = job.custom_cost_cents.max(0) * copies;
    let extra = (if include_extra { job.extra_cost_cents * copies } else { 0 }) + custom;

    let payload: Vec<serde_json::Value> = job
        .filaments
        .iter()
        .map(|f| {
            serde_json::json!({
                "type": f.filament_type,
                "name": f.name,
                "brand": f.brand,
                "color": f.color_hex,
                "grams": (f.grams * copies as f64 * 1000.0).round() / 1000.0,
                "meters": (f.meters * copies as f64 * 1000.0).round() / 1000.0,
                "price_per_kg_cents": f.price_per_kg_cents,
                "material_cost_cents": f.material_cost_cents * copies,
                "price_set": f.price_set,
                "filament_id": f.filament_id,
                "profile_name": f.profile_name,
                "ams_info": f.ams_info,
                "tray_info_idx": f.tray_info_idx,
            })
        })
        .collect();

    crate::models::InvoiceItem {
        print_id: job.id,
        position,
        quantity: copies,
        print_name: job.name.clone(),
        project_name: job.project_name.clone(),
        printer_model: job.printer_model.clone(),
        filament_summary: job
            .filaments
            .iter()
            .map(|f| f.describe())
            .collect::<Vec<_>>()
            .join(", "),
        filaments_json: serde_json::to_string(&payload).unwrap_or_else(|_| "[]".to_string()),
        total_grams: grams,
        print_time_seconds: job.print_time_seconds * copies,
        material_cost_cents: material,
        energy_cost_cents: energy,
        machine_cost_cents: machine,
        extra_cost_cents: extra,
        total_cents: material + energy + machine + extra,
        thumbnail_path: job.thumbnail_path.clone(),
        id: None,
        invoice_id: None,
    }
}
