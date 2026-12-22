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


# Fails if a pxcore binary links Qt, ICU or libpython.
# Usage: cmake -DBINARIES="a;b" -P check_no_qt.cmake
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
    if(out MATCHES "Qt[0-9]*[A-Za-z]*\\.framework|libQt|Qt[0-9]+Core")
        message(SEND_ERROR "${bin}: links Qt")
        set(_failed TRUE)
    endif()
    if(out MATCHES "libicu")
        message(SEND_ERROR "${bin}: links ICU")
        set(_failed TRUE)
    endif()
    if(out MATCHES "[Pp]ython")
        message(SEND_ERROR "${bin}: links libpython")
        set(_failed TRUE)
    endif()
    message(STATUS "${bin}: ok")
endforeach()
if(_failed)
    message(FATAL_ERROR "no-Qt check failed")
endif()
