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

#ifndef DSVIEW_PV_DATA_MATHSTACK_H
#define DSVIEW_PV_DATA_MATHSTACK_H

#include <string>
#include <vector>
#include <cstdint>
#include "signaldata.h"

#include <list>

#include <boost/optional.hpp> 
  

#include <QObject>

namespace pv {

class SigSession;

namespace model {
class DsoSignal;
class Dial;
}

namespace data {

class DsoSnapshot;

class MathStack : public QObject, public SignalData
{
    Q_OBJECT

public:
    enum math_state {
        Init,
        Stopped,
        Running
    };

    enum MathType {
        MATH_ADD,
        MATH_SUB,
        MATH_MUL,
        MATH_DIV,
    };

    struct EnvelopeSample
    {
        double min;
        double max;
    };

    struct EnvelopeSection
    {
        uint64_t start;
        unsigned int scale;
        uint64_t length;
        EnvelopeSample *samples;
    };

private:
    struct Envelope
    {
        uint64_t length;
        uint64_t data_length;
        EnvelopeSample *samples;
    };

private:
    static const unsigned int ScaleStepCount = 10;
    static const int EnvelopeScalePower;
    static const int EnvelopeScaleFactor;
    static const float LogEnvelopeScaleFactor;
    static const uint64_t EnvelopeDataUnit;

    static const uint64_t vDialValueStep = 1000;
    static const int vDialValueCount = 19;
    static const uint64_t vDialValue[vDialValueCount];
    static const int vDialUnitCount = 3;
    static const std::string vDialAddUnit[vDialUnitCount];
    static const std::string vDialMulUnit[vDialUnitCount];
    static const std::string vDialDivUnit[vDialUnitCount];

public:
    MathStack(pv::SigSession *_session,
              model::DsoSignal *dsoSig1,
              model::DsoSignal *dsoSig2, MathType type);
    virtual ~MathStack();
    void clear();
    void init();
    void free_envelop();
    void realloc(uint64_t num);

    MathType get_type();
    uint64_t get_sample_num();

    void enable_envelope(bool enable);

    uint64_t default_vDialValue();
    uint64_t default_factor();

    model::Dial *get_vDial();
    std::string get_unit(int level);
    double get_math_scale();

    const double *get_math(uint64_t start);
    void get_math_envelope_section(EnvelopeSection &s,
        uint64_t start, uint64_t end, float min_length);

    void calc_math(uint64_t mathFactor);

    /** The result of `type` on two values in volts (calc_math divides it by the factor). */
    static double apply(MathType type, double a, double b);

    /**
     * Copies every `stride`-th value of `src[0, avail)` from `first` on, at most
     * `count` values counted in samples, into `out`. The range is clamped to
     * `avail`; nothing is copied when `first` is past it or `stride` is 0.
     */
    static void select_range(const std::vector<double> &src, uint64_t avail,
        uint64_t first, uint64_t count, uint64_t stride, std::vector<double> &out);

    /**
     * Reads the result as `select_range` does, without waiting: returns
     * false when a calculation holds the data.
     */
    bool read_range(uint64_t first, uint64_t count, std::vector<double> &out,
        uint64_t stride = 1);
    void reallocate_envelope(Envelope &e);
    void append_to_envelope_level(bool header);

signals:

private:
    pv::SigSession  *_session;
    model::DsoSignal *_dsoSig1;
    model::DsoSignal *_dsoSig2;

    MathType _type;
    uint64_t _sample_num;
    uint64_t _total_sample_num;
    math_state _math_state;

    struct Envelope _envelope_level[ScaleStepCount];
    std::vector<double> _math;

    bool _envelope_en;
    bool _envelope_done;
};

} // namespace data
} // namespace pv

#endif // DSVIEW_PV_DATA_MATHSTACK_H
