/*
 * This file is part of the PXTOOL project.
 * PXTOOL is based on PulseView.
 *
 * Copyright (C) 2012 Joel Holdsworth <joel@airwebreathe.org.uk>
 * Copyright (C) 2013 DreamSourceLab <support@dreamsourcelab.com>
 *
 * This program is free software; you can redistribute it and/or modify
 * it under the terms of the GNU General Public License as published by
 * the Free Software Foundation; either version 2 of the License, or
 * (at your option) any later version.
 *
 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
 * GNU General Public License for more details.
 *
 * You should have received a copy of the GNU General Public License
 * along with this program; if not, write to the Free Software
 * Foundation, Inc., 51 Franklin St, Fifth Floor, Boston, MA  02110-1301 USA
 */

#ifndef PXCORE_PV_MODEL_DSOSIGNAL_H
#define PXCORE_PV_MODEL_DSOSIGNAL_H

#include <string>
#include <cstdint>
#include "signal.h"
#include "dial.h"

namespace pv {
namespace data {
class DsoSnapshot;
}

namespace model {

/**
 * An oscilloscope channel: volts/div dial, coupling, probe factor, zero
 * offset, trigger level and the automatic measurements reported by the
 * device.
 *
 * Vertical quantities are kept as ratios of the full screen height
 * (0 = top, 1 = bottom); converting them to pixels is up to the renderer.
 * get_scale() is per unit of height, i.e. the former pixel scale divided
 * by the viewport height.
 */
class DsoSignal : public Signal
{
public:
    static const uint64_t vDialValueStep = 1000;
    static const int RefreshShort = 200;
    static const int AutoTime = 10000;
    static const int AutoLock = 3;

private:
    static const uint64_t vDialUnitCount = 2;
    static const std::string vDialUnit[vDialUnitCount];
    static const uint8_t DefaultBits = 8;
    static const int TrigHRng = 2;

public:
    DsoSignal(SigSession *session, data::DsoSnapshot *data, sr_channel *probe);
    ~DsoSignal() override;

    inline data::DsoSnapshot* data() { return _data; }
    void set_data(data::DsoSnapshot *data);

    /** Data scale per unit of screen height. */
    inline float get_scale() const { return _scale; }
    void update_scale();
    inline void set_stop_scale(float v) { _stop_scale = v; update_scale(); }
    inline float get_stop_scale() const { return _stop_scale; }

    inline uint8_t get_bits() const { return _bits; }
    inline double get_ref_min() const { return _ref_min; }
    inline double get_ref_max() const { return _ref_max; }

    void set_enable(bool enable);

    inline bool get_vDialActive() const { return _vDialActive; }
    void set_vDialActive(bool active);
    bool go_vDialPre(bool manul);
    bool go_vDialNext(bool manul);
    /**
     * Selects volts/div `value` (mV, one of the dial's steps) and re-sends
     * the offset, as go_vDialPre/Next do for one step. Returns false for a
     * disabled channel or a value that is not a step. A manual change ends
     * a running auto set of the vertical scale.
     */
    bool set_vdiv(uint64_t value);
    inline Dial* get_vDial() { return _vDial; }
    uint64_t get_vDialValue();
    uint16_t get_vDialSel();

    inline uint8_t get_acCoupling() const { return _acCoupling; }
    void set_acCoupling(uint8_t coupling);

    /**
     * The trigger level in mV at the probe input (0 is the channel's zero
     * volts, as the measurements count them): volts per division times the
     * probe factor times ten divisions, over the offset counts between the
     * zero line (hw offset) and the trigger value.
     */
    double get_trig_level_mv();
    /** The levels (mV) the trigger can be set to; the trigger value stays within 6 % to 94.5 % of the screen. */
    void get_trig_level_range_mv(double &min, double &max);
    /** Sets the trigger level; false (nothing changed) outside get_trig_level_range_mv. */
    bool set_trig_level_mv(double level);
    /** The trigger value for `level`; false when it is out of range. */
    bool trig_level_value(double level, int &value);
    void set_trig_ratio(double ratio, bool delta_change = true);
    double get_trig_vrate();
    inline int get_trig_value() const { return _trig_value; }

    void set_factor(uint64_t factor);
    uint64_t get_factor();

    inline void set_show(bool show) { _show = show; }
    inline bool show() const { return _show; }

    inline void set_mValid(bool valid) { _mValid = valid; }
    inline bool mValid() const { return _mValid; }

    bool load_settings();
    int commit_settings();

    /** Automatic vertical/horizontal setup while running (the DSO "Auto" button). */
    void auto_start();
    void auto_end();
    inline bool auto_running() const { return _autoV || _autoH; }
    /** One step of the automatic setup; called after each new DSO frame. */
    void auto_step();

    double get_zero_ratio();
    void set_zero_ratio(double ratio);
    /** The zero line as the device's offset value (ref_min .. ref_max). */
    inline int get_zero_offset() const { return _zero_offset; }
    void set_zero_offset(int value);
    int get_hw_offset();

    int ratio2value(double ratio);
    double value2ratio(int value);

    /** Voltage in mV at a sample. */
    double get_voltage(uint64_t index);
    /** Voltage in mV of a raw sample value; `hw_offset` is [get_hw_offset()]. */
    double code_to_mv(double code, int hw_offset);
    /** Formats a raw-sample delta as a voltage; `scaled` means v is a height ratio. */
    std::string get_voltage(double v, int p, bool scaled = false);
    static std::string get_time(double t);

    /**
     * Refreshes the automatic measurements from the device status
     * (SigSession::get_dso_status()); formerly done while painting.
     */
    void update_measure();

    /**
     * Per-frame work the old view did while painting: refresh the measure
     * values, step auto-set, and update the trigger sub-sample offset.
     */
    void prepare_frame();
    std::string get_measure(enum DSO_MEASURE_TYPE type);
    /**
     * The number get_measure() formats: voltages in V, times in s,
     * frequency in Hz, duty and overshoot in %, the pulse count as is.
     * Returns false where get_measure() gives "--" (or for a type outside
     * DSO_MS_BEGIN..DSO_MS_END).
     */
    bool measure_value(enum DSO_MEASURE_TYPE type, double &out);

    /**
     * Sub-sample offset of the trigger crossing before `trig_index`, used to
     * align the trace horizontally. Returns 0 when not triggered on this
     * channel.
     */
    double trig_hoff(int64_t trig_index);

private:
    void autoV_end();
    void autoH_end();
    void notify_changed();
    void vdial_changed();

private:
    data::DsoSnapshot *_data;
    float _scale;
    float _stop_scale;
    bool _en_lock;
    bool _show;
    Dial *_vDial;
    bool _vDialActive;
    uint8_t _acCoupling;
    uint8_t _bits;
    double _ref_min;
    double _ref_max;
    int _trig_value;
    double _trig_delta;
    int _zero_offset;

    bool _mValid;
    uint8_t _max;
    uint8_t _min;
    double _period;
    bool _level_valid;
    uint8_t _high;
    uint8_t _low;
    double _rms;
    double _mean;
    double _rise_time;
    double _fall_time;
    double _high_time;
    double _burst_time;
    uint32_t _pcount;

    bool _autoV;
    bool _autoH;
    bool _autoV_over;
    uint16_t _auto_cnt;
    int64_t _auto_deadline_ms;
};

} // namespace model
} // namespace pv

#endif
