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

# Headless pxcore tests. No Qt GUI, no widgets: everything links against
# the pxcore library (Qt6::Core only).

find_package(Boost CONFIG REQUIRED)

add_executable(pxcore_unit_tests
    test.cpp
    test_model.cpp
    test_functions.cpp
    test_decoder_id.cpp
    test_annotation_format.cpp
    test_sampleconversion.cpp
    test_diskcachesettings.cpp
    test_formatcapability.cpp
    test_analogsnapshot.cpp
    test_analogtologic.cpp
    test_device_source.cpp
    test_log.cpp
)
target_link_libraries(pxcore_unit_tests PRIVATE pxcore)
set_target_properties(pxcore_unit_tests PROPERTIES
    RUNTIME_OUTPUT_DIRECTORY ${PROJECT_BINARY_DIR}/tests
    BUILD_RPATH ${PXCORE_OUTPUT_DIR})
add_test(NAME pxcore_unit COMMAND pxcore_unit_tests)

# A real SigSession on the demo device: capture, view state, measure,
# decoder restore with legacy ids, and session-file decoder JSON.
add_executable(pxcore_session_test test_session_headless.cpp)
target_link_libraries(pxcore_session_test PRIVATE pxcore)
add_dependencies(pxcore_session_test c_decoders)
set_target_properties(pxcore_session_test PROPERTIES
    RUNTIME_OUTPUT_DIRECTORY ${PROJECT_BINARY_DIR}/tests
    BUILD_RPATH ${PXCORE_OUTPUT_DIR})
add_test(NAME pxcore_session
    COMMAND pxcore_session_test ${PROJECT_SOURCE_DIR}/resources ${PXCORE_OUTPUT_DIR})
set_tests_properties(pxcore_session PROPERTIES TIMEOUT 120)

# pxcore must not pull in Qt GUI modules or libpython.
add_test(NAME pxcore_qt_core_only
    COMMAND ${CMAKE_COMMAND} -DBINARIES=$<TARGET_FILE:pxcore_unit_tests>$<SEMICOLON>$<TARGET_FILE:pxcore_session_test>
        -P ${CMAKE_CURRENT_SOURCE_DIR}/check_qt_core_only.cmake)
