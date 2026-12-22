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
# Links Qt6::Core only (no Gui/Widgets/Network); the model layer in
# pv/model replaces the QPainter-based pv/view classes.

find_package(Qt6 REQUIRED COMPONENTS Core)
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
set_target_properties(pxcore PROPERTIES AUTOMOC ON)
target_include_directories(pxcore PUBLIC
    ${CMAKE_CURRENT_SOURCE_DIR}
    ${CMAKE_CURRENT_SOURCE_DIR}/pv
    ${CMAKE_CURRENT_BINARY_DIR}/gen
    ${CMAKE_CURRENT_BINARY_DIR}/gen/pv)
target_link_libraries(pxcore PUBLIC
    Qt6::Core
    nlohmann_json::nlohmann_json
    Boost::headers
    PkgConfig::FFTW
    sigrok
    sigrokdecode
    common)

# Opt-in generator of the golden test data from the Qt based code (P7); see test/golden/gen.
option(PXCORE_GOLDEN_GEN "Build the golden data generator (needs Qt6::Core)" OFF)
if(PXCORE_BUILD_TESTS AND EXISTS ${CMAKE_CURRENT_SOURCE_DIR}/test/CMakeLists.txt)
    add_subdirectory(test)
endif()
