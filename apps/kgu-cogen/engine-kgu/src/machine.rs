//! The machine the plant is built for: its cards together, and the named
//! parameters by which a caller outside this crate describes another machine.
//!
//! [`MachineCard::STATION`] is the training station's 1 000 kW unit. Any other
//! machine starts from [`MachineCard::scaled`], which carries the station's
//! **assumed** sizes over in proportion to rated power, and is then given what
//! its own documents state with [`MachineCard::set`]. No other machine's data
//! lives in this crate: they belong to whoever holds the documents.

use crate::cards::{
    BUS_VOLTAGE_V, BreakerCabinetCard, CYLINDERS, ControllerSetpoints, CoolantCard,
    DEFAULT_CONDITION_FACTOR, DumpCoolerCard, ExhaustExchangerCard, ExhaustGasCard, FuelGasCard,
    GeneratorCard, HeatSplitCard, LoadCurve, NOMINAL_FREQUENCY_HZ, NetworkExchangerCard,
    PassportCard, RATED_ELECTRIC_W, SHAFT_INERTIA_KG_M2, StarterCard,
};

/// Everything the plant needs to know about a machine.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MachineCard {
    /// Ratings, efficiency and thermal recovery.
    pub passport: PassportCard,
    /// Number of cylinders (display only).
    pub cylinders: u32,
    /// The fuel gas and the temperature of the combustion air.
    pub gas: FuelGasCard,
    /// Condition the unit starts in; `1.0` is the passport machine.
    pub condition_factor: f64,
    /// Where the heat that is not work goes, unless the two curves below say.
    pub heat_split: HeatSplitCard,
    /// Passport heat into the jacket coolant [kW] against load, friction heat
    /// included.
    pub jacket_heat_kw: Option<LoadCurve>,
    /// Passport heat that leaves the engine by neither jacket nor exhaust
    /// [kW] against load: surfaces and a separate mixture cooler. The model
    /// gives it to the engine room.
    pub other_heat_kw: Option<LoadCurve>,
    /// The exhaust gas.
    pub exhaust_gas: ExhaustGasCard,
    /// Passport exhaust mass flow [kg/h] against load.
    pub exhaust_flow_kg_h: Option<LoadCurve>,
    /// Tubes of the exhaust heat exchanger.
    pub exhaust_tubes: f64,
    /// Generator and unit transformer.
    pub generator: GeneratorCard,
    /// High-voltage side of the unit transformer [V].
    pub bus_voltage_v: f64,
    /// Inertia of the whole shaft [kg m2].
    pub shaft_inertia_kg_m2: f64,
    /// Starter.
    pub starter: StarterCard,
    /// Controller settings.
    pub setpoints: ControllerSetpoints,
    /// Protection settings.
    pub cabinet: BreakerCabinetCard,
    /// Jacket coolant circuit.
    pub coolant: CoolantCard,
    /// Plate exchanger to the heating network.
    pub network: NetworkExchangerCard,
    /// Emergency cooler.
    pub dump_cooler: DumpCoolerCard,
}

/// Names [`MachineCard::set`] knows, with the unit in the name. The first
/// five take a curve as `load %, value, load %, value, ...`; the rest one
/// number.
pub const MACHINE_PARAMETERS: [&str; 23] = [
    "FUEL_KW",
    "THERMAL_RECOVERY_PCT",
    "JACKET_HEAT_KW",
    "OTHER_HEAT_KW",
    "EXHAUST_FLOW_KG_H",
    "RATED_SPEED_RPM",
    "CYLINDERS",
    "CONDITION_FACTOR",
    "GAS_LOWER_HEATING_VALUE_MJ_M3",
    "GAS_STANDARD_TEMPERATURE_C",
    "GAS_MOLAR_MASS_G_MOL",
    "COMBUSTION_AIR_TEMPERATURE_C",
    "EXHAUST_HEAT_CAPACITY_J_KG_K",
    "GENERATOR_VOLTAGE_V",
    "GENERATOR_RATED_KVA",
    "GENERATOR_CORE_LOSS_KW",
    "GENERATOR_LOSS_RESISTANCE_PU",
    "TRANSFORMER_REACTANCE_PU",
    "BUS_VOLTAGE_V",
    "SHAFT_INERTIA_KG_M2",
    "COOLANT_PUMP_KW_K",
    "COOLANT_WARNING_C",
    "COOLANT_TRIP_C",
];

impl MachineCard {
    /// The training station's unit.
    pub const STATION: Self = Self {
        passport: PassportCard::STATION,
        cylinders: CYLINDERS,
        gas: FuelGasCard::STATION,
        condition_factor: DEFAULT_CONDITION_FACTOR,
        heat_split: HeatSplitCard::ASSUMED,
        jacket_heat_kw: None,
        other_heat_kw: None,
        exhaust_gas: ExhaustGasCard::ASSUMED,
        exhaust_flow_kg_h: None,
        exhaust_tubes: ExhaustExchangerCard::TUBES,
        generator: GeneratorCard::ASSUMED,
        bus_voltage_v: BUS_VOLTAGE_V,
        shaft_inertia_kg_m2: SHAFT_INERTIA_KG_M2,
        starter: StarterCard::ASSUMED,
        setpoints: ControllerSetpoints::DEFAULT,
        cabinet: BreakerCabinetCard::DEFAULT,
        coolant: CoolantCard::ASSUMED,
        network: NetworkExchangerCard::ASSUMED,
        dump_cooler: DumpCoolerCard::ASSUMED,
    };

    /// The station's unit carried over to `rated_electric_w`: every size that
    /// goes with power is multiplied by the ratio of powers, every ratio,
    /// temperature, time and per-unit value stays. Origin of all of it:
    /// **assumed**. The condition is the passport machine's.
    ///
    /// # Errors
    /// A power that is not a positive number.
    pub fn scaled(rated_electric_w: f64) -> Result<Self, String> {
        if !(rated_electric_w.is_finite() && rated_electric_w > 0.0) {
            return Err(format!("rated power {rated_electric_w} W is not a positive number"));
        }
        let ratio = rated_electric_w / RATED_ELECTRIC_W;
        let mut card = Self {
            condition_factor: 1.0,
            ..Self::STATION
        };
        for size in [
            &mut card.passport.rated_electric_w,
            &mut card.exhaust_tubes,
            &mut card.generator.rated_va,
            &mut card.generator.rated_core_loss_w,
            &mut card.shaft_inertia_kg_m2,
            &mut card.starter.stall_torque_nm,
            &mut card.setpoints.rated_electric_w,
            &mut card.setpoints.proportional_gain_nm_s_per_rad,
            &mut card.setpoints.integral_gain_nm_per_rad,
            &mut card.setpoints.torque_per_valve_demand_nm,
            &mut card.setpoints.breaker_open_power_w,
            &mut card.setpoints.power_shortfall_w,
            &mut card.cabinet.reverse_power.pickup,
            &mut card.coolant.capacity_j_k,
            &mut card.coolant.pump_capacity_rate_w_k,
            &mut card.coolant.room_conductance_w_k,
            &mut card.network.ua_w_k,
            &mut card.network.network_capacity_rate_w_k,
            &mut card.dump_cooler.face_area_m2,
            &mut card.dump_cooler.surface_m2,
        ] {
            *size *= ratio;
        }
        Ok(card)
    }

    /// Set one of [`MACHINE_PARAMETERS`]. On an error nothing is changed.
    ///
    /// # Errors
    /// An unknown name, a wrong count of values, or a value the parameter
    /// cannot take.
    pub fn set(&mut self, name: &str, values: &[f64]) -> Result<(), String> {
        let refuse = |why: String| Err(format!("{name}: {why}"));
        if !MACHINE_PARAMETERS.contains(&name) {
            return refuse("unknown machine parameter".to_owned());
        }
        if MACHINE_PARAMETERS[..5].contains(&name) {
            let curve = match LoadCurve::from_pairs(values) {
                Ok(curve) => curve,
                Err(why) => return refuse(why),
            };
            match name {
                "FUEL_KW" => {
                    let rated_kw = self.passport.rated_electric_w * 1.0e-3;
                    let efficiency = curve.map(|load, fuel_kw| rated_kw * load / fuel_kw);
                    let points = efficiency.points();
                    if points.len() < 2 || points.iter().any(|(_, share)| *share >= 100.0) {
                        return refuse("needs two or more points, each above the output".to_owned());
                    }
                    if curve.points().windows(2).any(|pair| pair[1].1 <= pair[0].1) {
                        return refuse("needs more fuel at more load".to_owned());
                    }
                    self.passport.electric_efficiency_pct = efficiency;
                }
                "THERMAL_RECOVERY_PCT" => self.passport.thermal_recovery_pct = curve,
                "JACKET_HEAT_KW" => self.jacket_heat_kw = Some(curve),
                "OTHER_HEAT_KW" => self.other_heat_kw = Some(curve),
                _ => self.exhaust_flow_kg_h = Some(curve),
            }
            return Ok(());
        }
        let &[value] = values else {
            return refuse("needs one number".to_owned());
        };
        // A temperature may be at or below 0 C, and a machine without a transformer has none of
        // its reactance; everything else is above zero.
        let in_range = if name.ends_with("_C") {
            value > -273.15
        } else {
            value > 0.0 || name == "TRANSFORMER_REACTANCE_PU" && value == 0.0
        };
        if !(value.is_finite() && in_range) {
            return refuse(format!("{value} is out of range"));
        }
        match name {
            "RATED_SPEED_RPM" => {
                let pole_pairs = 60.0 * NOMINAL_FREQUENCY_HZ / value;
                if pole_pairs < 1.0 || pole_pairs.fract() != 0.0 {
                    return refuse(format!("{value} rpm is no synchronous speed"));
                }
                self.setpoints.overspeed_trip_rad_s *= value / self.passport.rated_speed_rpm;
                self.passport.rated_speed_rpm = value;
                self.generator.pole_pairs = pole_pairs as u32;
            }
            "CYLINDERS" => {
                if value.fract() != 0.0 || value > 100.0 {
                    return refuse(format!("{value} is no count of cylinders"));
                }
                self.cylinders = value as u32;
            }
            "CONDITION_FACTOR" => {
                if value > 1.0 {
                    return refuse(format!("{value} is better than the passport machine"));
                }
                self.condition_factor = value;
            }
            "GAS_LOWER_HEATING_VALUE_MJ_M3" => self.gas.lower_heating_value_j_m3 = value * 1.0e6,
            "GAS_STANDARD_TEMPERATURE_C" => self.gas.standard_temperature_k = value + 273.15,
            "GAS_MOLAR_MASS_G_MOL" => self.gas.molar_mass_kg_mol = value * 1.0e-3,
            "COMBUSTION_AIR_TEMPERATURE_C" => self.gas.datum_temperature_k = value + 273.15,
            "EXHAUST_HEAT_CAPACITY_J_KG_K" => self.exhaust_gas.cp_j_kg_k = value,
            "GENERATOR_VOLTAGE_V" => self.generator.rated_voltage_v = value,
            "GENERATOR_RATED_KVA" => self.generator.rated_va = value * 1.0e3,
            "GENERATOR_CORE_LOSS_KW" => self.generator.rated_core_loss_w = value * 1.0e3,
            "GENERATOR_LOSS_RESISTANCE_PU" => {
                if value >= self.generator.negative_sequence_resistance_pu {
                    return refuse("reaches the negative-sequence resistance".to_owned());
                }
                self.generator.loss_resistance_pu = value;
            }
            "TRANSFORMER_REACTANCE_PU" => self.generator.transformer_reactance_pu = value,
            "BUS_VOLTAGE_V" => self.bus_voltage_v = value,
            "SHAFT_INERTIA_KG_M2" => self.shaft_inertia_kg_m2 = value,
            "COOLANT_PUMP_KW_K" => self.coolant.pump_capacity_rate_w_k = value * 1.0e3,
            "COOLANT_WARNING_C" => self.setpoints.coolant_warning_k = value + 273.15,
            _ => self.setpoints.coolant_trip_k = value + 273.15,
        }
        Ok(())
    }
}
