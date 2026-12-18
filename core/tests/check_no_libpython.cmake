##
## This file is part of the PXTOOL project.
##
## Copyright (C) 2026 DreamSourceLab <support@dreamsourcelab.com>
##
## This program is free software: you can redistribute it and/or modify
## it under the terms of the GNU General Public License as published by
## the Free Software Foundation, either version 2 of the License, or
## (at your option) any later version.
##
## This program is distributed in the hope that it will be useful,
## but WITHOUT ANY WARRANTY; without even the implied warranty of
## MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
## GNU General Public License for more details.
##
## You should have received a copy of the GNU General Public License
## along with this program.  If not, see <http://www.gnu.org/licenses/>.
##

# Fails if any library, plugin or test binary links libpython or references
# a CPython symbol. Run with -DDIR=<lib dir> -DTESTS_DIR=<test bin dir>.

if(APPLE)
    set(_deps_tool otool -L)
elseif(UNIX)
    set(_deps_tool ldd)
else()
    message(STATUS "no_libpython: dependency check not implemented on this platform")
    return()
endif()
find_program(_nm nm)

file(GLOB _files
    ${DIR}/*.dylib ${DIR}/*.so ${DIR}/*.a ${DIR}/c_decoders/*.so ${TESTS_DIR}/test_*)
set(_checked 0)
set(_bad "")
foreach(f ${_files})
    if(IS_DIRECTORY ${f} OR f MATCHES "\\.(c|cmake|txt)$")
        continue()
    endif()
    if(NOT f MATCHES "\\.a$")
        execute_process(COMMAND ${_deps_tool} ${f} OUTPUT_VARIABLE _out ERROR_QUIET)
        if(_out MATCHES "[Pp]ython")
            list(APPEND _bad "${f}: links Python")
        endif()
    endif()
    if(_nm)
        execute_process(COMMAND ${_nm} -u ${f} OUTPUT_VARIABLE _syms ERROR_QUIET)
        if(_syms MATCHES "[ _]Py[A-Z_][A-Za-z_]*")
            list(APPEND _bad "${f}: references CPython symbols")
        endif()
    endif()
    math(EXPR _checked "${_checked} + 1")
endforeach()

if(_checked EQUAL 0)
    message(FATAL_ERROR "no_libpython: no binaries found under ${DIR}")
endif()
if(_bad)
    string(REPLACE ";" "\n" _bad "${_bad}")
    message(FATAL_ERROR "no_libpython: Python dependencies found:\n${_bad}")
endif()
message(STATUS "no_libpython: ${_checked} binaries checked, none depend on Python")
