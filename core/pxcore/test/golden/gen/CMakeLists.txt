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
# Golden data generator (opt-in: -DPXCORE_GOLDEN_GEN=ON). It needs Qt6::Core, which
# pxcore links until the Qt removal (P7) is finished; it is deleted with it.
#   cmake --build core/build --target pxcore_golden_gen
#   core/build/tests/pxcore_golden_gen core/pxcore/test/golden core/resources core/build/lib
find_package(Qt6 REQUIRED COMPONENTS Core)
add_executable(pxcore_golden_gen gen_golden.cpp)
target_link_libraries(pxcore_golden_gen PRIVATE pxcore Qt6::Core)
target_include_directories(pxcore_golden_gen PRIVATE ${PROJECT_SOURCE_DIR}/pxcore)
add_dependencies(pxcore_golden_gen c_decoders)
set_target_properties(pxcore_golden_gen PROPERTIES
    RUNTIME_OUTPUT_DIRECTORY ${PROJECT_BINARY_DIR}/tests
    BUILD_RPATH ${PXCORE_OUTPUT_DIR})
