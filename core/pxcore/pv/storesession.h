/*
 * This file is part of the PulseView project.
 * DSView is based on PulseView.
 *
 * Copyright (C) 2014 Joel Holdsworth <joel@airwebreathe.org.uk>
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

#ifndef DSVIEW_PV_STORESESSION_H
#define DSVIEW_PV_STORESESSION_H

#include <vector>
#include <cstdint>
#include <stdint.h>
#include <set>
#include <string>
#include <thread>
#include <list>
#include <memory>
#include "util/signal.h"
#include <libsigrok.h>
#include <fstream>

#include "interface/icallbacks.h"
#include "data/iooptions.h"

#include "ZipMaker.h"
#include "util/json.h"
#include "util/paths.h"

namespace pv {

class SigSession;

namespace data {
class Snapshot;
class LogicSnapshot;
class AnalogSnapshot;
class DsoSnapshot;
namespace decode {
class Decoder;
}
}

/**
 * Outcome of restoring one decoder entry from a session file.
 * saved_id is the id in the file, resolved_id the decoder actually used
 * (legacy ids such as "0:i2c" map to "i2c_c"); trace_index is the index
 * in SigSession::get_decode_signals(), or -1 when the entry was skipped.
 */
struct DecoderLoadResult
{
    std::string saved_id;
    std::string resolved_id;
    int     trace_index = -1;
    bool    missing_channels = false;
    std::string error;
};

class StoreSession
{
  
public:
    StoreSession(SigSession *session);

	~StoreSession();
    SigSession* session();
    void get_progress(uint64_t *writed, uint64_t *total);
	const std::string& error();
    bool save_start();
    bool export_start();
    bool validateExportFormat();
	void wait();
	void cancel();

private:
    void save_proc(pv::data::Snapshot *snapshot);
    void save_logic(pv::data::LogicSnapshot *logic_snapshot, bool finalize = true);
    void save_analog(pv::data::AnalogSnapshot *analog_snapshot, bool finalize = true);
    void save_dso(pv::data::DsoSnapshot *dso_snapshot);
    void save_mso(pv::data::LogicSnapshot *logic_snapshot,
                  pv::data::AnalogSnapshot *analog_snapshot);
    void abort_save(const std::string &error = std::string());
    bool meta_gen(data::Snapshot *snapshot, std::string &str);
    void export_proc(pv::data::Snapshot *snapshot);
    void export_exec(pv::data::Snapshot *snapshot);
    bool decoders_gen(std::string &str);
    bool add_saved_decoder(const std::string &saved_id,
                           std::list<pv::data::decode::Decoder*> &sub_decoders,
                           DecoderLoadResult &result);
 

public:    
    bool gen_decoders_json(util::Json &array);
    bool load_decoders(const util::Json &dec_array,
                       std::vector<DecoderLoadResult> *results = nullptr);
    std::string MakeSaveFile();
    std::string MakeExportFile();
    void setOutputFileName(const std::string &fileName)
    {
        _file_name = fileName;
        _suffix = util::suffix(fileName);
    }
    void setSelectedOutputFormatId(const std::string &format_id);
    void setSelectedOutputOptions(const data::IoOptions &options);
    bool hasExplicitSelectedOutputFormat() const;

    inline std::string GetFileName(){
        return _file_name;
    }

    bool IsLogicDataType();

    inline void SetDataRange(uint64_t start_index, uint64_t end_index){
        _start_index = start_index;
        _end_index = end_index;
    }

    // Per export, instead of the app's setting: export every sample (true)
    // or only where the data changes (false).
    inline void setExportOriginalData(bool original){
        _export_original = original ? 1 : 0;
    }
    // Logic export: only these channels (empty: all enabled ones).
    inline void setExportChannels(const std::set<int> &channels){
        _export_channels = channels;
    }
    // The save or export stopped because cancel() was called (no file is left).
    inline bool was_canceled() const{
        return _cancel_honoured;
    }
    inline bool is_busy(){
        return _is_busy;
    }

private:
    bool append_output(std::ofstream &file, GString *chunk);
    double get_integer(GVariant * var);
    void MakeChunkName(char *chunk_name, int chunk_num, int index, int type, int version);

public:
	// Emitted by the writer thread; `progress_updated()` emits.
	pv::util::Signal<> progress_updated;

public:
   ISessionDataGetter   *_sessionDataGetter;

private:
    std::string         _file_name;
    std::string         _suffix;
    SigSession      *_session;
	std::thread     _thread;
    const struct sr_output_module* _outModule;
    std::string         _selectedOutputFormatId;
    bool            _selectedOutputFormatExplicit = false;
    std::string         _selectedOptionsFormatId;
    data::IoOptions _selectedOutputOptions{nullptr};
    bool            _hasSelectedOutputOptions = false;
 
	uint64_t        _units_stored;
	uint64_t        _unit_count;
    bool            _has_error;
	std::string         _error;
    volatile bool   _canceled;
    ZipMaker        m_zipDoc;  
    uint64_t        _start_index;
    uint64_t        _end_index;
    volatile bool   _is_busy;
    volatile bool   _cancel_honoured = false;
    int             _export_original = -1; // -1: follow the app's setting
    std::set<int>   _export_channels;
};

} // pv

#endif // DSVIEW_PV_STORESESSION_H
