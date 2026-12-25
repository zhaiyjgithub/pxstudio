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

# Headless tests for libsigrok, libsigrokdecode and the C decoder plugins.

function(pxcore_srd_test name)
    add_executable(${name} ${name}.c)
    target_link_libraries(${name} PRIVATE sigrokdecode)
    add_dependencies(${name} c_decoders)
    set_target_properties(${name} PROPERTIES
        RUNTIME_OUTPUT_DIRECTORY ${CMAKE_CURRENT_BINARY_DIR}
        BUILD_RPATH ${PXCORE_OUTPUT_DIR})
endfunction()

pxcore_srd_test(test_srd_load_all)
add_test(NAME srd_load_all
    COMMAND test_srd_load_all ${PXCORE_OUTPUT_DIR} ${PXCORE_C_DECODER_COUNT})

pxcore_srd_test(test_srd_uart)
add_test(NAME srd_uart COMMAND test_srd_uart ${PXCORE_OUTPUT_DIR})

pxcore_srd_test(test_srd_lifecycle)
add_test(NAME srd_lifecycle COMMAND test_srd_lifecycle ${PXCORE_OUTPUT_DIR})
set_tests_properties(srd_lifecycle PROPERTIES TIMEOUT 300)

# No binary in the build may depend on libpython.
add_test(NAME no_libpython
    COMMAND ${CMAKE_COMMAND} -DDIR=${PXCORE_OUTPUT_DIR} -DTESTS_DIR=${CMAKE_CURRENT_BINARY_DIR}
        -P ${CMAKE_CURRENT_SOURCE_DIR}/check_no_libpython.cmake)

add_executable(test_sr_demo test_sr_demo.c)
target_link_libraries(test_sr_demo PRIVATE sigrok)
set_target_properties(test_sr_demo PROPERTIES RUNTIME_OUTPUT_DIRECTORY ${CMAKE_CURRENT_BINARY_DIR})
add_test(NAME sr_demo_capture COMMAND test_sr_demo ${PROJECT_SOURCE_DIR}/resources)
set_tests_properties(sr_demo_capture PROPERTIES TIMEOUT 60)

# xlog receivers that get the level and the domain apart.
add_executable(test_xlog_receiver test_xlog_receiver.c)
target_link_libraries(test_xlog_receiver PRIVATE common)
set_target_properties(test_xlog_receiver PROPERTIES RUNTIME_OUTPUT_DIRECTORY ${CMAKE_CURRENT_BINARY_DIR})
add_test(NAME xlog_receiver COMMAND test_xlog_receiver)
set_tests_properties(xlog_receiver PROPERTIES TIMEOUT 30)
