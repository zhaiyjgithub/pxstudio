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

#ifndef PXCORE_PV_MODEL_SPECTRUMTRACE_H
#define PXCORE_PV_MODEL_SPECTRUMTRACE_H

#include <string>
#include <cstdint>
#include <vector>

#include "trace.h"

namespace pv {

class SigSession;

namespace data {
class SpectrumStack;
}

namespace model {

/** The smallest visible fraction of a spectrum of `sample_num` points (about
 *  100 bins). */
double spectrum_min_scale(uint64_t sample_num);
/** Zooms a view (`scale` visible fraction, `offset` its left edge) by `steps`
 *  around `anchor` (0..1 across the visible width), keeping it inside [0, 1]. */
void spectrum_zoom(double &scale, double &offset, double steps, double anchor, uint64_t sample_num);
/** Pans a view by `delta` visible widths, keeping it inside [0, 1]. */
void spectrum_pan(double scale, double &offset, double delta);
/** Sets the visible fraction (within the minimum and 1) and keeps the view inside [0, 1]. */
void spectrum_set_scale(double &scale, double &offset, double value, uint64_t sample_num);

/**
 * FFT of a DSO channel. Horizontal zoom is a fraction of the spectrum:
 * get_offset() is the left edge and get_scale() the visible width, both in
 * [0, 1].
 */
class SpectrumTrace : public Trace
{
public:
    enum ViewMode { LinearRms = 0, DbvRms = 1 };

    SpectrumTrace(SigSession *session, data::SpectrumStack *spectrum_stack, int index);
    ~SpectrumTrace() override;

    bool enabled() override { return _enable; }
    void set_enable(bool enable) { _enable = enable; }

    void init_zoom();
    /** Zooms by `steps` around `anchor` (0..1 across the visible width). */
    void zoom(double steps, double anchor);
    /** Pans by `delta` visible widths. */
    void pan(double delta);
    double get_offset() const { return _offset; }
    void set_scale(double scale);
    double get_scale() const { return _scale; }

    void set_dbv_range(int range) { _dbv_range = range; }
    int dbv_range() const { return _dbv_range; }
    static std::vector<int> get_dbv_ranges();

    int view_mode() const { return _view_mode; }
    void set_view_mode(unsigned int mode);
    /** Ids of the view modes, in ViewMode order (labels are up to the UI). */
    static std::vector<std::string> get_view_modes_support();

    /** Ids of the FFT windows, in SpectrumStack window order. */
    static std::vector<std::string> get_windows_support();
    static std::vector<uint64_t> get_length_support();

    data::SpectrumStack* get_spectrum_stack() { return _spectrum_stack; }

    static std::string format_freq(double freq, unsigned precision = 2);

private:
    SigSession *_session;
    data::SpectrumStack *_spectrum_stack;
    bool _enable;
    int _view_mode;
    int _dbv_range;
    double _scale;
    double _offset;
};

} // namespace model
} // namespace pv

#endif
