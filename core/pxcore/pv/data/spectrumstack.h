/*
 * This file is part of the PulseView project.
 * DSView is based on PulseView.
 * 
 * Copyright (C) 2016 DreamSourceLab <support@dreamsourcelab.com>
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

#ifndef DSVIEW_PV_DATA_SPECTRUMSTACK_H
#define DSVIEW_PV_DATA_SPECTRUMSTACK_H

#include <cstdint>
#include "signaldata.h"

#include <atomic>
#include <list>
#include <mutex>
#include <vector>

#include <boost/optional.hpp> 
  
#include <fftw3.h>

#include <QObject>

namespace pv {

class SigSession;

namespace model {
class DsoSignal;
}

namespace data {

/** The FFT window `type` (0 Rectangle, 1 Hann, 2 Hamming, 3 Blackman,
 *  4 Flat_top) at sample `i` of `n`. */
double fft_window(uint64_t i, uint64_t n, int type);

/** Full-scale magnitude of the linear Y axis, in volts: the channel's volts
 *  per division (in mV, times its probe factor) over `hdivs` divisions, as an
 *  amplitude (PXTOOL's `vdiv * HDIVS * factor / 2000`). */
double fft_vmax(double vdiv_mv, double factor, int hdivs);

/** A magnitude in dBV; at or below the axis floor `vmin_db` it is the floor. */
double fft_to_db(double mag, double vmin_db);

/** The lowest and highest bin magnitude of one display column; NaN for
 *  both where the column covers no bin. */
struct SpectrumColumn
{
    double min;
    double max;
};

/** Reduces `bins` to `columns` display columns. Column c covers the bins from
 *  `first_bin + c * bins_per_col` up to the next column's start: with a bin or
 *  more per column every bin belongs to one column, with less a column shows
 *  the bin it is in. Bin 0 (DC) is skipped when `dc_ignored`. */
std::vector<SpectrumColumn> reduce_columns(const std::vector<double> &bins, double first_bin,
                                           double bins_per_col, uint32_t columns, bool dc_ignored);


class DsoSnapshot;

class SpectrumStack : public QObject, public SignalData
{
    Q_OBJECT

public:
    enum spectrum_state {
        Init,
        Stopped,
        Running
    };

public:
    SpectrumStack(pv::SigSession *_session, int index);
    virtual ~SpectrumStack();
    void clear();
    void init();

    int get_index();

    uint64_t get_sample_num();
    void set_sample_num(uint64_t num);

    int get_windows_index();
    void set_windows_index(int index); 

    bool dc_ignored();
    void set_dc_ignore(bool ignore);

    int get_sample_interval();
    void set_sample_interval(int interval);

    const std::vector<double> get_fft_spectrum();
    double get_fft_spectrum(uint64_t index);

    void calc_fft();

    double window(uint64_t i, int type); 
    /** True once a spectrum has been calculated and is still valid. */
    bool has_spectrum() const { return _spectrum_state == Stopped; }
    /**
     * Copies bins [first, first + count) (cut to the spectrum) into `out`.
     * False when the spectrum is being calculated or changed (nothing is
     * waited for) or there is none yet.
     */
    bool read_bins(uint64_t first, uint64_t count, std::vector<double> &out);

private:
    pv::SigSession *_session;

    int _index;
    uint64_t _sample_num;
    int _windows_index;
    bool _dc_ignore;
    int _sample_interval;
    std::atomic<spectrum_state> _spectrum_state;
    std::mutex _fft_mutex;

    fftw_plan _fft_plan;
    std::vector<double> _xn;
    std::vector<double> _xk;
    std::vector<double> _power_spectrum;
};

} // namespace data
} // namespace pv

#endif // DSVIEW_PV_DATA_SPECTRUMSTACK_H
