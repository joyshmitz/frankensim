/* tslint:disable */
/* eslint-disable */

/**
 * The description of a machine other than the station's, for
 * [`KguSim::for_machine`]. In JavaScript a refusal is thrown as its text.
 */
export class KguMachine {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * A machine of `rated_electric_kw` with the station's assumed sizes in
     * proportion to power ([`MachineCard::scaled`]).
     *
     * # Errors
     * A power that is not a positive number.
     */
    constructor(rated_electric_kw: number);
    /**
     * Names [`Self::set`] knows, comma separated.
     */
    static parameter_names(): string;
    /**
     * Set a named parameter: one number, or a curve against load as
     * `load %, value, load %, value, ...`.
     *
     * # Errors
     * An unknown name or a value the parameter cannot take; nothing changes.
     */
    set(name: string, values: Float64Array): void;
}

/**
 * The cogeneration unit as the console drives it.
 */
export class KguSim {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * The power-quality analyser's record of closed voltage events, oldest
     * first, five values per event: kind (1 dip, 2 swell, 3 interruption),
     * phase (1, 2, 3 for a, b, c), start by the analyser's own clock [s],
     * duration [s], residual or highest voltage [V, phase to neutral].
     */
    analyser_events(): Float64Array;
    /**
     * Empty the analyser's record. Events still open stay open.
     */
    clear_analyser_events(): void;
    /**
     * Empty the event log.
     */
    clear_events(): void;
    /**
     * Empty the meter's journals and their overflow flags. The energy
     * registers are not touched.
     */
    clear_meter_events(): void;
    /**
     * Acknowledge alarms; a latched trip whose cause is gone is cleared.
     */
    cmd_ack(): void;
    /**
     * Request to close the generator breaker. Returns zero when the breaker
     * may be closed from the present state, otherwise the reasons as bits:
     * 1 voltage difference, 2 frequency difference, 4 phase angle, 8 dead
     * bus, 16 the unit is not synchronising, 32 a trip is latched, 64 the
     * bus is not fit by the cabinet's settings (a phase, the unbalance or
     * the frequency outside them). A refused request does nothing but leave
     * its entry in the log. An accepted one is handed to the controller,
     * which takes the same permission once more in the sub-step in which it
     * closes: its answer differs only if an input was changed in between,
     * and is then in the log.
     */
    cmd_breaker_close(): number;
    /**
     * Open the generator breaker by hand (a load rejection when on load).
     * The synchroniser does not reclose by itself afterwards. While the
     * unit is unloading for a stop, the stop goes on to its cool-down.
     */
    cmd_breaker_open(): void;
    /**
     * Emergency stop: gas shut and breaker open at once; latches.
     */
    cmd_emergency_stop(): void;
    /**
     * Start command. Refused by the controller unless the unit is ready.
     */
    cmd_start(): void;
    /**
     * Normal stop: unload, open the breaker, cool down, shut the gas.
     */
    cmd_stop(): void;
    /**
     * Command to synchronise: the operator decides, the automatic
     * synchroniser closes the breaker near zero phase, for this one attempt.
     * Accepted on the synchronising step (a start with the automatic
     * synchronisation off, after a manual opening, after the acknowledgement
     * in manual restoration). Returns zero when accepted, otherwise the
     * reasons with the bits of [`Self::cmd_breaker_close`]: 16 the unit is
     * not synchronising, 32 a trip is latched, 8 the bus is dead, 64 the
     * bus is not fit by the cabinet's settings. (The synchroniser waits by
     * itself for the phase and for the voltage and frequency differences;
     * it cannot wait out a bus it must not close onto.) A normal stop
     * cancels the wait. Either way the command is in the event log.
     */
    cmd_synchronise(): number;
    /**
     * The event log, oldest first, four values per event: time [s], kind
     * (1 state, 2 breaker, 3 alarm raised, 4 alarm cleared, 5 command
     * refused, 6 sequence step, 7 cabinet protection trip, 8 the operator's
     * command to synchronise, 9 outcome of a command, 10 synchronising time
     * limit), code, value. For kind 9 the code is the command (1 start,
     * 2 stop, 3 emergency stop, 4 acknowledge, 5 breaker close, 6 breaker
     * open, 7 synchronise) and the value zero when it was carried out, else
     * the refusal bits. For kind 10 the code is what kept the breaker out
     * (refusal bits) and the value the time at the synchroniser [s].
     * For a protection trip the code is ten times the function's index plus
     * the phase (1 to 3, or 0), and the value is what it tripped at. For a
     * command to synchronise the code is zero when it was accepted, else the
     * refusal bits, and the value is the phase angle at the command [deg].
     */
    events(): Float64Array;
    /**
     * The same for another machine.
     *
     * # Errors
     * Machine data that do not fit together ([`KguPlant::build`]).
     */
    static for_machine(machine: KguMachine): KguSim;
    /**
     * The last solver refusal, empty when healthy.
     */
    last_error(): string;
    /**
     * Names of the entries of [`Self::limits`], comma separated.
     */
    limit_field_names(): string;
    /**
     * Thresholds and ratings the page draws against; names are
     * [`Self::limit_field_names`].
     */
    limits(): Float64Array;
    /**
     * The longest time one call of [`Self::step`] takes [s].
     */
    longest_step_s(): number;
    /**
     * Fixed facts of the machine: `[cylinders, pole pairs, shaft inertia
     * kg m2, generator kVA, generator V, bus kV, fitted friction power at
     * rated speed kW, rated fuel flow kg/s]`.
     */
    machine_facts(): Float64Array;
    /**
     * The revenue meter's journals: the low-voltage journal first, then
     * high voltage, then loss of voltage, oldest first within each. Four
     * values per record: journal (1 low voltage, 2 high voltage, 3 loss of
     * voltage), phases seen (bit 0 phase a, 1 b, 2 c), the supervision
     * instant that first saw the condition and the first later one that saw
     * it gone (NaN until then), both by the meter's own clock [s]. The meter
     * knows no depth and no duration finer than its supervision period.
     */
    meter_events(): Float64Array;
    /**
     * The station's unit at standstill, cold and ready to start, on a healthy
     * bus.
     *
     * # Panics
     * If the station's own cards do not build: a defect of this crate.
     */
    constructor();
    /**
     * How far the power-quality analyser's clock is ahead of the model's
     * time [s]. The controller's and the protection's events stay in model
     * time.
     */
    set_analyser_clock_offset_s(offset_s: number): void;
    /**
     * Atmospheric pressure [kPa]; default 101.325.
     */
    set_atm_pressure_kpa(kpa: number): void;
    /**
     * Whether the synchroniser closes the breaker by itself; default on.
     */
    set_auto_sync(on: boolean): void;
    /**
     * Machine-condition factor [-]; default 0.955.
     */
    set_condition_factor(factor: number): void;
    /**
     * Excitation [pu]; the open-circuit voltage before synchronising, the
     * EMF behind the reactance after it.
     */
    set_excitation_pu(pu: number): void;
    /**
     * Fault input: emergency cooler fan failed.
     */
    set_fan_failed(failed: boolean): void;
    /**
     * Gas supply gauge pressure [kPa].
     */
    set_gas_gauge_kpa(kpa: number): void;
    /**
     * Gas supply temperature [C].
     */
    set_gas_temp_c(celsius: number): void;
    /**
     * Bus frequency [Hz].
     */
    set_grid_freq_hz(hz: number): void;
    /**
     * How far each phase voltage is turned from its nominal position
     * [degrees], phases a, b, c; zero for a grid with its phases a third of
     * a turn apart.
     */
    set_grid_phase_angles_deg(a: number, b: number, c: number): void;
    /**
     * Magnitudes of the three phase voltages of the bus [pu of the rated
     * phase voltage], phases a, b, c. A grid disturbance is a circumstance
     * of the scenario: any phase, any depth.
     */
    set_grid_phase_voltages_pu(a: number, b: number, c: number): void;
    /**
     * Bus voltage [pu]: all three phases at this magnitude.
     */
    set_grid_voltage_pu(pu: number): void;
    /**
     * Heat demand of the network, 0 to 1: the share of its rated water flow
     * that passes the plate heat exchanger. What the network does not take
     * the emergency cooler has to reject.
     */
    set_heat_demand_frac(frac: number): void;
    /**
     * Load ramp of the controller [% of rated per minute]; default 10.
     */
    set_load_ramp_pct_per_min(pct_per_min: number): void;
    /**
     * Load setpoint [% of rated], 0 to 100.
     */
    set_load_setpoint_pct(pct: number): void;
    /**
     * How far the revenue meter's clock is ahead of the model's time [s].
     * The meter's journals are stamped with its own clock.
     */
    set_meter_clock_offset_s(offset_s: number): void;
    /**
     * Where within its supervision period the meter looks at the phase
     * voltages [s]: the instants are at whole periods of the meter's own
     * clock plus this. Taken modulo the period (one second by the card).
     */
    set_meter_sample_phase_s(phase_s: number): void;
    /**
     * Temperature of the water returning from the network [C].
     */
    set_network_return_temp_c(celsius: number): void;
    /**
     * Fault input: low oil pressure (input-driven; no oil circuit is modelled).
     */
    set_oil_pressure_low(low: boolean): void;
    /**
     * How the unit comes back after the cabinet's protection has opened the
     * breaker on a grid event: `0` manual (people acknowledge and close),
     * `1` automatic (the automation waits for a healthy grid, synchronises
     * and loads the unit by itself). Default manual.
     */
    set_restoration_mode(mode: number): void;
    /**
     * The flat snapshot; slot indices are [`snap`], names
     * [`Self::snapshot_field_names`].
     */
    snapshot(): Float64Array;
    /**
     * Names of the snapshot slots in order, comma separated.
     */
    snapshot_field_names(): string;
    /**
     * Advance by `dt_s` in the plant's fixed 10 ms sub-steps. Returns false,
     * with the reason in [`Self::last_error`], when the kernel refused a
     * sub-step, or when `dt_s` is not a positive number of at most
     * [`Self::longest_step_s`]: a longer step is refused whole, never cut
     * short.
     */
    step(dt_s: number): boolean;
    /**
     * The plant's sub-step [s].
     */
    sub_step_s(): number;
}

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly __wbg_kgumachine_free: (a: number, b: number) => void;
    readonly __wbg_kgusim_free: (a: number, b: number) => void;
    readonly kgumachine_new: (a: number) => [number, number, number];
    readonly kgumachine_parameter_names: () => [number, number];
    readonly kgumachine_set: (a: number, b: number, c: number, d: number, e: number) => [number, number];
    readonly kgusim_analyser_events: (a: number) => [number, number];
    readonly kgusim_clear_analyser_events: (a: number) => void;
    readonly kgusim_clear_events: (a: number) => void;
    readonly kgusim_clear_meter_events: (a: number) => void;
    readonly kgusim_cmd_ack: (a: number) => void;
    readonly kgusim_cmd_breaker_close: (a: number) => number;
    readonly kgusim_cmd_breaker_open: (a: number) => void;
    readonly kgusim_cmd_emergency_stop: (a: number) => void;
    readonly kgusim_cmd_start: (a: number) => void;
    readonly kgusim_cmd_stop: (a: number) => void;
    readonly kgusim_cmd_synchronise: (a: number) => number;
    readonly kgusim_events: (a: number) => [number, number];
    readonly kgusim_for_machine: (a: number) => [number, number, number];
    readonly kgusim_last_error: (a: number) => [number, number];
    readonly kgusim_limit_field_names: (a: number) => [number, number];
    readonly kgusim_limits: (a: number) => [number, number];
    readonly kgusim_longest_step_s: (a: number) => number;
    readonly kgusim_machine_facts: (a: number) => [number, number];
    readonly kgusim_meter_events: (a: number) => [number, number];
    readonly kgusim_new: () => number;
    readonly kgusim_set_analyser_clock_offset_s: (a: number, b: number) => void;
    readonly kgusim_set_atm_pressure_kpa: (a: number, b: number) => void;
    readonly kgusim_set_auto_sync: (a: number, b: number) => void;
    readonly kgusim_set_condition_factor: (a: number, b: number) => void;
    readonly kgusim_set_excitation_pu: (a: number, b: number) => void;
    readonly kgusim_set_fan_failed: (a: number, b: number) => void;
    readonly kgusim_set_gas_gauge_kpa: (a: number, b: number) => void;
    readonly kgusim_set_gas_temp_c: (a: number, b: number) => void;
    readonly kgusim_set_grid_freq_hz: (a: number, b: number) => void;
    readonly kgusim_set_grid_phase_angles_deg: (a: number, b: number, c: number, d: number) => void;
    readonly kgusim_set_grid_phase_voltages_pu: (a: number, b: number, c: number, d: number) => void;
    readonly kgusim_set_grid_voltage_pu: (a: number, b: number) => void;
    readonly kgusim_set_heat_demand_frac: (a: number, b: number) => void;
    readonly kgusim_set_load_ramp_pct_per_min: (a: number, b: number) => void;
    readonly kgusim_set_load_setpoint_pct: (a: number, b: number) => void;
    readonly kgusim_set_meter_clock_offset_s: (a: number, b: number) => void;
    readonly kgusim_set_meter_sample_phase_s: (a: number, b: number) => void;
    readonly kgusim_set_network_return_temp_c: (a: number, b: number) => void;
    readonly kgusim_set_oil_pressure_low: (a: number, b: number) => void;
    readonly kgusim_set_restoration_mode: (a: number, b: number) => void;
    readonly kgusim_snapshot: (a: number) => [number, number];
    readonly kgusim_snapshot_field_names: (a: number) => [number, number];
    readonly kgusim_step: (a: number, b: number) => number;
    readonly kgusim_sub_step_s: (a: number) => number;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __externref_table_dealloc: (a: number) => void;
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __wbindgen_malloc: (a: number, b: number) => number;
    readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
    readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
