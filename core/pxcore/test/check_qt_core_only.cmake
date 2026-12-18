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


# Fails if a pxcore binary links a Qt module other than QtCore, or libpython.
# Usage: cmake -DBINARIES="a;b" -P check_qt_core_only.cmake

if(APPLE)
    set(_tool otool -L)
else()
    set(_tool ldd)
endif()

set(_failed FALSE)
foreach(bin IN LISTS BINARIES)
    execute_process(COMMAND ${_tool} ${bin} OUTPUT_VARIABLE out RESULT_VARIABLE rc)
    if(NOT rc EQUAL 0)
        message(SEND_ERROR "cannot inspect ${bin}")
        set(_failed TRUE)
        continue()
    endif()
    if(NOT out MATCHES "QtCore")
        message(SEND_ERROR "${bin}: QtCore not linked (unexpected)")
        set(_failed TRUE)
    endif()
    string(REGEX MATCHALL "Qt[A-Za-z]+\\.framework|libQt6[A-Za-z]+" mods "${out}")
    foreach(m IN LISTS mods)
        if(NOT m MATCHES "QtCore|Qt6Core")
            message(SEND_ERROR "${bin}: links ${m}")
            set(_failed TRUE)
        endif()
    endforeach()
    if(out MATCHES "[Pp]ython")
        message(SEND_ERROR "${bin}: links libpython")
        set(_failed TRUE)
    endif()
    message(STATUS "${bin}: ok")
endforeach()

if(_failed)
    message(FATAL_ERROR "Qt Core-only check failed")
endif()
