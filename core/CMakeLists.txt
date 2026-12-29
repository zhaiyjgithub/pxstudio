##
## This file is part of the PXTOOL project.
##
## Copyright (C) 2012 Joel Holdsworth <joel@airwebreathe.org.uk>
## Copyright (C) 2012-2013 Alexandru Gagniuc <mr.nuke.me@gmail.com>
## Copyright (C) 2013-2022 DreamSourceLab <support@dreamsourcelab.com>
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

# PXStudio C/C++ core: common, libsigrok, libsigrokdecode (C decoders only,
# no Python), the C decoder plugins and pxcore.
#
#   cmake -S core -B core/build && cmake --build core/build -j && ctest --test-dir core/build

cmake_minimum_required(VERSION 3.16)

project(pxstudio_core C CXX)

set(DS_TITLE PXStudio)
set(DS_DESCRIPTION "Logic analyzer and oscilloscope software")
set(DS_VERSION_MAJOR 0)
set(DS_VERSION_MINOR 1)
set(DS_VERSION_MICRO 0)
set(DS_VERSION_STRING ${DS_VERSION_MAJOR}.${DS_VERSION_MINOR}.${DS_VERSION_MICRO})

option(PXCORE_BUILD_TESTS "Build the core tests" ON)
option(PXCORE_BUILD_PXCORE "Build the pxcore C++ library" ON)
option(PXCORE_ENABLE_UPSTREAM_COMPAT_DEMO "Build the upstream-compat demo driver" ON)
option(PXCORE_ENABLE_UPSTREAM_FX2LAFW "Build the upstream-compat fx2lafw scan-only driver" OFF)
# The Rust bridge (ext/pxstudio-core) links everything statically into the
# NSH host; the C decoder plugins do not link libsigrokdecode either way.
option(PXCORE_SIGROKDECODE_SHARED "Build libsigrokdecode as a shared library" ON)

if(NOT CMAKE_BUILD_TYPE AND NOT CMAKE_CONFIGURATION_TYPES)
    set(CMAKE_BUILD_TYPE RelWithDebInfo CACHE STRING "Build type" FORCE)
endif()

set(CMAKE_C_STANDARD 11)
set(CMAKE_C_EXTENSIONS ON)
set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_POSITION_INDEPENDENT_CODE ON)

# Everything that runs lands in one directory; the C decoder plugins go in
# c_decoders/ next to libsigrokdecode, which is the layout srd_init() expects.
set(PXCORE_OUTPUT_DIR ${CMAKE_BINARY_DIR}/lib)
set(PXCORE_C_DECODER_DIR ${PXCORE_OUTPUT_DIR}/c_decoders)
set(CMAKE_LIBRARY_OUTPUT_DIRECTORY ${PXCORE_OUTPUT_DIR})
set(CMAKE_RUNTIME_OUTPUT_DIRECTORY ${PXCORE_OUTPUT_DIR})
set(CMAKE_ARCHIVE_OUTPUT_DIRECTORY ${PXCORE_OUTPUT_DIR})

#===============================================================================
#= Dependencies (pkg-config)
#-------------------------------------------------------------------------------
find_package(PkgConfig REQUIRED)
find_package(Threads REQUIRED)

# The MSVC C runtime (cl or clang-cl) lacks the POSIX headers MinGW ships;
# compat/msvc fills the subset the core uses. Unused on macOS, Linux, MinGW.
#
# pxcore_compat carries these settings to every core target (link_libraries)
# and, through common's PUBLIC link, to consumers such as the Rust bridge.
add_library(pxcore_compat INTERFACE)
if(MSVC)
    target_include_directories(pxcore_compat SYSTEM BEFORE INTERFACE
        ${CMAKE_CURRENT_SOURCE_DIR}/compat/msvc)
    target_compile_definitions(pxcore_compat INTERFACE WIN32_LEAN_AND_MEAN NOMINMAX
        _CRT_SECURE_NO_WARNINGS _CRT_NONSTDC_NO_WARNINGS)
    # pxcore_msvc.h declares struct timeval (libusb.h uses it undeclared under
    # MSVC) and fseeko/ftello ahead of every source.
    target_compile_options(pxcore_compat INTERFACE
        "/FI${CMAKE_CURRENT_SOURCE_DIR}/compat/msvc/pxcore_msvc.h"
        # The cmake crate's CMAKE_CXX_FLAGS replace CMake's default /EHsc.
        $<$<COMPILE_LANGUAGE:CXX>:/EHsc>)
endif()
link_libraries(pxcore_compat)

pkg_check_modules(GLIB REQUIRED IMPORTED_TARGET glib-2.0)
pkg_check_modules(LIBUSB REQUIRED IMPORTED_TARGET libusb-1.0)
pkg_check_modules(ZLIB REQUIRED IMPORTED_TARGET zlib)
pkg_check_modules(FFTW REQUIRED IMPORTED_TARGET fftw3)

if(CMAKE_C_COMPILER_ID MATCHES "Clang|GNU")
    set(PXCORE_C_WARNINGS -Wall -Wno-unused-parameter -Wno-sign-compare
        -Wno-missing-field-initializers)
endif()

#===============================================================================
#= common (minizip, xlog)
#-------------------------------------------------------------------------------
add_library(common STATIC
    common/minizip/zip.c
    common/minizip/unzip.c
    common/minizip/ioapi.c
    common/log/xlog.c
)
target_include_directories(common PUBLIC ${CMAKE_CURRENT_SOURCE_DIR}/common)
target_link_libraries(common PUBLIC pxcore_compat PkgConfig::GLIB PkgConfig::ZLIB Threads::Threads)

#===============================================================================
#= libsigrok
#-------------------------------------------------------------------------------
set(libsigrok_SOURCES
    libsigrok/version.c
    libsigrok/analog.c
    libsigrok/keyinfo.c
    libsigrok/strutil.c
    libsigrok/std.c
    libsigrok/session_driver.c
    libsigrok/session.c
    libsigrok/log.c
    libsigrok/hwdriver.c
    libsigrok/error.c
    libsigrok/backend.c
    libsigrok/output/output.c
    libsigrok/input/input.c
    libsigrok/hardware/demo/demo.c
    libsigrok/input/binary.c
    libsigrok/input/chronovu_la8.c
    libsigrok/input/csv.c
    libsigrok/input/feed_queue.c
    libsigrok/input/isf.c
    libsigrok/input/logicport.c
    libsigrok/input/null.c
    libsigrok/input/protocoldata.c
    libsigrok/input/raw_analog.c
    libsigrok/input/saleae.c
    libsigrok/input/scpi.c
    libsigrok/input/stf.c
    libsigrok/input/trace32_ad.c
    libsigrok/input/vcd.c
    libsigrok/input/wav.c
    libsigrok/minilzo/minilzo.c
    libsigrok/output/csv.c
    libsigrok/output/analog.c
    libsigrok/output/ascii.c
    libsigrok/output/binary.c
    libsigrok/output/bits.c
    libsigrok/output/chronovu_la8.c
    libsigrok/output/gnuplot.c
    libsigrok/output/hex.c
    libsigrok/output/null.c
    libsigrok/output/ols.c
    libsigrok/output/srzip.c
    libsigrok/output/vcd.c
    libsigrok/output/wav.c
    libsigrok/output/wavedrom.c
    libsigrok/hardware/DSL/dslogic.c
    libsigrok/hardware/common/usb.c
    libsigrok/hardware/common/ezusb.c
    libsigrok/trigger.c
    libsigrok/dsdevice.c
    libsigrok/device_source.c
    libsigrok/hardware/DSL/dscope.c
    libsigrok/hardware/DSL/command.c
    libsigrok/hardware/DSL/dsl.c
    libsigrok/hardware/pxlogic/pxlogic.c
    libsigrok/hardware/pxlogic/usb_ctrl.c
    libsigrok/lib_main.c
)
set(libsigrok_DEFINITIONS)
if(PXCORE_ENABLE_UPSTREAM_COMPAT_DEMO)
    list(APPEND libsigrok_SOURCES libsigrok/hardware/upstream-demo/upstream_demo.c)
    list(APPEND libsigrok_DEFINITIONS HAVE_UPSTREAM_COMPAT_DEMO)
endif()
if(PXCORE_ENABLE_UPSTREAM_FX2LAFW)
    list(APPEND libsigrok_SOURCES libsigrok/hardware/upstream-fx2lafw/fx2lafw.c)
    list(APPEND libsigrok_DEFINITIONS HAVE_UPSTREAM_FX2LAFW)
endif()

add_library(sigrok STATIC ${libsigrok_SOURCES})
target_include_directories(sigrok PUBLIC ${CMAKE_CURRENT_SOURCE_DIR}/libsigrok ${CMAKE_CURRENT_SOURCE_DIR})
# libsigrok includes both <libusb.h> and <libusb-1.0/libusb.h>.
target_include_directories(sigrok PUBLIC ${LIBUSB_INCLUDEDIR})
target_compile_definitions(sigrok PUBLIC ${libsigrok_DEFINITIONS})
target_compile_options(sigrok PRIVATE ${PXCORE_C_WARNINGS})
target_link_libraries(sigrok PUBLIC common PkgConfig::GLIB PkgConfig::LIBUSB PkgConfig::ZLIB
    Threads::Threads ${CMAKE_DL_LIBS})

#===============================================================================
#= libsigrokdecode (C decoders only; shared unless PXCORE_SIGROKDECODE_SHARED=OFF)
#-------------------------------------------------------------------------------
if(PXCORE_SIGROKDECODE_SHARED)
    set(PXCORE_SIGROKDECODE_KIND SHARED)
else()
    set(PXCORE_SIGROKDECODE_KIND STATIC)
endif()
add_library(sigrokdecode ${PXCORE_SIGROKDECODE_KIND}
    libsigrokdecode/srd.c
    libsigrokdecode/decoder.c
    libsigrokdecode/c_decoder_api.c
    libsigrokdecode/dll_registry.c
    libsigrokdecode/error.c
    libsigrokdecode/instance.c
    libsigrokdecode/log.c
    libsigrokdecode/session.c
    libsigrokdecode/version.c
)
# libsigrokdecode.h includes <log/xlog.h> from common/.
target_include_directories(sigrokdecode PUBLIC ${CMAKE_CURRENT_SOURCE_DIR}/libsigrokdecode
    ${CMAKE_CURRENT_SOURCE_DIR}/common)
target_compile_options(sigrokdecode PRIVATE ${PXCORE_C_WARNINGS})
target_link_libraries(sigrokdecode PUBLIC PkgConfig::GLIB PRIVATE common ${CMAKE_DL_LIBS})
set_target_properties(sigrokdecode PROPERTIES
    MACOSX_RPATH ON
    INSTALL_NAME_DIR "@rpath"
)

#===============================================================================
#= C decoder plugins: one MODULE per libsigrokdecode/c_decoders/*_c.c
#-------------------------------------------------------------------------------
file(GLOB PXCORE_C_DECODER_SOURCES CONFIGURE_DEPENDS
    ${CMAKE_CURRENT_SOURCE_DIR}/libsigrokdecode/c_decoders/*_c.c)
list(SORT PXCORE_C_DECODER_SOURCES)

set(PXCORE_C_DECODERS)
foreach(src ${PXCORE_C_DECODER_SOURCES})
    get_filename_component(dec ${src} NAME_WE)
    list(APPEND PXCORE_C_DECODERS ${dec})
    add_library(decoder_${dec} MODULE
        ${src}
        ${CMAKE_CURRENT_SOURCE_DIR}/libsigrokdecode/c_decoder_api.c
    )
    target_include_directories(decoder_${dec} PRIVATE
        ${CMAKE_CURRENT_SOURCE_DIR}/libsigrokdecode
        ${CMAKE_CURRENT_SOURCE_DIR}/common
    )
    target_compile_definitions(decoder_${dec} PRIVATE SRD_C_DECODER_DLL)
    target_link_libraries(decoder_${dec} PRIVATE PkgConfig::GLIB)
    # srd_c_decoder_load_all() only looks for .so (and .dll on Windows).
    set_target_properties(decoder_${dec} PROPERTIES
        PREFIX ""
        OUTPUT_NAME ${dec}
        LIBRARY_OUTPUT_DIRECTORY ${PXCORE_C_DECODER_DIR}
        RUNTIME_OUTPUT_DIRECTORY ${PXCORE_C_DECODER_DIR}
    )
    if(NOT WIN32)
        set_target_properties(decoder_${dec} PROPERTIES SUFFIX ".so")
    endif()
endforeach()
list(LENGTH PXCORE_C_DECODERS PXCORE_C_DECODER_COUNT)
message(STATUS "C decoder plugins: ${PXCORE_C_DECODER_COUNT}")

add_custom_target(c_decoders ALL)
foreach(dec ${PXCORE_C_DECODERS})
    add_dependencies(c_decoders decoder_${dec})
endforeach()

#===============================================================================
#= pxcore
#-------------------------------------------------------------------------------
if(PXCORE_BUILD_TESTS)
    enable_testing()
endif()

if(PXCORE_BUILD_PXCORE AND EXISTS ${CMAKE_CURRENT_SOURCE_DIR}/pxcore/CMakeLists.txt)
    add_subdirectory(pxcore)
endif()

#===============================================================================
#= Tests
#-------------------------------------------------------------------------------
if(PXCORE_BUILD_TESTS)
    add_subdirectory(tests)
endif()
