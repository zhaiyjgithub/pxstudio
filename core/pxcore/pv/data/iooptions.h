/*
 * This file is part of the PXTOOL project.
 * PXTOOL is based on PulseView.
 *
 * Copyright (C) 2026 DreamSourceLab <support@dreamsourcelab.com>
 *
 * This program is free software; you can redistribute it and/or modify
 * it under the terms of the GNU General Public License as published by
 * the Free Software Foundation; either version 2 of the License, or
 * (at your option) any later version.
 */

#ifndef DSVIEW_PV_DATA_IOOPTIONS_H
#define DSVIEW_PV_DATA_IOOPTIONS_H







#include <string>
#include <vector>
#include <map>
#include "../util/value.h"
#include "libsigrok.h"

namespace pv {
namespace data {

class IoOptions {
public:
    explicit IoOptions(const sr_option *const *options);
    static IoOptions fromValues(const std::map<std::string, pv::util::Value> &values);

    pv::util::Value value(const std::string &id) const;
    void set(const std::string &id, const pv::util::Value &value);
    bool empty() const;
    GHashTable *toGHashTable() const;

private:
    struct Entry {
        std::string typeSignature;
        std::vector<pv::util::Value> allowedValues;
        pv::util::Value value;
    };

    std::map<std::string, Entry> entries_;
};

} // namespace data
} // namespace pv

#endif // DSVIEW_PV_DATA_IOOPTIONS_H
