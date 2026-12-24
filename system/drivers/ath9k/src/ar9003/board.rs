//! What the card's EEPROM says about its board, put into the chip, and the
//! transmit power (after ath9k's ar9003_eeprom.c, ISC).

use super::eeprom::{Eeprom, Powers};
use super::regs as a;
use super::templates as t;
use super::Model;
use crate::{clr_bit, field, rmw, set_bit, sm, Fail, Io, Res};

// Which amplifier an antenna path uses.
const ANT_DIV_LNA2: u32 = 1;
const ANT_DIV_LNA1: u32 = 2;

/// Lets a GPIO pin follow one of the chip's signals
/// (`ath9k_hw_gpio_cfg_output_mux`).
fn gpio_output(io: &impl Io, gpio: u32, signal: u32) {
    let reg = match gpio {
        0..6 => a::AR_GPIO_OUTPUT_MUX1,
        6..12 => a::AR_GPIO_OUTPUT_MUX2,
        _ => a::AR_GPIO_OUTPUT_MUX3,
    };
    let shift = (gpio % 6) * 5;
    rmw(io, reg, signal << shift, 0x1f << shift);
    rmw(io, a::AR_GPIO_OE_OUT, a::AR_GPIO_OE_OUT_DRV_ALL << (2 * gpio), a::AR_GPIO_OE_OUT_DRV << (2 * gpio));
}

/// `ar9003_hw_ant_ctrl_apply`.
fn antennas(io: &impl Io, e: &Eeprom, model: Model) {
    if e.gain_tables().1 == 0 && model == Model::Ar9485 {
        // The board has an amplifier of its own, switched by a pin.
        gpio_output(io, a::AR9300_EXT_LNA_CTL_GPIO_AR9485, a::AR_GPIO_OUTPUT_MUX_AS_PCIE_ATTENTION_LED);
    }
    if model.is_9565() {
        field(io, a::AR_PHY_SWITCH_COM, a::AR_SWITCH_TABLE_COM_AR9462_ALL, e.u32(t::ANT_CTRL_COMMON));
        // The switch the radio shares with Bluetooth.
        field(io, a::AR_PHY_GLB_CONTROL, a::AR_SWITCH_TABLE_COM_SPDT_ALL, e.u16(t::SWITCHCOMSPDT));
        set_bit(io, a::AR_PHY_GLB_CONTROL, a::AR_BTCOEX_CTRL_SPDT_ENABLE);
    } else {
        field(io, a::AR_PHY_SWITCH_COM, a::AR_SWITCH_TABLE_COM_ALL, e.u32(t::ANT_CTRL_COMMON));
    }
    field(io, a::AR_PHY_SWITCH_COM_2, a::AR_SWITCH_TABLE_COM2_ALL, e.u32(t::ANT_CTRL_COMMON_2));
    field(io, a::AR_PHY_SWITCH_CHAIN_0, a::AR_SWITCH_TABLE_ALL, e.u16(t::ANT_CTRL_CHAIN));

    let div = if model.is_9565() { a::AR9300_EEP_ANTDIV_CONTROL_DEFAULT_VALUE } else { e.u8(t::ANT_DIV_CONTROL) as u32 };
    let clear = a::AR_ANT_DIV_CTRL_ALL | a::AR_PHY_ANT_DIV_LNADIV;
    if model.is_9565() {
        // No choice between the antennas, neither here nor by Bluetooth.
        rmw(io, a::AR_PHY_MC_GAIN_CTRL, sm(div, a::AR_ANT_DIV_CTRL_ALL), clear | 1 << a::AR_PHY_ANT_SW_RX_PROT_S);
        clr_bit(io, a::AR_BTCOEX_WL_LNADIV, a::AR_BTCOEX_WL_LNADIV_FORCE_ON);
    } else {
        rmw(io, a::AR_PHY_MC_GAIN_CTRL, sm(div, a::AR_ANT_DIV_CTRL_ALL) | sm(div >> 6, a::AR_PHY_ANT_DIV_LNADIV), clear);
    }
    field(io, a::AR_PHY_CCK_DETECT, a::AR_FAST_DIV_ENABLE, div >> 7);
    if div >> 6 == 3 {
        // Two antennas on one receiver: the first, always.
        let clear = a::AR_PHY_ANT_DIV_MAIN_LNACONF | a::AR_PHY_ANT_DIV_ALT_LNACONF | a::AR_PHY_ANT_DIV_ALT_GAINTB | a::AR_PHY_ANT_DIV_MAIN_GAINTB;
        let set = sm(ANT_DIV_LNA1, a::AR_PHY_ANT_DIV_MAIN_LNACONF) | sm(ANT_DIV_LNA2, a::AR_PHY_ANT_DIV_ALT_LNACONF);
        rmw(io, a::AR_PHY_MC_GAIN_CTRL, set, clear);
    }
}

/// `ar9003_hw_drive_strength_apply`.
fn drive_strength(io: &impl Io, e: &Eeprom) {
    if e.u8(t::MISC_CONFIGURATION) & 1 == 0 {
        return;
    }
    let fives = |from: u32, to: u32| (from..=to).step_by(3).fold(0u32, |v, s| v | 5 << s);
    rmw(io, a::AR_PHY_65NM_CH0_BIAS1, fives(6, 21), 0x00ff_ffc0);
    rmw(io, a::AR_PHY_65NM_CH0_BIAS2, fives(5, 29), 0xffff_ffe0);
    rmw(io, a::AR_PHY_65NM_CH0_BIAS4, fives(23, 29), 0xff80_0000);
}

/// Writes a register of the regulator until it holds the value.
fn regulator_write(io: &impl Io, reg: u32, value: u32) -> bool {
    io.write(reg, value);
    for _ in 0..100 {
        if io.read(reg) == value {
            return true;
        }
        io.write(reg, value);
        io.delay_us(10);
    }
    io.read(reg) == value
}

/// `ar9003_hw_internal_regulator_apply`.
fn regulator(io: &impl Io, e: &Eeprom, model: Model) -> Res<()> {
    let (pmu1, pmu2) = (model.layout().pmu1, model.layout().pmu2);
    if model.is_9565() {
        if e.u8(t::FEATURE_ENABLE) & 1 << 4 != 0 {
            io.write(pmu1, e.u32(t::SWREG));
        } else {
            field(io, pmu1, a::AR_PHY_PMU1_PWD, 1);
        }
        return Ok(());
    }
    if e.u8(t::FEATURE_ENABLE) & 1 << 4 != 0 {
        let supply = 5 << 1 | 7 << 4 | 2 << 8 | 2 << 14 | 6 << 17 | 1 << 20 | 3 << 24 | 1 << 28;
        // Linux goes on without a word if a value does not stick.
        let _ = regulator_write(io, pmu2, io.read(pmu2) & !a::AR_PHY_PMU2_PGM)
            && regulator_write(io, pmu1, supply)
            && regulator_write(io, pmu2, io.read(pmu2) & !0xffc0_0000 | 4 << 26)
            && regulator_write(io, pmu2, io.read(pmu2) | 1 << 21);
        return Ok(());
    }
    for (reg, mask, value) in [(pmu2, a::AR_PHY_PMU2_PGM, 0), (pmu1, a::AR_PHY_PMU1_PWD, 1), (pmu2, a::AR_PHY_PMU2_PGM, 1)] {
        field(io, reg, mask, value);
        if !crate::wait(io, reg, mask, sm(value, mask)) {
            return Err(Fail("regulator does not answer", io.read(reg)));
        }
    }
    Ok(())
}

/// `ath9k_hw_ar9300_set_board_values`.
pub fn apply(io: &impl Io, e: &Eeprom, model: Model) -> Res<()> {
    let bias = e.u8(t::XPA_BIAS_LVL) as u32;
    if model.is_9565() {
        field(io, a::AR_CH0_TOP_9565, a::AR_CH0_TOP_XPABIASLVL_9565, bias);
    } else {
        field(io, a::AR_CH0_TOP2, a::AR_CH0_TOP2_XPABIASLVL, bias);
    }
    antennas(io, e, model);
    drive_strength(io, e);
    field(io, a::AR_PHY_EXT_ATTEN_CTL_0, a::AR_PHY_EXT_ATTEN_CTL_XATTEN1_DB, e.u8(t::XATTEN_1DB) as u32);
    field(io, a::AR_PHY_EXT_ATTEN_CTL_0, a::AR_PHY_EXT_ATTEN_CTL_XATTEN1_MARGIN, e.u8(t::XATTEN_1MARGIN) as u32);
    regulator(io, e, model)?;
    if e.u8(t::FEATURE_ENABLE) & 0x40 != 0 {
        let caps = e.u8(t::PARAMS_FOR_TUNING_CAPS) as u32 & 0x7f;
        field(io, model.layout().xtal, a::AR_CH0_XTAL_CAPINDAC, caps);
        field(io, model.layout().xtal, a::AR_CH0_XTAL_CAPOUTDAC, caps);
    }
    if e.u8(t::MISC_ENABLE) & 1 << 2 != 0 {
        field(io, a::AR_PHY_CCA_CTRL_0, a::AR_PHY_EXT_CCA0_THRESH62_1, e.i8(t::NOISE_FLOOR_THRESH_CH) as u32);
    }
    let off = e.u8(t::TX_END_TO_XPA_OFF) as u32;
    field(io, a::AR_PHY_XPA_TIMING_CTL, a::AR_PHY_XPA_TIMING_CTL_TX_END_XPAB_OFF, off);
    field(io, a::AR_PHY_XPA_TIMING_CTL, a::AR_PHY_XPA_TIMING_CTL_TX_END_XPAA_OFF, off);
    // Zero leaves the thermometer to the chip, else the chain that has it.
    let thermometer = e.u8(t::MISC_CONFIGURATION) as u32 >> 1 & 3;
    field(io, a::AR_PHY_65NM_CH0_RXTX4, a::AR_PHY_65NM_CH0_RXTX4_THERM_ON_OVR, (thermometer != 0) as u32);
    field(io, a::AR_PHY_65NM_CH0_RXTX4, a::AR_PHY_65NM_CH0_RXTX4_THERM_ON, (thermometer == 1) as u32);
    Ok(())
}

const fn power_rate(n: u32) -> u32 {
    a::AR_SM_BASE + 0x1c0 + 4 * n
}

/// The registers with the power of every rate (`ar9003_hw_tx_power_regwrite`).
/// The driver sends nothing at 40 MHz: those get the power of 20 MHz.
pub fn power_registers(p: &Powers) -> [(u32, u32); 12] {
    // Highest byte first.
    let word = |v: [u8; 4]| u32::from_be_bytes(v.map(|b| b & 0x3f));
    let (o, c, h) = (&p.ofdm, &p.cck, &p.ht20);
    [
        (power_rate(0), word([o[0]; 4])),
        (power_rate(1), word([o[3], o[2], o[1], o[0]])),
        (power_rate(2), word([c[0], c[0], 0, c[0]])),
        (power_rate(3), word([c[3], c[2], c[1], c[0]])),
        (power_rate(8), word([o[0], c[0], o[0], c[0]])),
        (power_rate(4), word([h[3], h[2], h[1], h[0]])),
        (power_rate(5), word([h[7], h[6], h[5], h[4]])),
        (power_rate(9), word([h[11], h[10], h[9], h[8]])),
        (power_rate(10), word([h[13], h[12], h[13], h[12]])),
        (power_rate(6), word([h[3], h[2], h[1], h[0]])),
        (power_rate(7), word([h[7], h[6], h[5], h[4]])),
        (power_rate(11), word([h[11], h[10], h[9], h[8]])),
    ]
}

/// `ath9k_hw_ar9300_set_txpower`, with one power for all packets of a rate.
pub fn set_power(io: &impl Io, e: &Eeprom, freq: u32, limit: u32) {
    let p = e.powers(freq, limit);
    io.write(a::AR_PHY_TX_FORCED_GAIN, 0);
    for (reg, value) in power_registers(&p) {
        io.write(reg, value);
    }

    // Open loop control, corrected by temperature.
    let pier = e.pier(0, freq);
    field(io, a::AR_PHY_TPC_11_B0, a::AR_PHY_TPC_OLPC_GAIN_DELTA, pier.correction as u32);
    field(io, a::AR_PHY_TPC_6_B0, a::AR_PHY_TPC_6_ERROR_EST_MODE, 3);
    field(io, a::AR_PHY_TPC_19, a::AR_PHY_TPC_19_ALPHA_THERM, e.i8(t::TEMP_SLOPE) as u32);
    field(io, a::AR_PHY_TPC_18, a::AR_PHY_TPC_18_THERM_CAL_VALUE, pier.temperature as u32);

    // The chip's own answers.
    let own = p.cck[0] as u32;
    let most = sm(0x3f, a::AR_TPC_CHIRP) | sm(0x3f, a::AR_TPC_RPT);
    io.write(a::AR_TPC, sm(own, a::AR_TPC_ACK) | sm(own, a::AR_TPC_CTS) | most);
    io.write(a::AR_PHY_PWRTX_MAX, 0);
}
