/*
 * Force-included ahead of every core source under the MSVC C runtime (see
 * core/CMakeLists.txt). Declares what MinGW's headers provide implicitly.
 */
#ifndef PXCORE_COMPAT_MSVC_H
#define PXCORE_COMPAT_MSVC_H

/* struct timeval, before libusb.h uses it in prototypes. */
#include <winsock2.h>
#include <stdio.h>

#ifndef fseeko
#define fseeko _fseeki64
#endif
#ifndef ftello
#define ftello _ftelli64
#endif

#endif
