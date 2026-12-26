/*
 * This file is part of the PXTOOL project.
 *
 * Copyright (C) 2026 DreamSourceLab <support@dreamsourcelab.com>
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

/*
 * The C++ side of the Rust bridge (ext/pxstudio-core/src/ffi.rs): a thin
 * adapter over pxcore's service layer (pv::api::SessionService) plus the
 * few session calls the service layer has no plain-data form for yet
 * (view state, paged annotations, save/export). Only cxx types and the
 * shared structs cross this header; pxcore stays in bridge.cpp.
 *
 * Every function runs on the core thread (the one that owns pv::util::EventLoop), except
 * wake_core(), store_wait() and the render_* queries, which any thread may
 * call (the render_* ones are for the GPU renderer's thread).
 */

#pragma once

#include <cstdint>
#include "rust/cxx.h"

namespace pxbridge {

struct CoreOptions;
struct DeviceEntry;
struct SessionRaw;
struct SessionCreateRaw;
struct ConfigSkipRaw;
struct ConfigLoadRaw;
struct DeviceDetail;
struct CaptureRaw;
struct SampleConfigRaw;
struct GlitchChannelRaw;
struct GlitchStateRaw;
struct TraceRaw;
struct ChannelConfigRaw;
struct DsoMeasurementRaw;
struct MathStateRaw;
struct FunctionStateRaw;
struct ViewRaw;
struct MeasurementRaw;
struct EdgeCountRaw;
struct PulseRaw;
struct LogicRunRaw;
struct LogicRunsRaw;
struct AnalogBlockRaw;
struct DisplayOptionsRaw;
struct DecoderDescRaw;
struct KeyValue;
struct ChannelBinding;
struct StackedRaw;
struct DecoderRaw;
struct AnnotationPageRaw;
struct AnnotationSearchRaw;
struct DecoderLoadRaw;
struct ExportFormatRaw;
struct ImportFormatRaw;
struct ImportPlanRaw;
struct ExportOptionValueRaw;
struct ExportRequestRaw;
struct StoreProgressRaw;
struct DataInfoRaw;
struct LogicColumnsRaw;
struct AnalogColumnsRaw;
struct MathColumnsRaw;
struct SpectrumRaw;
struct XyPointsRaw;
struct AnnSpansRaw;
struct TriggerStageRaw;
struct LogicTriggerRaw;
struct DsoTriggerRaw;
struct TriggerCapsRaw;
struct SearchRaw;
struct DeviceOptionRaw;

// ---- lifecycle ----
void init_core(const CoreOptions &options);
int32_t exec_core();
void wake_core();

// ---- devices ----
rust::Vec<DeviceEntry> device_list();
DeviceDetail current_device();
void open_device(rust::Str id);
rust::Vec<DecoderLoadRaw> open_file(rust::Str path);
void store_config(rust::Str path);
ConfigLoadRaw load_config(rust::Str path);
ConfigLoadRaw default_config();
// ---- sessions ----
rust::Vec<SessionRaw> session_list();
SessionCreateRaw session_create(rust::Str path);
void session_activate(int32_t id);
void session_close(int32_t id);

// ---- capture ----
CaptureRaw capture_status();
void start_capture(bool instant);
void stop_capture();
SampleConfigRaw sample_config();
void set_sample_rate(uint64_t rate);
void set_sample_limit(uint64_t limit);
void set_timebase(uint64_t ns);
void set_work_mode(int32_t mode);
void set_collect_mode(int32_t mode);
void set_repeat_interval(double seconds);
void set_demo_pattern(rust::Str pattern);
// ---- device options ----
rust::Vec<DeviceOptionRaw> list_device_options();
void set_device_option(rust::Str id, int32_t given, bool bool_value,
                       double number_value, rust::Str choice_value);

// ---- traces ----
rust::Vec<TraceRaw> traces();
void set_trace_name(int32_t index, rust::Str name);
void set_trace_enabled(int32_t index, bool enabled);
void set_trace_color(int32_t index, uint32_t color);

// ---- channel configuration (oscilloscope / analog) ----
rust::Vec<ChannelConfigRaw> channel_configs();
void set_channel_config(int32_t index, bool has_vdiv, uint64_t vdiv, bool has_offset, int32_t offset,
                        bool has_coupling, int32_t coupling, bool has_factor, uint64_t factor);
void dso_auto_set(int32_t channel);
rust::Vec<DsoMeasurementRaw> dso_measurements();
// ---- functions (math, FFT, XY) ----
FunctionStateRaw functions_state();
void set_math(bool has_enabled, bool enabled, bool has_op, int32_t op, bool has_sources, int32_t source1,
              int32_t source2, bool has_vdiv, uint64_t vdiv, bool has_zero, double zero);
void set_fft(bool has_enabled, bool enabled, bool has_source, int32_t source, bool has_length, uint64_t length,
             bool has_interval, int32_t interval, bool has_window, int32_t window, bool has_dc, bool dc_ignored,
             bool has_y_mode, int32_t y_mode, bool has_dbv, int32_t dbv_range);
void fft_zoom(double steps, double anchor);
void fft_pan(double delta);
void fft_zoom_fit();
void set_xy(bool has_enabled, bool enabled, bool has_x, int32_t x, bool has_y, int32_t y, bool has_percent,
            int32_t percent);

// ---- view state ----
ViewRaw view_state();
void set_view_width(int32_t width);
void view_zoom(double steps, int32_t anchor);
void view_fit();
void view_show_region(uint64_t start, uint64_t end);
void view_set_scale_offset(double scale, int64_t offset);
uint64_t add_cursor(uint64_t sample);
void move_cursor(uint64_t key, uint64_t sample);
void remove_cursor(uint64_t key);
void clear_cursors();
void set_measure_point(int32_t channel, uint64_t sample);
void clear_measure_point();
rust::Vec<MeasurementRaw> measurements();
PulseRaw pulse_at(int32_t channel, uint64_t sample);
EdgeCountRaw count_edges(int32_t channel, uint64_t start, uint64_t end);
LogicRunsRaw logic_runs(int32_t channel, uint64_t start, uint64_t end, uint64_t max_runs);
AnalogBlockRaw analog_block(int32_t channel, uint64_t start, uint64_t end, uint64_t max_points);

// ---- log ----
void set_log_level(int32_t level);

// ---- display options ----
DisplayOptionsRaw display_options();
void set_display_options(bool auto_scroll, bool trig_pos_middle, bool used_abort_data);

// ---- decoders ----
rust::Vec<DecoderDescRaw> available_decoders();
rust::String add_decoder(rust::Str id, rust::Vec<KeyValue> options,
                         rust::Vec<ChannelBinding> channels, rust::Str label,
                         rust::Str stack_on);
void update_decoder(rust::Str instance_id, rust::Vec<KeyValue> options,
                    rust::Vec<ChannelBinding> channels, rust::Str label);
void remove_decoder(rust::Str instance_id);
/* Removes the stacked layer `index` (0 is the first above the decoder) and
 * the layers above it. */
void remove_stacked_decoder(rust::Str instance_id, uint32_t index);
void update_stacked_decoder(rust::Str instance_id, uint32_t index, rust::Vec<KeyValue> options);
void set_decoder_lane_shown(rust::Str instance_id, int32_t lane, bool shown);
void set_decoder_layer_shown(rust::Str instance_id, uint32_t layer, bool shown);
void set_decode_range(rust::Str instance_id, bool has_range, uint64_t start, uint64_t end);
void set_annotation_format(rust::Str instance_id, rust::Str format);
rust::Vec<DecoderRaw> decoders();
AnnotationPageRaw annotations(rust::Str instance_id, int32_t row,
                              uint64_t start, uint64_t end,
                              uint64_t offset, uint32_t limit, bool time_order);
AnnotationSearchRaw search_annotations(rust::Str instance_id, rust::Str keyword,
                                       int32_t row, bool case_sensitive, uint32_t limit);
rust::Vec<DecoderLoadRaw> load_decoders(rust::Str json);

// ---- trigger ----
TriggerCapsRaw trigger_capabilities();
LogicTriggerRaw logic_trigger();
void set_logic_trigger(const LogicTriggerRaw &trigger);
DsoTriggerRaw dso_trigger();
void set_dso_trigger(const DsoTriggerRaw &trigger);

// ---- glitch filter ----
GlitchStateRaw glitch_state();
uint64_t glitch_apply(const rust::Vec<GlitchChannelRaw> &channels);
void glitch_clear();
// ---- search ----
/* The next (forward) or previous match of `pattern` (one of 0 1 X R F C per
 * channel) after or before sample `from`; -1 when there is none. */
int64_t search(uint64_t from, bool forward, rust::Str pattern);
/* Every match in order, at most `limit`. */
SearchRaw search_all(rust::Str pattern, uint32_t limit);
// ---- files ----
rust::Vec<ExportFormatRaw> export_formats();
rust::Vec<ImportFormatRaw> import_formats();
ImportPlanRaw import_plan(rust::Str path, rust::Str format);
int32_t import_file(rust::Str path, rust::Str format, const rust::Vec<ExportOptionValueRaw> &values);
void store_start(bool save, rust::Str path, rust::Str format, const ExportRequestRaw &request);
void store_cancel();
bool store_cancelled();
void store_wait();
StoreProgressRaw store_progress();
void store_finish();

// ---- render queries (any thread; never block on the core thread) ----
DataInfoRaw render_data_info();
LogicColumnsRaw render_logic_columns(int32_t channel, double start, double samples_per_column,
                                     uint32_t columns);
AnalogColumnsRaw render_analog_columns(int32_t channel, double start, double samples_per_column,
                                       uint32_t columns);
MathColumnsRaw render_math_columns(double start, double samples_per_column, uint32_t columns);
SpectrumRaw render_spectrum(uint32_t columns);
XyPointsRaw render_xy_points(uint32_t max_points);
AnnSpansRaw render_decode_spans(rust::Str instance_id, int32_t row, double start,
                                double samples_per_column, uint32_t columns, uint32_t max_spans);

} // namespace pxbridge
