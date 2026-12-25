//! FrankenSim gas-piston cogeneration unit (1 000 kW CHP genset), stage 1.
//!
//! Native Rust and `wasm32-unknown-unknown`. The plant is a description on
//! the composition kernel (Component contract v0):
//!
//! - [`cards`]: every fitted, assumed or passport number, with its origin.
//! - [`machine`]: the cards of one machine together, and the named parameters
//!   by which a caller describes another one.
//! - [`components`]: gas control valve, engine (brake side), starter and
//!   synchronous generator as `fs_ports::component::Component`s.
//! - [`controller`]: the genset controller (governor on
//!   `fs_control::speed::SpeedController`, sequencer, synchroniser,
//!   protection) as a Component with signal ports.
//! - [`plant`]: the assembly on `fs_system::SystemBuilder`, stepped by
//!   `fs_system::System::step` and audited by `fs_system::System::ledger`.
//!
//! [`KguSim`] is the boundary the teaching console drives: setters, commands,
//! `step`, a flat versioned `snapshot`, `limits` and `events`.

pub mod cards;
pub mod components;
pub mod analyser;
pub mod cabinet;
pub mod controller;
pub mod heat;
pub mod machine;
pub mod meter;
pub mod plant;

#[cfg(test)]
mod tests;

use core::f64::consts::PI;
use std::sync::OnceLock;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

use crate::controller::command;
use crate::machine::{MACHINE_PARAMETERS, MachineCard};
use crate::plant::{KguPlant, SUB_STEP_S};

/// Version of the snapshot layout. It changes when a slot changes meaning or
/// position; slots are only ever appended within one version.
pub const SNAPSHOT_LAYOUT_VERSION: f64 = 1.0;

macro_rules! snapshot_layout {
    ($($name:ident),* $(,)?) => {
        #[allow(non_camel_case_types, clippy::upper_case_acronyms, dead_code)]
        #[repr(usize)]
        enum Slot { $($name),*, END }
        /// Index of every slot of the flat snapshot.
        pub mod snap {
            $(
                #[allow(missing_docs)]
                pub const $name: usize = super::Slot::$name as usize;
            )*
        }
        /// Number of slots of the flat snapshot.
        pub const SNAPSHOT_LEN: usize = Slot::END as usize;
        /// Names of the slots, in order.
        pub const SNAPSHOT_FIELDS: [&str; SNAPSHOT_LEN] = [$(stringify!($name)),*];
    };
}

// Units are in the names. A slot with nothing to show (an efficiency without fuel, a gas
// temperature without gas) holds NaN.
snapshot_layout!(
    LAYOUT_VERSION,
    TIME_S,
    // 0 ready, 1 starting, 2 synchronizing, 3 running, 4 stopping, 5 trip
    STATE_CODE,
    // controller::Sequence::index()
    SEQUENCE_STEP,
    BREAKER_CLOSED,
    // controller::alarm bits: latched trips and live warnings
    ALARM_BITS,
    SPEED_RPM,
    TORQUE_INDICATED_NM,
    TORQUE_FRICTION_NM,
    TORQUE_STARTER_NM,
    TORQUE_GENERATOR_NM,
    TORQUE_NET_NM,
    ELECTRIC_POWER_KW,
    REACTIVE_POWER_KVAR,
    STATOR_CURRENT_A,
    POWER_FACTOR,
    LOAD_ANGLE_DEG,
    GENERATOR_VOLTAGE_V,
    BUS_VOLTAGE_KV,
    BUS_FREQUENCY_HZ,
    GENERATOR_FREQUENCY_HZ,
    SYNC_VOLTAGE_DIFFERENCE_PU,
    SYNC_FREQUENCY_DIFFERENCE_HZ,
    SYNC_PHASE_ANGLE_DEG,
    SYNC_PERMITTED,
    FUEL_POWER_KW,
    GAS_FLOW_STD_M3_H,
    GAS_FLOW_METER_M3_H,
    GAS_VALVE_LIFT,
    VALVE_DEMAND,
    BRAKE_EFFICIENCY_PCT,
    ELECTRIC_EFFICIENCY_PCT,
    HEAT_TO_NETWORK_KW,
    HEAT_DUMPED_KW,
    EXHAUST_LOSS_KW,
    RADIATION_LOSS_KW,
    FRICTION_POWER_KW,
    GENERATOR_LOSS_KW,
    JACKET_HEAT_KW,
    COOLANT_SUPPLY_C,
    COOLANT_RETURN_C,
    EXHAUST_TEMPERATURE_C,
    LOAD_REFERENCE_PCT,
    SPEED_REFERENCE_RPM,
    PASSPORT_LOAD_PCT,
    LEDGER_RESIDUAL_J,
    LEDGER_BOUNDARY_ENERGY_MJ,
    ENERGY_ELECTRIC_KWH,
    ENERGY_HEAT_KWH,
    ENERGY_FUEL_KWH,
    GAS_STD_M3,
    GAS_METER_M3,
    ENGINE_HOURS,
    START_COUNT,
    KINETIC_ENERGY_KJ,
    NEWTON_ITERATIONS,
    LAST_CLOSE_REFUSAL_BITS,
    EXHAUST_RECOVERED_KW,
    STACK_TEMPERATURE_C,
    NETWORK_SUPPLY_C,
    THERMOSTAT_OPENING,
    DUMP_VALVE_OPENING,
    BLOCK_LOSS_KW,
    THERMAL_EFFICIENCY_PCT,
    ENERGY_DUMPED_KWH,
    // Bus phase voltages on the generator's side of the transformer, phase to neutral
    PHASE_A_VOLTAGE_V,
    PHASE_B_VOLTAGE_V,
    PHASE_C_VOLTAGE_V,
    PHASE_A_CURRENT_A,
    PHASE_B_CURRENT_A,
    PHASE_C_CURRENT_A,
    // negative over positive sequence voltage
    VOLTAGE_UNBALANCE_PCT,
    // of the generator's rated current
    NEGATIVE_SEQUENCE_CURRENT_PCT,
    // the protection's replica of the rotor's heating over its limit
    ROTOR_THERMAL_USED_FRAC,
    // cabinet::protection bits: functions whose condition holds / that have tripped
    PROTECTION_PICKUP_BITS,
    PROTECTION_TRIPPED_BITS,
    NEGATIVE_SEQUENCE_LOSS_KW,
    // 0 manual, 1 automatic
    RESTORATION_MODE,
    // seconds of healthy grid still to wait before the automatic return; NaN when not counting
    GRID_HEALTHY_COUNTDOWN_S,
    RESTORATION_ATTEMPTS,
    WAITING_FOR_GRID,
    ANALYSER_CLOCK_S,
    ANALYSER_OPEN_EVENTS,
    ANALYSER_RECORDED_EVENTS,
    // The revenue meter's four energy registers.
    METER_ACTIVE_EXPORT_KWH,
    METER_ACTIVE_IMPORT_KWH,
    METER_REACTIVE_EXPORT_KVARH,
    METER_REACTIVE_IMPORT_KVARH,
    METER_CLOCK_S,
    // Records held in each of the meter's journals.
    METER_LOW_VOLTAGE_RECORDS,
    METER_HIGH_VOLTAGE_RECORDS,
    METER_LOSS_OF_VOLTAGE_RECORDS,
    // Journals that have displaced or refused a record: bit 0 low voltage, 1 high, 2 loss.
    METER_OVERFLOW_BITS,
    // 1 while the automatic synchroniser is armed by the operator's command to synchronise.
    SYNCHRONISER_ARMED_BY_OPERATOR,
    // The largest of the three phase currents [A]. STATOR_CURRENT_A is the current of the
    // positive sequence alone; on an unbalanced bus a phase carries more.
    LARGEST_PHASE_CURRENT_A,
    // Closed events the analyser's record has displaced since the model started.
    ANALYSER_DISPLACED_EVENTS,
    // Time left at the synchroniser before the unit is stopped [s]; NaN when not there.
    SYNCHRONISING_TIME_LEFT_S,
    // Time left to the automatic return before the unit is stopped [s], counted from the
    // grid event; NaN when no return is under way or the mode is manual.
    RETURN_TIME_LEFT_S,
    // Commands of the operator waiting to be processed.
    PENDING_COMMANDS,
    // 1 when the bus is fit to close onto by the cabinet's settings.
    BUS_FIT_TO_CLOSE,
);

/// Names of the entries of [`KguSim::limits`], in order.
pub const LIMIT_FIELDS: [&str; 66] = [
    "RATED_ELECTRIC_KW",
    "RATED_SPEED_RPM",
    "OVERSPEED_TRIP_RPM",
    "FIRING_SPEED_RPM",
    "COOLANT_WARNING_C",
    "COOLANT_TRIP_C",
    "GAS_LOW_PRESSURE_KPA",
    "GRID_UNDERVOLTAGE_PU",
    "SYNC_VOLTAGE_WINDOW_PU",
    "SYNC_FREQUENCY_WINDOW_HZ",
    "SYNC_PHASE_WINDOW_DEG",
    "LOAD_RAMP_PCT_PER_MIN",
    "COOL_DOWN_TIME_S",
    "START_TIME_LIMIT_S",
    "EXCITATION_MIN_PU",
    "EXCITATION_MAX_PU",
    "EXCITATION_DEFAULT_PU",
    "PRE_LUBRICATION_TIME_S",
    "PURGE_TIME_S",
    "WARM_UP_TIME_S",
    // The breaker cabinet's protection settings.
    "RATED_CURRENT_A",
    "RATED_PHASE_VOLTAGE_V",
    "PHASE_UNDERVOLTAGE_PU",
    "PHASE_UNDERVOLTAGE_DELAY_S",
    "PHASE_OVERVOLTAGE_PU",
    "PHASE_OVERVOLTAGE_DELAY_S",
    "VOLTAGE_UNBALANCE_TRIP_PCT",
    "VOLTAGE_UNBALANCE_DELAY_S",
    "NEGATIVE_SEQUENCE_PICKUP_PCT",
    "NEGATIVE_SEQUENCE_LIMIT_S",
    "NEGATIVE_SEQUENCE_COOLING_S",
    "OVERCURRENT_A",
    "OVERCURRENT_DELAY_S",
    "OVERCURRENT_HIGH_A",
    "OVERCURRENT_HIGH_DELAY_S",
    "UNDERFREQUENCY_HZ",
    "UNDERFREQUENCY_DELAY_S",
    "OVERFREQUENCY_HZ",
    "OVERFREQUENCY_DELAY_S",
    "REVERSE_POWER_KW",
    "REVERSE_POWER_DELAY_S",
    // Restoration after a grid event.
    "HEALTHY_VOLTAGE_LOW_PU",
    "HEALTHY_VOLTAGE_HIGH_PU",
    "HEALTHY_UNBALANCE_PCT",
    "HEALTHY_FREQUENCY_LOW_HZ",
    "HEALTHY_FREQUENCY_HIGH_HZ",
    "HEALTHY_GRID_DELAY_S",
    "LONGEST_GRID_WAIT_S",
    "LARGEST_AUTO_ATTEMPTS",
    "ATTEMPT_WINDOW_S",
    // The power-quality analyser's thresholds.
    "ANALYSER_DIP_PU",
    "ANALYSER_SWELL_PU",
    "ANALYSER_INTERRUPTION_PU",
    "ANALYSER_HYSTERESIS_PU",
    // The revenue meter's card.
    "METER_SUPERVISION_PERIOD_S",
    "METER_LOW_VOLTAGE_PU",
    "METER_HIGH_VOLTAGE_PU",
    "METER_LOSS_OF_VOLTAGE_PU",
    "METER_LOW_VOLTAGE_CAPACITY",
    "METER_HIGH_VOLTAGE_CAPACITY",
    "METER_LOSS_OF_VOLTAGE_CAPACITY",
    // 1 when a full journal displaces its oldest record, 0 when it keeps it.
    "METER_OVERFLOW_OVERWRITES_OLDEST",
    // Static friction that holds the stopped shaft, and the speed below which it stops an
    // undriven shaft within one sub-step.
    "SHAFT_STATIC_FRICTION_NM",
    "SHAFT_REST_SPEED_RPM",
    // Longest stand at the synchroniser, and the size of the analyser's record.
    "SYNCHRONISING_TIME_LIMIT_S",
    "ANALYSER_RECORD_CAPACITY",
];

/// Number of values per entry of [`KguSim::events`].
pub const EVENT_STRIDE: usize = 4;

/// The longest time one call of [`KguSim::step`] takes [s]: one hour.
pub const LONGEST_STEP_S: f64 = 3_600.0;

/// Run a closure with a deterministic, clock-free execution context that is
/// safe on native targets and on `wasm32-unknown-unknown`.
pub fn with_clock_free_cx<R>(f: impl FnOnce(&fs_exec::Cx<'_>) -> R) -> R {
    static GATE: OnceLock<fs_exec::CancelGate> = OnceLock::new();
    static POOL: OnceLock<fs_alloc::ArenaPool> = OnceLock::new();
    let gate = GATE.get_or_init(fs_exec::CancelGate::new_clock_free);
    let pool = POOL.get_or_init(|| fs_alloc::ArenaPool::new(fs_alloc::ArenaConfig::default()));
    let arena = pool.arena();
    let cx = fs_exec::Cx::new(
        gate,
        &arena,
        fs_exec::StreamKey {
            seed: 0x4B47_5531_3030_3001,
            kernel_id: 0x4B47_552D_434F_4745,
            tile: 0,
            iteration: 0,
        },
        fs_exec::Budget::INFINITE,
        fs_exec::ExecMode::Deterministic,
    );
    f(&cx)
}

/// The description of a machine other than the station's, for
/// [`KguSim::for_machine`]. In JavaScript a refusal is thrown as its text.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
pub struct KguMachine {
    card: MachineCard,
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
impl KguMachine {
    /// A machine of `rated_electric_kw` with the station's assumed sizes in
    /// proportion to power ([`MachineCard::scaled`]).
    ///
    /// # Errors
    /// A power that is not a positive number.
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(constructor))]
    pub fn new(rated_electric_kw: f64) -> Result<Self, String> {
        let card = MachineCard::scaled(rated_electric_kw * 1.0e3)?;
        Ok(Self { card })
    }

    /// Set a named parameter: one number, or a curve against load as
    /// `load %, value, load %, value, ...`.
    ///
    /// # Errors
    /// An unknown name or a value the parameter cannot take; nothing changes.
    pub fn set(&mut self, name: &str, values: &[f64]) -> Result<(), String> {
        self.card.set(name, values)
    }

    /// Names [`Self::set`] knows, comma separated.
    #[must_use]
    pub fn parameter_names() -> String {
        MACHINE_PARAMETERS.join(",")
    }
}

/// The cogeneration unit as the console drives it.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
pub struct KguSim {
    plant: KguPlant,
    snapshot: Vec<f64>,
    last_error: String,
}

impl Default for KguSim {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
impl KguSim {
    /// The station's unit at standstill, cold and ready to start, on a healthy
    /// bus.
    ///
    /// # Panics
    /// If the station's own cards do not build: a defect of this crate.
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(constructor))]
    #[must_use]
    pub fn new() -> Self {
        Self::of_plant(KguPlant::build(&MachineCard::STATION).expect("the station's unit builds"))
    }

    /// The same for another machine.
    ///
    /// # Errors
    /// Machine data that do not fit together ([`KguPlant::build`]).
    pub fn for_machine(machine: &KguMachine) -> Result<Self, String> {
        KguPlant::build(&machine.card).map(Self::of_plant)
    }

    // --- Setters ----------------------------------------------------------------------

    /// Load setpoint [% of rated], 0 to 100.
    pub fn set_load_setpoint_pct(&mut self, pct: f64) {
        if pct.is_finite() {
            self.plant.set_operator(|o| o.load_setpoint = (pct / 100.0).clamp(0.0, 1.0));
        }
    }

    /// Load ramp of the controller [% of rated per minute]; default 10.
    pub fn set_load_ramp_pct_per_min(&mut self, pct_per_min: f64) {
        if pct_per_min.is_finite() {
            self.plant
                .set_operator(|o| o.load_ramp_per_s = pct_per_min.clamp(0.1, 600.0) / 6_000.0);
        }
    }

    /// Excitation [pu]; the open-circuit voltage before synchronising, the
    /// EMF behind the reactance after it.
    pub fn set_excitation_pu(&mut self, pu: f64) {
        if pu.is_finite() {
            let (low, high) = self.plant.generator_card.excitation_range_pu;
            self.plant.set_operator(|o| o.excitation_pu = pu.clamp(low, high));
        }
    }

    /// Whether the synchroniser closes the breaker by itself; default on.
    pub fn set_auto_sync(&mut self, on: bool) {
        self.plant.set_operator(|o| o.auto_synchronise = on);
    }

    /// Heat demand of the network, 0 to 1: the share of its rated water flow
    /// that passes the plate heat exchanger. What the network does not take
    /// the emergency cooler has to reject.
    pub fn set_heat_demand_frac(&mut self, frac: f64) {
        if frac.is_finite() {
            self.plant.set_operator(|o| o.heat_demand = frac.clamp(0.0, 1.0));
        }
    }

    /// Temperature of the water returning from the network [C].
    pub fn set_network_return_temp_c(&mut self, celsius: f64) {
        if celsius.is_finite() {
            self.plant
                .set_operator(|o| o.network_return_k = celsius.clamp(5.0, 95.0) + 273.15);
        }
    }

    /// Gas supply gauge pressure [kPa].
    pub fn set_gas_gauge_kpa(&mut self, kpa: f64) {
        if kpa.is_finite() {
            self.plant
                .set_operator(|o| o.gas_gauge_pa = kpa.clamp(0.0, 500.0) * 1.0e3);
        }
    }

    /// Gas supply temperature [C].
    pub fn set_gas_temp_c(&mut self, celsius: f64) {
        if celsius.is_finite() {
            self.plant
                .set_operator(|o| o.gas_temperature_k = celsius.clamp(-30.0, 60.0) + 273.15);
        }
    }

    /// Atmospheric pressure [kPa]; default 101.325.
    pub fn set_atm_pressure_kpa(&mut self, kpa: f64) {
        if kpa.is_finite() {
            self.plant
                .set_operator(|o| o.atmospheric_pa = kpa.clamp(80.0, 110.0) * 1.0e3);
        }
    }

    /// Bus voltage [pu]: all three phases at this magnitude.
    pub fn set_grid_voltage_pu(&mut self, pu: f64) {
        self.set_grid_phase_voltages_pu(pu, pu, pu);
    }

    /// Magnitudes of the three phase voltages of the bus [pu of the rated
    /// phase voltage], phases a, b, c. A grid disturbance is a circumstance
    /// of the scenario: any phase, any depth.
    pub fn set_grid_phase_voltages_pu(&mut self, a: f64, b: f64, c: f64) {
        if a.is_finite() && b.is_finite() && c.is_finite() {
            self.plant.set_operator(|o| {
                o.grid_phase_voltage_pu = [a.clamp(0.0, 1.3), b.clamp(0.0, 1.3), c.clamp(0.0, 1.3)];
            });
        }
    }

    /// How far each phase voltage is turned from its nominal position
    /// [degrees], phases a, b, c; zero for a grid with its phases a third of
    /// a turn apart.
    pub fn set_grid_phase_angles_deg(&mut self, a: f64, b: f64, c: f64) {
        if a.is_finite() && b.is_finite() && c.is_finite() {
            self.plant.set_operator(|o| {
                o.grid_phase_angle_rad = [
                    a.clamp(-60.0, 60.0).to_radians(),
                    b.clamp(-60.0, 60.0).to_radians(),
                    c.clamp(-60.0, 60.0).to_radians(),
                ];
            });
        }
    }

    /// How the unit comes back after the cabinet's protection has opened the
    /// breaker on a grid event: `0` manual (people acknowledge and close),
    /// `1` automatic (the automation waits for a healthy grid, synchronises
    /// and loads the unit by itself). Default manual.
    pub fn set_restoration_mode(&mut self, mode: u32) {
        self.plant.set_operator(|o| o.restoration_auto = mode == 1);
    }

    /// How far the power-quality analyser's clock is ahead of the model's
    /// time [s]. The controller's and the protection's events stay in model
    /// time.
    pub fn set_analyser_clock_offset_s(&mut self, offset_s: f64) {
        if offset_s.is_finite() {
            self.plant.analyser.set_clock_offset_s(offset_s);
        }
    }

    /// How far the revenue meter's clock is ahead of the model's time [s].
    /// The meter's journals are stamped with its own clock.
    pub fn set_meter_clock_offset_s(&mut self, offset_s: f64) {
        if offset_s.is_finite() {
            self.plant.meter.set_clock_offset_s(offset_s);
        }
    }

    /// Where within its supervision period the meter looks at the phase
    /// voltages [s]: the instants are at whole periods of the meter's own
    /// clock plus this. Taken modulo the period (one second by the card).
    pub fn set_meter_sample_phase_s(&mut self, phase_s: f64) {
        if phase_s.is_finite() {
            self.plant.meter.set_sample_phase_s(phase_s);
        }
    }

    /// Bus frequency [Hz].
    pub fn set_grid_freq_hz(&mut self, hz: f64) {
        if hz.is_finite() {
            self.plant
                .set_operator(|o| o.grid_frequency_hz = hz.clamp(45.0, 55.0));
        }
    }

    /// Machine-condition factor [-]; default 0.955.
    pub fn set_condition_factor(&mut self, factor: f64) {
        if factor.is_finite() {
            self.plant
                .set_operator(|o| o.condition_factor = factor.clamp(0.5, 1.0));
        }
    }

    /// Fault input: emergency cooler fan failed.
    pub fn set_fan_failed(&mut self, failed: bool) {
        self.plant.set_operator(|o| o.fan_failed = failed);
    }

    /// Fault input: low oil pressure (input-driven; no oil circuit is modelled).
    pub fn set_oil_pressure_low(&mut self, low: bool) {
        self.plant.set_operator(|o| o.oil_pressure_low = low);
    }

    // --- Commands ---------------------------------------------------------------------

    // Commands wait in a queue and the controller takes one per sub-step, in the order
    // they were given (an emergency stop first). Each is either carried out or refused,
    // and either way the event log gets an entry of kind 9 with the command and the
    // reasons: nothing given between two steps is lost or merged.

    /// Start command. Refused by the controller unless the unit is ready.
    pub fn cmd_start(&mut self) {
        self.plant.command(command::START);
    }

    /// Normal stop: unload, open the breaker, cool down, shut the gas.
    pub fn cmd_stop(&mut self) {
        self.plant.command(command::STOP);
    }

    /// Emergency stop: gas shut and breaker open at once; latches.
    pub fn cmd_emergency_stop(&mut self) {
        self.plant.command(command::EMERGENCY_STOP);
    }

    /// Acknowledge alarms; a latched trip whose cause is gone is cleared.
    pub fn cmd_ack(&mut self) {
        self.plant.command(command::ACKNOWLEDGE);
    }

    /// Request to close the generator breaker. Returns zero when the breaker
    /// may be closed from the present state, otherwise the reasons as bits:
    /// 1 voltage difference, 2 frequency difference, 4 phase angle, 8 dead
    /// bus, 16 the unit is not synchronising, 32 a trip is latched, 64 the
    /// bus is not fit by the cabinet's settings (a phase, the unbalance or
    /// the frequency outside them). A refused request does nothing but leave
    /// its entry in the log. An accepted one is handed to the controller,
    /// which takes the same permission once more in the sub-step in which it
    /// closes: its answer differs only if an input was changed in between,
    /// and is then in the log.
    pub fn cmd_breaker_close(&mut self) -> u32 {
        let bits = self.plant.close_refusal();
        if bits == 0 {
            self.plant.command(command::BREAKER_CLOSE);
        } else {
            self.plant.log_refused_close(bits);
            self.plant.log_refused_command(command::BREAKER_CLOSE, bits);
        }
        bits
    }

    /// Command to synchronise: the operator decides, the automatic
    /// synchroniser closes the breaker near zero phase, for this one attempt.
    /// Accepted on the synchronising step (a start with the automatic
    /// synchronisation off, after a manual opening, after the acknowledgement
    /// in manual restoration). Returns zero when accepted, otherwise the
    /// reasons with the bits of [`Self::cmd_breaker_close`]: 16 the unit is
    /// not synchronising, 32 a trip is latched, 8 the bus is dead, 64 the
    /// bus is not fit by the cabinet's settings. (The synchroniser waits by
    /// itself for the phase and for the voltage and frequency differences;
    /// it cannot wait out a bus it must not close onto.) A normal stop
    /// cancels the wait. Either way the command is in the event log.
    pub fn cmd_synchronise(&mut self) -> u32 {
        let bits = self.plant.synchronise_refusal();
        if bits == 0 {
            self.plant.command(command::SYNCHRONISE);
        } else {
            self.plant.log_refused_command(command::SYNCHRONISE, bits);
        }
        self.plant.log_synchronise_command(bits);
        bits
    }

    /// Open the generator breaker by hand (a load rejection when on load).
    /// The synchroniser does not reclose by itself afterwards. While the
    /// unit is unloading for a stop, the stop goes on to its cool-down.
    pub fn cmd_breaker_open(&mut self) {
        self.plant.command(command::BREAKER_OPEN);
    }

    // --- Time -------------------------------------------------------------------------

    /// Advance by `dt_s` in the plant's fixed 10 ms sub-steps. Returns false,
    /// with the reason in [`Self::last_error`], when the kernel refused a
    /// sub-step, or when `dt_s` is not a positive number of at most
    /// [`Self::longest_step_s`]: a longer step is refused whole, never cut
    /// short.
    pub fn step(&mut self, dt_s: f64) -> bool {
        if !(dt_s.is_finite() && dt_s > 0.0 && dt_s <= LONGEST_STEP_S) {
            self.last_error = format!(
                "step({dt_s}) refused: the step must be a positive number of at most \
                 {LONGEST_STEP_S} s; nothing was advanced"
            );
            return false;
        }
        let dt = dt_s;
        match with_clock_free_cx(|cx| self.plant.step(dt, cx)) {
            Ok(()) => {
                self.last_error.clear();
                self.pack_snapshot();
                true
            }
            Err(error) => {
                self.last_error = error;
                self.pack_snapshot();
                false
            }
        }
    }

    /// The plant's sub-step [s].
    #[must_use]
    pub fn sub_step_s(&self) -> f64 {
        SUB_STEP_S
    }

    /// The longest time one call of [`Self::step`] takes [s].
    #[must_use]
    pub fn longest_step_s(&self) -> f64 {
        LONGEST_STEP_S
    }

    /// The last solver refusal, empty when healthy.
    #[must_use]
    pub fn last_error(&self) -> String {
        self.last_error.clone()
    }

    // --- Read-out ---------------------------------------------------------------------

    /// The flat snapshot; slot indices are [`snap`], names
    /// [`Self::snapshot_field_names`].
    #[must_use]
    pub fn snapshot(&self) -> Vec<f64> {
        self.snapshot.clone()
    }

    /// Names of the snapshot slots in order, comma separated.
    #[must_use]
    pub fn snapshot_field_names(&self) -> String {
        SNAPSHOT_FIELDS.join(",")
    }

    /// Thresholds and ratings the page draws against; names are
    /// [`Self::limit_field_names`].
    #[must_use]
    pub fn limits(&self) -> Vec<f64> {
        let set = &self.plant.setpoints;
        let window = &self.plant.window;
        let cabinet = &self.plant.cabinet_card;
        let restore = &self.plant.restoration_card;
        let quality = self.plant.analyser.card();
        let meter = self.plant.meter.card();
        let rated_current = self.plant.generator_card.rated_current_a();
        let rpm = 30.0 / PI;
        vec![
            self.plant.machine.passport.rated_electric_w * 1.0e-3,
            self.plant.machine.passport.rated_speed_rpm,
            set.overspeed_trip_rad_s * rpm,
            set.firing_speed_rad_s * rpm,
            set.coolant_warning_k - 273.15,
            set.coolant_trip_k - 273.15,
            set.gas_low_pressure_pa * 1.0e-3,
            cabinet.undervoltage.pickup,
            window.voltage_difference_pu,
            window.frequency_difference_hz,
            window.phase_angle_rad.to_degrees(),
            self.plant.operator().load_ramp_per_s * 6_000.0,
            set.cool_down_time_s,
            set.start_time_limit_s,
            self.plant.generator_card.excitation_range_pu.0,
            self.plant.generator_card.excitation_range_pu.1,
            crate::cards::GeneratorCard::REFERENCE_EXCITATION_PU,
            set.pre_lubrication_time_s,
            set.purge_time_s,
            set.warm_up_time_s,
            rated_current,
            self.plant.generator_card.rated_phase_voltage_v(),
            cabinet.undervoltage.pickup,
            cabinet.undervoltage.delay_s,
            cabinet.overvoltage.pickup,
            cabinet.overvoltage.delay_s,
            100.0 * cabinet.voltage_unbalance.pickup,
            cabinet.voltage_unbalance.delay_s,
            100.0 * cabinet.negative_sequence_pickup_pu,
            cabinet.negative_sequence_limit_s,
            cabinet.negative_sequence_cooling_s,
            cabinet.overcurrent.pickup * rated_current,
            cabinet.overcurrent.delay_s,
            cabinet.overcurrent_high.pickup * rated_current,
            cabinet.overcurrent_high.delay_s,
            cabinet.underfrequency.pickup,
            cabinet.underfrequency.delay_s,
            cabinet.overfrequency.pickup,
            cabinet.overfrequency.delay_s,
            cabinet.reverse_power.pickup * 1.0e-3,
            cabinet.reverse_power.delay_s,
            restore.healthy_voltage_low_pu,
            restore.healthy_voltage_high_pu,
            100.0 * restore.healthy_unbalance,
            restore.healthy_frequency_low_hz,
            restore.healthy_frequency_high_hz,
            restore.healthy_delay_s,
            restore.longest_wait_s,
            f64::from(restore.largest_attempts),
            restore.attempt_window_s,
            quality.dip_pu,
            quality.swell_pu,
            quality.interruption_pu,
            quality.hysteresis_pu,
            meter.supervision_period_s,
            meter.low_voltage_pu,
            meter.high_voltage_pu,
            meter.loss_of_voltage_pu,
            f64::from(meter.low_voltage_capacity),
            f64::from(meter.high_voltage_capacity),
            f64::from(meter.loss_of_voltage_capacity),
            if meter.overflow == crate::cards::JournalOverflow::OverwriteOldest {
                1.0
            } else {
                0.0
            },
            self.plant.standstill_card.static_friction_torque_nm,
            self.plant
                .standstill_card
                .rest_speed_rad_s(self.plant.machine.shaft_inertia_kg_m2, SUB_STEP_S)
                * rpm,
            set.synchronising_time_limit_s,
            f64::from(quality.record_capacity),
        ]
    }

    /// Names of the entries of [`Self::limits`], comma separated.
    #[must_use]
    pub fn limit_field_names(&self) -> String {
        LIMIT_FIELDS.join(",")
    }

    /// The event log, oldest first, four values per event: time [s], kind
    /// (1 state, 2 breaker, 3 alarm raised, 4 alarm cleared, 5 command
    /// refused, 6 sequence step, 7 cabinet protection trip, 8 the operator's
    /// command to synchronise, 9 outcome of a command, 10 synchronising time
    /// limit), code, value. For kind 9 the code is the command (1 start,
    /// 2 stop, 3 emergency stop, 4 acknowledge, 5 breaker close, 6 breaker
    /// open, 7 synchronise) and the value zero when it was carried out, else
    /// the refusal bits. For kind 10 the code is what kept the breaker out
    /// (refusal bits) and the value the time at the synchroniser [s].
    /// For a protection trip the code is ten times the function's index plus
    /// the phase (1 to 3, or 0), and the value is what it tripped at. For a
    /// command to synchronise the code is zero when it was accepted, else the
    /// refusal bits, and the value is the phase angle at the command [deg].
    #[must_use]
    pub fn events(&self) -> Vec<f64> {
        let mut flat = Vec::with_capacity(self.plant.events().len() * EVENT_STRIDE);
        for event in self.plant.events() {
            flat.extend_from_slice(&[
                event.time_s,
                f64::from(event.kind),
                f64::from(event.code),
                event.value,
            ]);
        }
        flat
    }

    /// Empty the event log.
    pub fn clear_events(&mut self) {
        self.plant.clear_events();
    }

    /// The power-quality analyser's record of closed voltage events, oldest
    /// first, five values per event: kind (1 dip, 2 swell, 3 interruption),
    /// phase (1, 2, 3 for a, b, c), start by the analyser's own clock [s],
    /// duration [s], residual or highest voltage [V, phase to neutral].
    #[must_use]
    pub fn analyser_events(&self) -> Vec<f64> {
        let events = self.plant.analyser.events();
        let mut flat = Vec::with_capacity(events.len() * crate::analyser::QUALITY_EVENT_STRIDE);
        for event in events {
            flat.extend_from_slice(&[
                f64::from(event.kind),
                f64::from(event.phase),
                event.start_s,
                event.duration_s,
                event.extreme_v,
            ]);
        }
        flat
    }

    /// Empty the analyser's record. Events still open stay open.
    pub fn clear_analyser_events(&mut self) {
        self.plant.analyser.clear_events();
    }

    /// The revenue meter's journals: the low-voltage journal first, then
    /// high voltage, then loss of voltage, oldest first within each. Four
    /// values per record: journal (1 low voltage, 2 high voltage, 3 loss of
    /// voltage), phases seen (bit 0 phase a, 1 b, 2 c), the supervision
    /// instant that first saw the condition and the first later one that saw
    /// it gone (NaN until then), both by the meter's own clock [s]. The meter
    /// knows no depth and no duration finer than its supervision period.
    #[must_use]
    pub fn meter_events(&self) -> Vec<f64> {
        let mut flat = Vec::new();
        for record in self.plant.meter.records() {
            flat.extend_from_slice(&[
                f64::from(record.journal),
                f64::from(record.phase_bits),
                record.seen_s,
                record.cleared_s,
            ]);
        }
        flat
    }

    /// Empty the meter's journals and their overflow flags. The energy
    /// registers are not touched.
    pub fn clear_meter_events(&mut self) {
        self.plant.meter.clear_records();
    }

    /// Fixed facts of the machine: `[cylinders, pole pairs, shaft inertia
    /// kg m2, generator kVA, generator V, bus kV, fitted friction power at
    /// rated speed kW, rated fuel flow kg/s]`.
    #[must_use]
    pub fn machine_facts(&self) -> Vec<f64> {
        let card = &self.plant.generator_card;
        vec![
            f64::from(self.plant.machine.cylinders),
            f64::from(card.pole_pairs),
            self.plant.machine.shaft_inertia_kg_m2,
            card.rated_va * 1.0e-3,
            card.rated_voltage_v,
            self.plant.machine.bus_voltage_v * 1.0e-3,
            self.plant.rated_friction_w * 1.0e-3,
            self.plant.rated_fuel_kg_s,
        ]
    }
}

impl KguSim {
    fn of_plant(plant: KguPlant) -> Self {
        let mut sim = Self {
            plant,
            snapshot: vec![f64::NAN; SNAPSHOT_LEN],
            last_error: String::new(),
        };
        sim.pack_snapshot();
        sim
    }

    /// The plant, for native tests and tools.
    #[must_use]
    pub fn plant(&self) -> &KguPlant {
        &self.plant
    }

    fn pack_snapshot(&mut self) {
        let plant = &self.plant;
        let operator = plant.operator();
        let controller = plant.controller_state();
        let engine = plant.engine_state();
        let shaft = plant.shaft_state();
        let starter = plant.starter_state();
        let generator = plant.generator_state();
        let valve = plant.gas_valve_state();
        let ledger = plant.system.ledger();
        let check = plant.synchro_check();
        let coolant_k = plant.coolant_k();
        let exhaust = plant.exhaust_hx_state();
        let network = plant.network_hx_state();
        let dump = plant.dump_cooler_state();
        let omega = shaft.velocity_m_s;
        let rated_electric_w = plant.machine.passport.rated_electric_w;
        let shaft_inertia = plant.machine.shaft_inertia_kg_m2;
        let pole_pairs = f64::from(plant.generator_card.pole_pairs);

        let net_torque =
            engine.indicated_torque_nm - engine.friction_torque_nm + starter.torque_nm + generator.torque_nm;
        // Efficiencies are this step's outputs over the fuel power; without fuel they are undefined.
        let fuel_flowing = engine.firing && engine.fuel_power_w > 1.0e3;
        let (brake_efficiency, electric_efficiency) = if fuel_flowing {
            let brake = (engine.indicated_torque_nm - engine.friction_torque_nm) * omega;
            (
                100.0 * brake / engine.fuel_power_w,
                100.0 * generator.electric_power_w / engine.fuel_power_w,
            )
        } else {
            (f64::NAN, f64::NAN)
        };
        let gas_mass_kg = plant.boundary_mass_in_kg("gas_valve.inlet");
        let gas_std_m3 = gas_mass_kg / plant.gas.standard_density_kg_m3();

        let s = &mut self.snapshot;
        s[snap::LAYOUT_VERSION] = SNAPSHOT_LAYOUT_VERSION;
        s[snap::TIME_S] = plant.system.time_s();
        s[snap::STATE_CODE] = f64::from(controller.sequence.state_code());
        s[snap::SEQUENCE_STEP] = f64::from(controller.sequence.index());
        // The breaker's position is the cabinet's state.
        s[snap::BREAKER_CLOSED] = if plant.cabinet_state().closed { 1.0 } else { 0.0 };
        s[snap::ALARM_BITS] = f64::from(controller.alarms | controller.warnings);
        s[snap::SPEED_RPM] = omega * 30.0 / PI;
        s[snap::TORQUE_INDICATED_NM] = engine.indicated_torque_nm;
        s[snap::TORQUE_FRICTION_NM] = engine.friction_torque_nm;
        s[snap::TORQUE_STARTER_NM] = starter.torque_nm;
        s[snap::TORQUE_GENERATOR_NM] = generator.torque_nm;
        s[snap::TORQUE_NET_NM] = net_torque;
        s[snap::ELECTRIC_POWER_KW] = generator.electric_power_w * 1.0e-3;
        s[snap::REACTIVE_POWER_KVAR] = generator.reactive_power_var * 1.0e-3;
        s[snap::STATOR_CURRENT_A] = generator.line_current_a;
        s[snap::POWER_FACTOR] = generator.power_factor(rated_electric_w);
        s[snap::LOAD_ANGLE_DEG] = generator.load_angle_rad.to_degrees();
        s[snap::GENERATOR_VOLTAGE_V] = generator.terminal_voltage_v;
        s[snap::BUS_VOLTAGE_KV] = plant.bus_voltage_v() * 1.0e-3;
        s[snap::BUS_FREQUENCY_HZ] = operator.grid_frequency_hz;
        s[snap::GENERATOR_FREQUENCY_HZ] = pole_pairs * omega / (2.0 * PI);
        s[snap::SYNC_VOLTAGE_DIFFERENCE_PU] = check.voltage_difference_pu;
        s[snap::SYNC_FREQUENCY_DIFFERENCE_HZ] = check.frequency_difference_hz;
        s[snap::SYNC_PHASE_ANGLE_DEG] = check.phase_angle_rad.to_degrees();
        s[snap::SYNC_PERMITTED] = if check.outside == 0 { 1.0 } else { 0.0 };
        s[snap::FUEL_POWER_KW] = engine.fuel_power_w * 1.0e-3;
        s[snap::GAS_FLOW_STD_M3_H] = plant.standard_flow_m3_s() * 3_600.0;
        s[snap::GAS_FLOW_METER_M3_H] = plant.meter_flow_m3_s() * 3_600.0;
        s[snap::GAS_VALVE_LIFT] = valve.lift;
        s[snap::VALVE_DEMAND] = controller.valve_demand;
        s[snap::BRAKE_EFFICIENCY_PCT] = brake_efficiency;
        s[snap::ELECTRIC_EFFICIENCY_PCT] = electric_efficiency;
        // Heat recovery. The exhaust loss is what leaves by the stack after the exchanger.
        let kelvin_to_c = |kelvin: f64| if kelvin > 0.0 { kelvin - 273.15 } else { f64::NAN };
        s[snap::HEAT_TO_NETWORK_KW] = network.heat_w * 1.0e-3;
        s[snap::HEAT_DUMPED_KW] = dump.heat_w * 1.0e-3;
        s[snap::EXHAUST_LOSS_KW] = (exhaust.stack_loss_w + engine.unburned_w) * 1.0e-3;
        s[snap::EXHAUST_RECOVERED_KW] = exhaust.recovered_w * 1.0e-3;
        s[snap::STACK_TEMPERATURE_C] = kelvin_to_c(exhaust.stack_k);
        s[snap::NETWORK_SUPPLY_C] = kelvin_to_c(network.network_supply_k);
        s[snap::THERMOSTAT_OPENING] = network.thermostat_opening;
        s[snap::DUMP_VALVE_OPENING] = dump.valve_opening;
        s[snap::BLOCK_LOSS_KW] =
            plant.coolant_card.room_conductance_w_k * (coolant_k - crate::plant::ROOM_K) * 1.0e-3;
        s[snap::THERMAL_EFFICIENCY_PCT] = if fuel_flowing {
            100.0 * network.heat_w / engine.fuel_power_w
        } else {
            f64::NAN
        };
        s[snap::ENERGY_DUMPED_KWH] = plant.sink_heat_j(crate::plant::sink::DUMP) / 3.6e6;
        s[snap::RADIATION_LOSS_KW] = engine.radiation_w * 1.0e-3;
        s[snap::FRICTION_POWER_KW] = engine.friction_power_w * 1.0e-3;
        s[snap::GENERATOR_LOSS_KW] = generator.total_loss_w() * 1.0e-3;
        s[snap::JACKET_HEAT_KW] = engine.jacket_heat_w * 1.0e-3;
        // Supply is the coolant node's temperature (engine outlet). Return is what comes
        // back from the consumers: the supply less what the network exchanger and the dump
        // cooler take out of the pump's flow. (The heat the engine then puts in differs
        // from it while the coolant warms or cools.)
        s[snap::COOLANT_SUPPLY_C] = coolant_k - 273.15;
        s[snap::COOLANT_RETURN_C] = coolant_k
            - (network.heat_w + dump.heat_w) / plant.coolant_card.pump_capacity_rate_w_k
            - 273.15;
        s[snap::EXHAUST_TEMPERATURE_C] = kelvin_to_c(exhaust.exhaust_k);
        s[snap::LOAD_REFERENCE_PCT] = 100.0 * controller.load_reference;
        s[snap::SPEED_REFERENCE_RPM] = controller.speed_reference_rad_s * 30.0 / PI;
        s[snap::PASSPORT_LOAD_PCT] = 100.0 * engine.passport_electric_w / rated_electric_w;
        s[snap::LEDGER_RESIDUAL_J] = ledger.energy_residual_j();
        s[snap::LEDGER_BOUNDARY_ENERGY_MJ] = plant.boundary_energy_in_j("gas_valve.inlet") * 1.0e-6;
        s[snap::ENERGY_ELECTRIC_KWH] = -plant.boundary_energy_in_j("generator.grid") / 3.6e6;
        s[snap::ENERGY_HEAT_KWH] = plant.sink_heat_j(crate::plant::sink::NETWORK) / 3.6e6;
        s[snap::ENERGY_FUEL_KWH] = gas_std_m3 * plant.gas.lower_heating_value_j_m3 / 3.6e6;
        s[snap::GAS_STD_M3] = gas_std_m3;
        s[snap::GAS_METER_M3] = valve.meter_volume_m3;
        s[snap::ENGINE_HOURS] = controller.running_time_s / 3_600.0;
        s[snap::START_COUNT] = f64::from(controller.starts);
        s[snap::KINETIC_ENERGY_KJ] = 0.5 * shaft_inertia * omega * omega * 1.0e-3;
        s[snap::NEWTON_ITERATIONS] = f64::from(plant.last_iterations);
        s[snap::LAST_CLOSE_REFUSAL_BITS] = f64::from(controller.last_close_refusal);

        // The bus's three phases, the generator's three currents, and the cabinet.
        let cabinet = plant.cabinet_state();
        let card = &plant.generator_card;
        let phase_volts = card.rated_phase_voltage_v();
        s[snap::PHASE_A_VOLTAGE_V] = operator.grid_phase_voltage_pu[0] * phase_volts;
        s[snap::PHASE_B_VOLTAGE_V] = operator.grid_phase_voltage_pu[1] * phase_volts;
        s[snap::PHASE_C_VOLTAGE_V] = operator.grid_phase_voltage_pu[2] * phase_volts;
        s[snap::PHASE_A_CURRENT_A] = generator.phase_current_a[0];
        s[snap::PHASE_B_CURRENT_A] = generator.phase_current_a[1];
        s[snap::PHASE_C_CURRENT_A] = generator.phase_current_a[2];
        s[snap::VOLTAGE_UNBALANCE_PCT] = 100.0 * operator.grid_sequences().unbalance();
        s[snap::NEGATIVE_SEQUENCE_CURRENT_PCT] =
            100.0 * generator.negative_sequence_current_a / card.rated_current_a();
        s[snap::ROTOR_THERMAL_USED_FRAC] =
            cabinet.rotor_heat_s / plant.cabinet_card.negative_sequence_limit_s;
        s[snap::PROTECTION_PICKUP_BITS] = f64::from(cabinet.pickup);
        s[snap::PROTECTION_TRIPPED_BITS] = f64::from(cabinet.tripped);
        s[snap::NEGATIVE_SEQUENCE_LOSS_KW] = (generator.negative_sequence_stator_loss_w
            + generator.negative_sequence_rotor_loss_w)
            * 1.0e-3;

        // Restoration after a grid event.
        let waiting = controller.sequence == crate::controller::Sequence::GridWait;
        let counting = waiting
            && operator.restoration_auto
            && controller.alarms & crate::controller::alarm::RESTORATION_LOCKOUT == 0;
        s[snap::RESTORATION_MODE] = if operator.restoration_auto { 1.0 } else { 0.0 };
        s[snap::GRID_HEALTHY_COUNTDOWN_S] = if counting {
            (plant.restoration_card.healthy_delay_s - controller.grid_healthy_time_s).max(0.0)
        } else {
            f64::NAN
        };
        s[snap::RESTORATION_ATTEMPTS] = f64::from(controller.restoration_attempts);
        s[snap::WAITING_FOR_GRID] = if waiting { 1.0 } else { 0.0 };

        // The power-quality analyser.
        s[snap::ANALYSER_CLOCK_S] = plant.analyser.clock_s(plant.system.time_s());
        s[snap::ANALYSER_OPEN_EVENTS] = f64::from(plant.analyser.open_events());
        s[snap::ANALYSER_RECORDED_EVENTS] = f64::from(plant.analyser.recorded_events());

        // The revenue meter.
        let meter = &plant.meter;
        s[snap::METER_ACTIVE_EXPORT_KWH] = meter.active_export_j() / 3.6e6;
        s[snap::METER_ACTIVE_IMPORT_KWH] = meter.active_import_j() / 3.6e6;
        s[snap::METER_REACTIVE_EXPORT_KVARH] = meter.reactive_export_var_s() / 3.6e6;
        s[snap::METER_REACTIVE_IMPORT_KVARH] = meter.reactive_import_var_s() / 3.6e6;
        s[snap::METER_CLOCK_S] = meter.clock_s(plant.system.time_s());
        s[snap::METER_LOW_VOLTAGE_RECORDS] =
            meter.record_count(crate::meter::journal::LOW_VOLTAGE) as f64;
        s[snap::METER_HIGH_VOLTAGE_RECORDS] =
            meter.record_count(crate::meter::journal::HIGH_VOLTAGE) as f64;
        s[snap::METER_LOSS_OF_VOLTAGE_RECORDS] =
            meter.record_count(crate::meter::journal::LOSS_OF_VOLTAGE) as f64;
        s[snap::METER_OVERFLOW_BITS] = f64::from(meter.overflow_bits());

        s[snap::SYNCHRONISER_ARMED_BY_OPERATOR] =
            if controller.synchroniser_armed { 1.0 } else { 0.0 };

        s[snap::LARGEST_PHASE_CURRENT_A] =
            generator.phase_current_a.iter().copied().fold(0.0, f64::max);
        s[snap::ANALYSER_DISPLACED_EVENTS] = f64::from(plant.analyser.displaced_events());
        let synchronising = controller.sequence == crate::controller::Sequence::Synchronising;
        s[snap::SYNCHRONISING_TIME_LEFT_S] = if synchronising {
            (plant.setpoints.synchronising_time_limit_s - controller.step_time_s).max(0.0)
        } else {
            f64::NAN
        };
        s[snap::RETURN_TIME_LEFT_S] = if controller.in_episode && operator.restoration_auto {
            (plant.restoration_card.longest_wait_s - controller.episode_time_s).max(0.0)
        } else {
            f64::NAN
        };
        s[snap::PENDING_COMMANDS] = plant.pending_commands() as f64;
        s[snap::BUS_FIT_TO_CLOSE] =
            if check.outside & crate::controller::refusal::BUS_UNFIT == 0 { 1.0 } else { 0.0 };
    }
}
