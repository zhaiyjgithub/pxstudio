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


# pxcore: the PXTOOL session/data/decode core without any UI.
# No Qt: the dispatcher, JSON, settings and string helpers live in pv/util; the model layer in
# pv/model replaces the QPainter-based pv/view classes.

find_package(nlohmann_json 3 REQUIRED)
find_package(Boost CONFIG REQUIRED)

# pv/dsvdef.h includes "../config.h"; generate it one level above an
# include directory named pv so the relative include resolves.
configure_file(config.h.in ${CMAKE_CURRENT_BINARY_DIR}/gen/config.h @ONLY)
file(MAKE_DIRECTORY ${CMAKE_CURRENT_BINARY_DIR}/gen/pv)

file(GLOB_RECURSE PXCORE_SOURCES CONFIGURE_DEPENDS
    ${CMAKE_CURRENT_SOURCE_DIR}/pv/*.cpp)
file(GLOB_RECURSE PXCORE_HEADERS CONFIGURE_DEPENDS
    ${CMAKE_CURRENT_SOURCE_DIR}/pv/*.h)


add_library(pxcore STATIC ${PXCORE_SOURCES} ${PXCORE_HEADERS})
# C++17 for pxcore and everything that links it (the bridge project is configured apart from core/).
target_compile_features(pxcore PUBLIC cxx_std_17)
target_include_directories(pxcore PUBLIC
    ${CMAKE_CURRENT_SOURCE_DIR}
    ${CMAKE_CURRENT_SOURCE_DIR}/pv
    ${CMAKE_CURRENT_BINARY_DIR}/gen
    ${CMAKE_CURRENT_BINARY_DIR}/gen/pv)
target_link_libraries(pxcore PUBLIC
    nlohmann_json::nlohmann_json
    Boost::headers
    PkgConfig::FFTW
    sigrok
    sigrokdecode
    common)

if(PXCORE_BUILD_TESTS AND EXISTS ${CMAKE_CURRENT_SOURCE_DIR}/test/CMakeLists.txt)
    add_subdirectory(test)
endif()
