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
 * Golden data generator. It runs the Qt based code (QJsonDocument, QString, QDateTime,
 * pv::StoreSession) once and writes what it produced into core/pxcore/test/golden/, so
 * the Qt-free replacements can be compared with it byte for byte. Built only with
 * -DPXCORE_GOLDEN_GEN=ON and deleted together with Qt (design P7).
 *
 *   pxcore_golden_gen <out dir> <resources dir> <lib dir>
 *
 * Files written:
 *   json_cases.txt     name TAB input JSON TAB Qt compact TAB Qt indented  (ERR: Qt rejected it)
 *   strutil_cases.txt  op TAB input TAB result                              (QString behaviour)
 *   timeutil_cases.txt pattern TAB epoch ms TAB UTC text                    (QDateTime::toString)
 *   session.dsl        StoreSession output of the demo "protocol" pattern
 *   session.dsc        a session configuration document (.dsc) in the bridge's key layout
 */
#include <cstdio>
#include <cstdlib>
#include <cmath>
#include <string>
#include <vector>
#include <QByteArray>
#include <QCoreApplication>
#include <QDateTime>
#include <QFileInfo>
#include <QLocale>
#include <QFile>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QJsonValue>
#include <QString>
#include <QStringList>
#include <QTimeZone>
#include "../golden_fixture.h"

namespace {

// Tabs, newlines and backslashes (and other control bytes) escaped so a case is one line.
QByteArray esc(const QByteArray &in)
{
    QByteArray out;
    for (unsigned char c : in) {
        if (c == '\\')
            out += "\\\\";
        else if (c == '\t')
            out += "\\t";
        else if (c == '\n')
            out += "\\n";
        else if (c == '\r')
            out += "\\r";
        else if (c < 0x20 || c == 0x7f)
            out += QByteArray("\\x") + QByteArray::number(c, 16).rightJustified(2, '0');
        else
            out += static_cast<char>(c);
    }
    return out;
}

bool write(const QString &dir, const char *name, const QByteArray &data)
{
    QFile f(dir + "/" + name);
    if (!f.open(QIODevice::WriteOnly | QIODevice::Truncate)) {
        fprintf(stderr, "cannot write %s\n", qPrintable(f.fileName()));
        return false;
    }
    f.write(data);
    return true;
}

struct JsonCase
{
    const char *name;
    const char *text;
};

// Texts a Qt document is built from. Numbers, strings and containers the code writes
// (decoder options, channel and trigger settings, annotations) and the edge cases of
// the writer.
const JsonCase kJsonCases[] = {
    {"empty_object", "{}"},
    {"empty_array", "[]"},
    {"nested_empty", "{\"a\":{},\"b\":[],\"c\":[{}],\"d\":[[]],\"e\":{\"f\":{}}}"},
    {"key_order", "{\"z\":1,\"a\":2,\"m\":3,\"B\":4,\"b\":5,\"10\":6,\"9\":7,\"\":8,\"a b\":9,\"a_b\":10}"},
    {"key_order_unicode", "{\"\\u00e9\":1,\"z\":2,\"Z\":3,\"\\uffff\":4,\"\\ud83d\\ude00\":5,\"\\ue000\":6,\"\\u4e2d\":7,\"e\":8}"},
    {"duplicate_keys", "{\"a\":1,\"a\":2,\"b\":3}"},
    {"ints", "[0,-1,1,5,255,65535,2147483647,-2147483648,4294967295,9007199254740992,9007199254740993]"},
    {"int64_limits", "[9223372036854775807,-9223372036854775808]"},
    {"beyond_int64", "[9223372036854775808,18446744073709551615,18446744073709551616,-9223372036854775809,12345678901234567890]"},
    {"doubles_plain", "[0.1,0.2,0.3,1.5,-1.5,2.5,0.5,100.25,3.14159,2.718281828459045]"},
    {"doubles_integral", "[1.0,-1.0,0.0,100.0,1e2,1E2,1e0,5.00,123456789.0,1e15,1e16,1e17,1e18]"},
    {"doubles_big", "[1e19,1e20,1e21,1e22,1e23,1.5e300,1.7976931348623157e308,9.2233720368547758e18,9.3e18,-9.3e18,1.8446744073709552e19]"},
    {"doubles_small", "[1e-1,1e-2,1e-3,1e-4,1e-5,1e-6,1e-7,0.00001234,0.0001234,1.5e-10,5e-324,2.2250738585072014e-308]"},
    {"negative_zero", "[-0.0,-0,0.0,0]"},
    {"third", "[0.3333333333333333,0.6666666666666666,0.14285714285714285,1.0000000000000002,0.9999999999999999]"},
    {"round_trip_17", "[0.1234567890123456789,123456.7890123456789,1234567890.1234567,4.35,0.07,1.1,2.2,3.3,1e100]"},
    {"exponent_forms", "[1e+2,1e-2,1.5E+3,2.5e-3,12e1,0.5e1]"},
    {"srate_like", "[1000000,1e6,100000000,2e8,1.25e8,50000000.5,0.000001]"},
    {"strings_basic", "{\"s\":\"hello\",\"empty\":\"\",\"space\":\" \"}"},
    {"strings_escapes", "[\"\\\"\",\"\\\\\",\"\\/\",\"/\",\"\\b\",\"\\f\",\"\\n\",\"\\r\",\"\\t\",\"a\\\"b\\\\c\"]"},
    {"strings_control", "[\"\\u0000\",\"\\u0001\",\"\\u0007\",\"\\u000b\",\"\\u001f\",\"\\u007f\",\"\\u0080\",\"\\u009f\"]"},
    {"strings_unicode", "[\"\\u00e9\",\"\\u4e2d\\u6587\",\"\\ud83d\\ude00\",\"\\u2028\",\"\\u2029\",\"\\ufeff\",\"\\ufffd\",\"caf\\u00e9\"]"},
    {"strings_raw_utf8", "[\"é\",\"中文\",\"😀\",\"Ω≈ç√\"]"},
    {"strings_lone_surrogate", "[\"\\ud800\",\"\\udc00\",\"a\\ud83db\"]"},
    {"strings_long", "{\"k\":\"0123456789012345678901234567890123456789012345678901234567890123456789\"}"},
    {"bool_null", "[true,false,null,{\"t\":true,\"f\":false,\"n\":null}]"},
    {"nested_arrays", "[[1,2],[3,[4,5,[6]]],[],[[]],[[],[]]]"},
    {"nested_objects", "{\"a\":{\"b\":{\"c\":{\"d\":[1,{\"e\":null}]}}},\"z\":{}}"},
    {"mixed_array", "[1,\"two\",3.5,true,null,[],{},{\"k\":[1]}]"},
    {"decoder_like", "[{\"id\":\"uart_c\",\"show\":{\"uart_c\":true,\"i2c_c\":false},\"channel\":[{\"rx\":0},{\"tx\":1}],\"options\":{\"baudrate\":115200,\"parity\":\"none\",\"inv_rx\":\"no\",\"x\":1.5},\"stacked decoders\":[]}]"},
    {"config_like", "{\"Version\":3,\"Device\":\"virtual-demo\",\"DeviceMode\":0,\"Title\":\"PXStudio\",\"Sample rate\":\"1000000\",\"Sample limit\":\"65536\",\"Operation Mode\":0,\"Pattern Mode\":\"protocol\",\"channel\":[{\"index\":0,\"type\":10000,\"enabled\":true,\"name\":\"CH 0\",\"colour\":\"default\"}]}"},
    {"whitespace_input", " \n\t{ \"a\" :\n[ 1 , 2 ] ,\r\n \"b\" : { } } \n"},
    {"deep_nesting", "[[[[[[[[[[[[[[[[1]]]]]]]]]]]]]]]]"},
    // Inputs Qt must refuse (or accept in a way the replacement has to mirror).
    {"err_empty", ""},
    {"err_garbage", "not json"},
    {"err_trailing_comma", "[1,2,]"},
    {"err_object_trailing_comma", "{\"a\":1,}"},
    {"err_leading_zero", "[01]"},
    {"err_single_quote", "{'a':1}"},
    {"err_unterminated", "{\"a\":[1,2"},
    {"err_trailing_text", "{} x"},
    {"err_comment", "[1,/*c*/2]"},
    {"err_nan", "[NaN]"},
    {"err_plus", "[+1]"},
    {"err_hex", "[0x10]"},
    {"err_dot_only", "[.5]"},
    {"err_trailing_dot", "[5.]"},
    {"err_control_in_string", "[\"a\tb\"]"},
    {"err_bad_escape", "[\"\\x\"]"},
    {"err_bad_unicode", "[\"\\u12\"]"},
    {"err_bare_scalar_number", "5"},
    {"err_bare_scalar_string", "\"x\""},
    {"err_bare_scalar_null", "null"},
    {"err_two_docs", "[][]"},
    {"err_invalid_utf8", "[\"\xff\xfe\"]"},
    {"err_bom", "\xef\xbb\xbf[1]"},
};

QByteArray json_corpus()
{
    QByteArray out;
    for (const JsonCase &c : kJsonCases) {
        const QByteArray text(c.text);
        QJsonParseError err;
        const QJsonDocument doc = QJsonDocument::fromJson(text, &err);
        QByteArray compact = "ERR", indented = "ERR";
        if (err.error == QJsonParseError::NoError && !doc.isNull()) {
            compact = doc.toJson(QJsonDocument::Compact);
            indented = doc.toJson(QJsonDocument::Indented);
        }
        out += QByteArray(c.name) + "\t" + esc(text) + "\t" + esc(compact) + "\t" + esc(indented) + "\n";
    }
    // Values the text form cannot hold: built through the Qt API. The replacement test
    // builds the same value by name.
    auto built = [&](const char *name, const QJsonArray &a) {
        const QJsonDocument doc(a);
        out += QByteArray(name) + "\t<built>\t" + esc(doc.toJson(QJsonDocument::Compact)) + "\t"
            + esc(doc.toJson(QJsonDocument::Indented)) + "\n";
    };
    built("built_nonfinite", QJsonArray{QJsonValue(std::nan("")), QJsonValue(INFINITY), QJsonValue(-INFINITY)});
    built("built_int_types", QJsonArray{QJsonValue(5), QJsonValue(static_cast<qint64>(-5)),
                                         QJsonValue(static_cast<qint64>(9007199254740993LL)),
                                         QJsonValue(static_cast<double>(5)), QJsonValue(1.5)});
    built("built_quint64_max", QJsonArray{QJsonValue(static_cast<double>(UINT64_MAX)), QJsonValue(static_cast<double>(INT64_MAX))});
    return out;
}

struct StrCase
{
    const char *op;
    const char *input;
};

const char *kIntInputs[] = {
    "0", "1", "-1", "+5", "42", " 42", "42 ", " 42 ", "\t42\n", "", " ", "-", "+", "4 2", "42x", "x42", "1,000",
    "1_000", "2147483647", "2147483648", "-2147483648", "-2147483649", "9223372036854775807",
    "9223372036854775808", "-9223372036854775808", "-9223372036854775809", "18446744073709551615",
    "18446744073709551616", "007", "0x10", "0X1F", "ff", "FF", "-ff", "0xff", "1.5", "1e3", "٣", "-0", "+0",
    "0b11", "08", "12abc", "--1", "+-1", "z", "Z",
};

const char *kDoubleInputs[] = {
    "0", "1", "-1", "+1", "1.5", "-1.5", ".5", "5.", "-.5", "1e3", "1E3", "1e+3", "1e-3", "1e", "e3", ".", "-", "",
    " 1.5 ", "1.5x", "1,5", "1 5", "inf", "-inf", "Inf", "INF", "infinity", "nan", "NaN", "-nan", "1e400", "-1e400",
    "1e-400", "0x10", "0x1p3", "123456789012345678901234567890", "0.1", "1.7976931348623157e308",
    "4.9e-324", "00012.5", "1.5e", "1.5e+", "--1", "+-1", "1.2.3", "\t7\n",
};

const double kNumbers[] = {0, 1, -1, 0.5, 0.1, 1.5, 100, 1000000, 123456.789, 1234567.0, 0.0001, 0.00001, 1e-5, 1e5,
                          1e6, 1e15, 1e16, 1e21, 1e22, 3.14159265358979, 2.5, 0.3333333333333333, 1.0 / 3.0,
                          -0.0, 12345.678, 99999.95, 999999.5, 0.000123456789, 1e-10, 5e-324, 1.7976931348623157e308,
                          8.0, 16000000.0, 4294967296.0, 0.07, 1e100};

QByteArray strutil_corpus()
{
    QByteArray out;
    auto line = [&](const char *op, const QByteArray &input, const QByteArray &result) {
        out += QByteArray(op) + "\t" + esc(input) + "\t" + esc(result) + "\n";
    };
    for (const char *s : kIntInputs) {
        const QString q = QString::fromUtf8(s);
        bool ok = false;
        int i = q.toInt(&ok);
        line("toInt", s, ok ? QByteArray::number(i) : QByteArray("FAIL"));
        qint64 l = q.toLongLong(&ok);
        line("toLongLong", s, ok ? QByteArray::number(l) : QByteArray("FAIL"));
        quint64 u = q.toULongLong(&ok);
        line("toULongLong", s, ok ? QByteArray::number(u) : QByteArray("FAIL"));
        uint ui = q.toUInt(&ok);
        line("toUInt", s, ok ? QByteArray::number(ui) : QByteArray("FAIL"));
        i = q.toInt(&ok, 16);
        line("toInt16", s, ok ? QByteArray::number(i) : QByteArray("FAIL"));
        u = q.toULongLong(&ok, 16);
        line("toULongLong16", s, ok ? QByteArray::number(u) : QByteArray("FAIL"));
        i = q.toInt(&ok, 0);
        line("toInt0", s, ok ? QByteArray::number(i) : QByteArray("FAIL"));
    }
    for (const char *s : kDoubleInputs) {
        bool ok = false;
        const double d = QString::fromUtf8(s).toDouble(&ok);
        line("toDouble", s, ok ? QByteArray::number(d, 'g', QLocale::FloatingPointShortest) : QByteArray("FAIL"));
    }
    for (double v : kNumbers) {
        const QByteArray in = QByteArray::number(v, 'g', QLocale::FloatingPointShortest);
        line("number_g", in, QString::number(v).toUtf8());
        line("number_g_shortest", in, QString::number(v, 'g', QLocale::FloatingPointShortest).toUtf8());
        line("number_f_shortest", in, QString::number(v, 'f', QLocale::FloatingPointShortest).toUtf8());
        line("number_e_shortest", in, QString::number(v, 'e', QLocale::FloatingPointShortest).toUtf8());
        line("number_f2", in, QString::number(v, 'f', 2).toUtf8());
        line("number_f0", in, QString::number(v, 'f', 0).toUtf8());
        line("number_e3", in, QString::number(v, 'e', 3).toUtf8());
        line("number_g3", in, QString::number(v, 'g', 3).toUtf8());
        line("number_g10", in, QString::number(v, 'g', 10).toUtf8());
        line("number_G", in, QString::number(v, 'G', 4).toUtf8());
    }
    line("number_nan", "nan", QString::number(std::nan("")).toUtf8());
    line("number_inf", "inf", QString::number(INFINITY).toUtf8());
    line("number_ninf", "-inf", QString::number(-INFINITY).toUtf8());
    const qint64 ints[] = {0, 1, -1, 7, 255, -255, 4096, 65535, 2147483647, -2147483648LL, INT64_MAX, INT64_MIN};
    for (qint64 v : ints) {
        const QByteArray in = QByteArray::number(v);
        line("int_dec", in, QString::number(v).toUtf8());
        line("int_hex", in, QString::number(v, 16).toUtf8());
        line("int_bin", in, QString::number(v, 2).toUtf8());
        line("arg_w6_hex0", in, QString("%1").arg(v, 6, 16, QChar('0')).toUtf8());
        line("arg_w6_dec_sp", in, QString("%1").arg(v, 6, 10, QChar(' ')).toUtf8());
        line("arg_w6_dec0", in, QString("%1").arg(v, 6, 10, QChar('0')).toUtf8());
        line("arg_w2_hex0", in, QString("%1").arg(v, 2, 16, QChar('0')).toUtf8());
    }
    const quint64 uints[] = {0, 1, 255, 65535, 4294967295ULL, UINT64_MAX};
    for (quint64 v : uints) {
        const QByteArray in = QByteArray::number(v);
        line("uint_dec", in, QString::number(v).toUtf8());
        line("uint_hex", in, QString::number(v, 16).toUtf8());
        line("uarg_w8_hex0", in, QString("%1").arg(v, 8, 16, QChar('0')).toUtf8());
    }
    const char *texts[] = {"", " ", "abc", "  abc  ", "\t\nabc \r\n", "A b C", "ÄÖü", "Mixed Case 123", "a,b,,c", ",a,", "a", "x--y--z", "foo.bar.dsl", "no_suffix", ".hidden", "a.b.c", "dir/file.name.ext", "dir.d/file", "\xe4\xb8\xad\xe6\x96\x87", "\xf0\x9f\x98\x80x"};
    for (const char *t : texts) {
        const QString q = QString::fromUtf8(t);
        line("trimmed", t, q.trimmed().toUtf8());
        line("lower", t, q.toLower().toUtf8());
        line("upper", t, q.toUpper().toUtf8());
        line("split_comma_keep", t, q.split(',', Qt::KeepEmptyParts).join("|").toUtf8() + "#" + QByteArray::number(q.split(',', Qt::KeepEmptyParts).size()));
        line("split_comma_skip", t, q.split(',', Qt::SkipEmptyParts).join("|").toUtf8() + "#" + QByteArray::number(q.split(',', Qt::SkipEmptyParts).size()));
        line("split_dd_keep", t, q.split("--", Qt::KeepEmptyParts).join("|").toUtf8() + "#" + QByteArray::number(q.split("--", Qt::KeepEmptyParts).size()));
        line("replace_a", t, QString(q).replace("a", "XY").toUtf8());
        line("replace_dot", t, QString(q).replace(".", "").toUtf8());
        line("starts_a", t, q.startsWith("a") ? "1" : "0");
        line("ends_dsl", t, q.endsWith(".dsl") ? "1" : "0");
        line("size", t, QByteArray::number(q.size()));
        line("suffix", t, QFileInfo(q).suffix().toUtf8());
        line("completeBaseName", t, QFileInfo(q).completeBaseName().toUtf8());
        line("fileName", t, QFileInfo(q).fileName().toUtf8());
    }
    return out;
}

// QDateTime::toString on fixed UTC instants, with the patterns pxcore used and a few
// more that exercise each letter.
QByteArray timeutil_corpus()
{
    QByteArray out;
    const char *patterns[] = {"hh:mm:ss.zzz", "-yyMMdd-hhmmss", "yyyy-MM-dd HH:mm:ss", "yyyy-MM-dd'T'HH:mm:ss.zzz'Z'",
                              "yy/MM/dd", "HH.mm", "yyyyMMdd_HHmmss_zzz"};
    const qint64 instants[] = {0, 1, 999, 1000, 86399999, 951782400000LL, 1709164800123LL, 1735689599999LL,
                               4102444800000LL, 1234567890123LL, 1700000000007LL, -1, -86400000LL, 253402300799000LL};
    for (const char *p : patterns) {
        for (qint64 ms : instants) {
            const QDateTime dt = QDateTime::fromMSecsSinceEpoch(ms, QTimeZone::UTC);
            out += QByteArray(p) + "\t" + QByteArray::number(ms) + "\t" + esc(dt.toString(QString::fromUtf8(p)).toUtf8()) + "\n";
        }
    }
    for (qint64 ms : instants) {
        const QDateTime dt = QDateTime::fromMSecsSinceEpoch(ms, QTimeZone::UTC);
        out += QByteArray("ISODateWithMs") + "\t" + QByteArray::number(ms) + "\t" + esc(dt.toString(Qt::ISODateWithMs).toUtf8()) + "\n";
    }
    return out;
}

} // namespace

namespace golden {

// The .dsc in the bridge's gen_config_json key layout (QString::number for 64-bit and
// float options, plain ints and bools, a channels array, doubles for scales).
static QJsonObject session_config()
{
    QJsonObject root;
    root["Version"] = 3;
    root["Device"] = QString("virtual-demo");
    root["DeviceMode"] = 0;
    root["Title"] = QString("PXStudio");
    root["Operation Mode"] = 0;
    root["Pattern Mode"] = QString("protocol");
    root["Sample rate"] = QString::number(static_cast<quint64>(1000000));
    root["Sample limit"] = QString::number(static_cast<quint64>(65536));
    root["Horizontal trigger position"] = static_cast<int>(50);
    root["Voltage factor"] = QString::number(0.1);
    root["Test mode"] = false;
    root["Unicode name"] = QString::fromUtf8("通道 é \"quoted\" \\ /");
    QJsonArray channels;
    for (int i = 0; i < 4; i++) {
        QJsonObject o;
        o["index"] = i;
        o["type"] = 10000;
        o["enabled"] = i != 3;
        o["name"] = QString("CH %1").arg(i);
        o["colour"] = i == 0 ? QString("default") : QString("#%1").arg(0x20ff40 + i * 0x010101, 6, 16, QChar('0'));
        o["view_index"] = i;
        o["vdiv"] = static_cast<qint64>(1000 << i);
        o["vpos"] = 0.25 * i - 0.5;
        o["zoom"] = 1.0e-7 * (i + 1);
        channels.append(o);
    }
    root["channel"] = channels;
    QJsonObject trigger;
    trigger["enabled"] = false;
    trigger["position"] = 50;
    trigger["stages"] = QJsonArray();
    trigger["options"] = QJsonObject();
    root["trigger"] = trigger;
    root["measure"] = QJsonArray{1, 2.5, QJsonValue(), QString("x")};
    return root;
}

inline bool write_session_files(const QString &out_dir, const char *resources, const char *lib)
{
    const QByteArray dsc = QJsonDocument(session_config()).toJson();
    if (!write(out_dir, "session.dsc", dsc))
        return false;
    const QString dsl = out_dir + "/session.dsl";
    QFile::remove(dsl);
    return save_fixture(resources, lib, dsc.toStdString(), dsl.toStdString());
}

} // namespace golden

int main(int argc, char **argv)
{
    if (argc < 4) {
        fprintf(stderr, "usage: %s <out dir> <resources dir> <lib dir>\n", argv[0]);
        return 2;
    }
    QCoreApplication app(argc, argv);
    pv::util::EventLoop loop; // the session fixture waits on it
    pv::util::EventLoop::set_instance(&loop);
    const QString out = QString::fromUtf8(argv[1]);
    bool ok = true;
    ok = write(out, "json_cases.txt", json_corpus()) && ok;
    ok = write(out, "strutil_cases.txt", strutil_corpus()) && ok;
    ok = write(out, "timeutil_cases.txt", timeutil_corpus()) && ok;
    ok = golden::write_session_files(out, argv[2], argv[3]) && ok;
    return ok ? 0 : 1;
}
