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

#ifndef PXCORE_PV_MODEL_VIEWSTATE_H
#define PXCORE_PV_MODEL_VIEWSTATE_H

#include <stdint.h>
#include <functional>
#include <list>
#include <mutex>

#include "color.h"

namespace pv {

class SigSession;

namespace model {

/** A time cursor. `key` is stable for the cursor's lifetime. */
struct Cursor
{
    uint64_t key;
    uint64_t index;   ///< sample position
    Rgba colour;
};

/**
 * Per-session view state that used to live in the Qt View: horizontal
 * viewport, time cursors, trigger cursor and the measure point. The UI
 * reports its width in pixels; everything else is in samples/seconds.
 *
 * Horizontal state keeps the former View semantics: scale() is seconds per
 * pixel and offset() the left edge in pixels.
 */
class ViewState
{
public:
    static constexpr double MinScale = 1e-15;

    explicit ViewState(SigSession *session);

    // ---- viewport ----
    void set_width(int width_px);
    int width() const { return _width; }

    double scale() const { return _scale; }
    int64_t offset() const { return _offset; }
    double max_scale() const { return _maxscale; }

    double samples_per_pixel() const;
    double offset_samples() const;
    /** Sample at pixel x, and pixel of a sample (relative to the left edge). */
    double pixel2index(double x) const;
    double index2pixel(uint64_t index) const;

    void set_scale_offset(double scale, int64_t offset);
    /** Scrolls so the newest logic data is at the right edge (DSView View::scroll_to_logic_last_data_time). */
    void scroll_to_logic_last_data();
    /** Zooms by steps (positive = in) around the pixel `anchor` (default: centre). */
    bool zoom(double steps);
    bool zoom(double steps, int anchor);
    /** Fit the whole capture into the width. */
    void auto_set_max_scale();
    void zoom_fit();
    /** Shows [start, end]; with keep, only asks for a repaint. */
    void show_region(uint64_t start, uint64_t end, bool keep);
    /** Called when a capture starts (DSView View::capture_init). */
    void capture_init();
    /** Called when the capture length / samplerate changed. */
    void update_scale_offset();

    /** DSO horizontal resolution (time base, ns/div) from the device. */
    double hori_res() const;

    /**
     * Steps the DSO time base: dir < 0 slower, > 0 faster, 0 commit current.
     * Returns the new resolution or -1. Provided by the host (it used to be
     * the sampling toolbar); without one the time base is left alone.
     */
    std::function<double(int dir)> hori_knob;

    // ---- trigger ----
    void set_trig_index(int64_t index);
    int64_t trig_index() const { return _trig_index; }
    void set_trig_hoff(double hoff) { _trig_hoff = hoff; }
    double trig_hoff() const { return _trig_hoff; }
    /** DSO auto setup asks for the trigger source to follow channel `index`. */
    void auto_trig(int index);

    // ---- cursors ----
    uint64_t add_cursor(uint64_t sample_index, Rgba colour = 0);
    bool del_cursor(uint64_t key);
    bool del_cursor_at(int pos);
    void clear_cursors();
    const std::list<Cursor>& cursors() const { return _cursors; }
    int cursor_count() const { return (int)_cursors.size(); }
    /** Sample position of the pos-th cursor, or 0. */
    uint64_t cursor_samples(int pos) const;
    bool set_cursor_index(uint64_t key, uint64_t sample_index);
    /** Scrolls so that the pos-th cursor is centred. */
    void set_cursor_middle(int pos);

    // ---- measure point (hover) ----
    void set_measure_point(int channel, uint64_t sample_index);
    void clear_measure_point();
    bool measure_point(int &channel, uint64_t &sample_index) const;

    // ---- notifications (set by the host) ----
    std::function<void()> on_changed;
    std::function<void(int)> on_auto_trig;

private:
    int64_t min_offset() const;
    int64_t max_offset() const;
    void changed();

private:
    SigSession *_session;
    int _width;
    double _scale;
    double _maxscale;
    double _minscale;
    int64_t _offset;
    int64_t _trig_index;
    double _trig_hoff;
    std::list<Cursor> _cursors;
    uint64_t _next_cursor_key;
    bool _measure_valid;
    int _measure_channel;
    uint64_t _measure_index;
};

} // namespace model
} // namespace pv

#endif
