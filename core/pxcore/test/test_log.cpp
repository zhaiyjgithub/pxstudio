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
#include <boost/test/unit_test.hpp>
#include <QFile>
#include <QTemporaryDir>
#include "../pv/log.h"

BOOST_AUTO_TEST_SUITE(LogFile)

static QByteArray read_all(const QString &path)
{
    QFile f(path);
    return f.open(QIODevice::ReadOnly) ? f.readAll() : QByteArray();
}

BOOST_AUTO_TEST_CASE(path_override_write_append_clear)
{
    QTemporaryDir dir;
    BOOST_REQUIRE(dir.isValid());
    const QString path = dir.path() + "/test.log";
    dsv_log_init();
    dsv_set_log_path(path);
    BOOST_CHECK(get_dsv_log_path() == path);
    BOOST_CHECK(!dsv_log_file_enabled());

    dsv_log_level(3);
    dsv_log_enalbe_logfile(false);
    BOOST_CHECK(dsv_log_file_enabled());
    dsv_info("first line");
    BOOST_CHECK(read_all(path).contains("first line"));

    // Below the level nothing is written; at it, it is.
    dsv_log_level(1);
    dsv_info("quiet");
    dsv_log_level(3);
    BOOST_CHECK(!read_all(path).contains("quiet"));

    // Clearing while it is written empties the file, which goes on taking lines.
    dsv_clear_log_file();
    BOOST_CHECK(QFile::exists(path));
    BOOST_CHECK_EQUAL(read_all(path).size(), 0);
    dsv_info("second line");
    BOOST_CHECK(read_all(path).contains("second line"));

    // Off and on again with append keeps the lines; without it the file starts empty.
    dsv_remove_log_file();
    BOOST_CHECK(!dsv_log_file_enabled());
    dsv_log_enalbe_logfile(true);
    dsv_info("third line");
    BOOST_CHECK(read_all(path).contains("second line"));
    BOOST_CHECK(read_all(path).contains("third line"));
    dsv_remove_log_file();
    dsv_log_enalbe_logfile(false);
    BOOST_CHECK_EQUAL(read_all(path).size(), 0);

    // Clearing while it is not written deletes it.
    dsv_remove_log_file();
    dsv_clear_log_file();
    BOOST_CHECK(!QFile::exists(path));

    // An empty path restores the default.
    dsv_set_log_path(QString());
    BOOST_CHECK(get_dsv_log_path() != path);
    dsv_log_uninit();
}

BOOST_AUTO_TEST_SUITE_END()
