/*
 * This file is part of the PXTOOL project.
 * PXTOOL is based on PulseView.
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

#include <string>
#include <libsigrokdecode.h>
  
#include "decode/annotation.h"
#include "decode/rowdata.h"
#include "decoderstack.h"
#include "decodermodel.h"

using namespace boost;
using namespace std;

namespace pv {
namespace data {

DecoderModel::DecoderModel()
    : _decoder_stack(NULL)
{
}

void DecoderModel::setDecoderStack(DecoderStack *decoder_stack)
{
    _decoder_stack = decoder_stack;
}
 
int DecoderModel::rowCount() const
{
    if (_decoder_stack)
        return _decoder_stack->list_annotation_size();
    else
        return 100;
}
int DecoderModel::columnCount() const
{
    if (_decoder_stack)
        return _decoder_stack->list_rows_size();
    else
        return 1;
}

std::string DecoderModel::cellText(int row, int column) const
{
    if (_decoder_stack) {
        pv::data::decode::Annotation ann;
        if (_decoder_stack->list_annotation(&ann, column, row)) {
            return ann.annotations().at(0);
        }
    }
    return std::string();
}

std::string DecoderModel::columnTitle(int column) const
{
    if (_decoder_stack) {
        std::string title;
        if (_decoder_stack->list_row_title(column, title))
            return title;
    }
    return std::string();
}

} // namespace data
} // namespace pv
