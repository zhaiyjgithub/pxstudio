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

# The Rust bridge's C++ side: core/ plus the adapter over pv/api that the
# cxx glue calls. Configured by ext/pxstudio-core/build.rs (the `cmake`
# crate), which passes:
#
#   PXCORE_SOURCE_DIR     the repository's core/ directory
#   PXBRIDGE_CXX_INCLUDE  cxx's generated include dir (rust/cxx.h, ffi.rs.h)
#   PXBRIDGE_HEADER_DIR   this directory (bridge.h)

cmake_minimum_required(VERSION 3.16)

project(pxstudio_bridge C CXX)

set(PXCORE_SOURCE_DIR "" CACHE PATH "The pxstudio core/ directory")
set(PXBRIDGE_CXX_INCLUDE "" CACHE PATH "cxx's generated include directory")
set(PXBRIDGE_HEADER_DIR "${CMAKE_CURRENT_SOURCE_DIR}" CACHE PATH "Directory of bridge.h")

if(NOT PXCORE_SOURCE_DIR OR NOT EXISTS "${PXCORE_SOURCE_DIR}/CMakeLists.txt")
    message(FATAL_ERROR "PXCORE_SOURCE_DIR must point at core/")
endif()

add_subdirectory(${PXCORE_SOURCE_DIR} core)

add_library(pxbridge STATIC bridge.cpp bridge.h)
target_include_directories(pxbridge PRIVATE ${PXBRIDGE_CXX_INCLUDE} ${PXBRIDGE_HEADER_DIR})
target_link_libraries(pxbridge PRIVATE pxcore)
set_target_properties(pxbridge PROPERTIES
    ARCHIVE_OUTPUT_DIRECTORY ${CMAKE_BINARY_DIR}/lib)
# Building the adapter builds the plugins the core loads at run time.
add_dependencies(pxbridge c_decoders)
