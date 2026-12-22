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

#ifndef DSVIEW_PV_DATA_DECODERMODEL_H
#define DSVIEW_PV_DATA_DECODERMODEL_H

#include <string>
  
#include "decode/rowdata.h"

namespace pv {
namespace data {

class DecoderStack;

namespace decode {
class Annotation;
class Decoder;
class Row;
}

// A table view of the annotations of a decoder stack: one column per decoder row.
class DecoderModel
{
public:
    DecoderModel();
    int rowCount() const;
    int columnCount() const;
    // The first annotation text of the cell ("" when there is none).
    std::string cellText(int row, int column) const;
    // The row title of a column ("" when unknown).
    std::string columnTitle(int column) const;

    void setDecoderStack(DecoderStack *decoder_stack);

    inline  DecoderStack* getDecoderStack(){
        return _decoder_stack;
    }

private:
    DecoderStack   *_decoder_stack;
};

} // namespace data
} // namespace pv

#endif // DSVIEW_PV_DATA_DECODERMODEL_H
