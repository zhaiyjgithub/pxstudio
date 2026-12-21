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

#include "spectrumstack.h"
#include <algorithm>
#include <math.h>
#include <cmath>
#include "dsosnapshot.h"
#include "../sigsession.h"
#include "../model/dsosignal.h"


#define PI 3.1415

using namespace boost;
using namespace std;

namespace pv {
namespace data {

double fft_window(uint64_t i, uint64_t n, int type)
{
    if (n < 2)
        return 1;
    const double n_m_1 = n-1;
    switch(type) {
    case 1: // Hann window
        return 0.5*(1-cos(2*PI*i/n_m_1));
    case 2: // Hamming window
        return 0.54-0.46*cos(2*PI*i/n_m_1);
    case 3: // Blackman window
        return 0.42659-0.49656*cos(2*PI*i/n_m_1) + 0.076849*cos(4*PI*i/n_m_1);
    case 4: // Flat_top window
        return 1-1.93*cos(2*PI*i/n_m_1)+1.29*cos(4*PI*i/n_m_1)-
                 0.388*cos(6*PI*i/n_m_1)+0.028*cos(8*PI*i/n_m_1);
    default:
        return 1;
    }
}

double fft_vmax(double vdiv_mv, double factor, int hdivs)
{
    return vdiv_mv * hdivs * factor / 2000.0;
}

double fft_to_db(double mag, double vmin_db)
{
    if (!(mag >= pow(10.0, vmin_db / 20)))
        return vmin_db;
    return 20 * log10(mag);
}

std::vector<SpectrumColumn> reduce_columns(const std::vector<double> &bins, double first_bin,
                                           double bins_per_col, uint32_t columns, bool dc_ignored)
{
    std::vector<SpectrumColumn> out(columns, SpectrumColumn{NAN, NAN});
    if (bins.empty() || !(bins_per_col > 0) || !std::isfinite(first_bin))
        return out;
    const double size = (double)bins.size();
    for (uint32_t c = 0; c < columns; c++) {
        const double a = first_bin + c * bins_per_col;
        const double b = a + bins_per_col;
        if (b <= 0 || a >= size)
            continue;
        // Columns of a bin or more share the bins between them; narrower
        // ones show the bin they are in.
        double lo_f = bins_per_col >= 1 ? ceil(std::max(a, 0.0)) : floor(std::max(a, 0.0));
        double hi_f = std::max(lo_f, ceil(b) - 1);
        if (dc_ignored && lo_f < 1)
            lo_f = 1;
        hi_f = std::min(hi_f, size - 1);
        if (hi_f < lo_f)
            continue;
        double lo = INFINITY, hi = -INFINITY;
        for (uint64_t k = (uint64_t)lo_f; k <= (uint64_t)hi_f; k++) {
            lo = std::min(lo, bins[k]);
            hi = std::max(hi, bins[k]);
        }
        out[c] = SpectrumColumn{lo, hi};
    }
    return out;
}

SpectrumStack::SpectrumStack(pv::SigSession *session, int index) :
    _session(session),
    _index(index),
    _sample_num(0),
    _windows_index(0),
    _dc_ignore(true),
    _sample_interval(1),
    _spectrum_state(Init),
    _fft_plan(NULL)
{

}

SpectrumStack::~SpectrumStack()
{
    _xn.clear();
    _xk.clear();
    _power_spectrum.clear();
    if (_fft_plan)
        fftw_destroy_plan(_fft_plan);
}

void SpectrumStack::clear()
{
}

void SpectrumStack::init()
{
}

int SpectrumStack::get_index()
{
    return _index;
}

uint64_t SpectrumStack::get_sample_num()
{
    return _sample_num;
}

void SpectrumStack::set_sample_num(uint64_t num)
{
    std::lock_guard<std::mutex> lock(_fft_mutex);
    // The old plan points at the old buffers.
    if (_fft_plan) {
        fftw_destroy_plan(_fft_plan);
        _fft_plan = NULL;
    }
    _spectrum_state = Init;
    _sample_num = num;
    if (num == 0) {
        _xn.clear();
        _xk.clear();
        _power_spectrum.clear();
        return;
    }
    _xn.assign(_sample_num, 0.0);
    _xk.assign(_sample_num, 0.0);
    _power_spectrum.assign(_sample_num/2+1, 0.0);
    _fft_plan = fftw_plan_r2r_1d(_sample_num, _xn.data(), _xk.data(),
                                 FFTW_R2HC, FFTW_ESTIMATE);
}

int SpectrumStack::get_windows_index()
{
    return _windows_index;
}

void SpectrumStack::set_windows_index(int index)
{
    std::lock_guard<std::mutex> lock(_fft_mutex);
    _windows_index = index;
}

bool SpectrumStack::dc_ignored()
{
    return _dc_ignore;
}

void SpectrumStack::set_dc_ignore(bool ignore)
{
    std::lock_guard<std::mutex> lock(_fft_mutex);
    _dc_ignore = ignore;
}

int SpectrumStack::get_sample_interval()
{
    return _sample_interval;
}

void SpectrumStack::set_sample_interval(int interval)
{
    std::lock_guard<std::mutex> lock(_fft_mutex);
    _sample_interval = interval;
}

const std::vector<double> SpectrumStack::get_fft_spectrum()
{
    std::vector<double> empty;
    if (_spectrum_state == Stopped)
        return _power_spectrum;
    else
        return empty;
}

double SpectrumStack::get_fft_spectrum(uint64_t index)
{
    double ret = -1;
    if (_spectrum_state == Stopped && index < _power_spectrum.size())
        ret = _power_spectrum[index];

    return ret;
}

bool SpectrumStack::read_bins(uint64_t first, uint64_t count, std::vector<double> &out)
{
    out.clear();
    std::unique_lock<std::mutex> lock(_fft_mutex, std::try_to_lock);
    if (!lock.owns_lock() || _spectrum_state != Stopped)
        return false;
    if (first >= _power_spectrum.size())
        return true;
    const uint64_t end = std::min<uint64_t>(_power_spectrum.size(), first + std::min<uint64_t>(count, _power_spectrum.size()));
    out.assign(_power_spectrum.begin() + first, _power_spectrum.begin() + end);
    return true;
}

void SpectrumStack::calc_fft()
{
    std::lock_guard<std::mutex> lock(_fft_mutex);
    if (_sample_num == 0 || _fft_plan == NULL)
        return;
    _spectrum_state = Running;
    // Get the dso data
    pv::data::DsoSnapshot *data = NULL;
    pv::model::DsoSignal *dsoSig = NULL;

    for(auto s : _session->get_signals()) {
        if (s->signal_type() == SR_CHANNEL_DSO) {
            dsoSig = (model::DsoSignal*)s;
            if (dsoSig->get_index() == _index && dsoSig->enabled()) {
                data = dsoSig->data();
                break;
            }
        }
    }

    if (data == NULL || data->empty())
        return;

    if (data->get_sample_count() < _sample_num * _sample_interval)
        return;

    // Get the samplerate
    _samplerate = data->samplerate();
    if (_samplerate == 0.0)
        _samplerate = 1.0;

    // prepare _xn data
    const int offset = dsoSig->get_hw_offset();
    const double vscale = dsoSig->get_vDialValue() * dsoSig->get_factor() * DS_CONF_DSO_VDIVS / (1000*255.0);
    const uint16_t step = _sample_interval;
    const uint8_t *const samples = data->get_samples(0, _sample_num*_sample_interval-1, _index);
    double wsum = 0;
    
    for (unsigned int i = 0; i < _sample_num; i++) {
        double w = window(i, _windows_index);
        _xn[i] = (samples[i*step] - offset) * vscale * w;
        wsum += w;
    }

    // fft
    fftw_execute(_fft_plan);

    // calculate power spectrum
    _power_spectrum[0] = abs(_xk[0])/wsum;  /* DC component */
    for (unsigned int k = 1; k < (_sample_num + 1) / 2; ++k)  /* (k < N/2 rounded up) */
         _power_spectrum[k] = sqrt((_xk[k]*_xk[k] + _xk[_sample_num-k]*_xk[_sample_num-k]) * 2) / wsum;
    if (_sample_num % 2 == 0) /* N is even */
         _power_spectrum[_sample_num/2] = abs(_xk[_sample_num/2])/wsum;  /* Nyquist freq. */

    _spectrum_state = Stopped;
}

double SpectrumStack::window(uint64_t i, int type)
{
    return fft_window(i, _sample_num, type);
}

} // namespace data
} // namespace pv
