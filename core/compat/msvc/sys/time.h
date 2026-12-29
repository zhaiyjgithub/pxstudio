/*
 * This file is part of the PXTOOL project.
 *
 * Copyright (C) 2026 DreamSourceLab <support@dreamsourcelab.com>
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU General Public License as published by
 * the Free Software Foundation, either version 2 of the License, or
 * (at your option) any later version.
 *
 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
 * GNU General Public License for more details.
 *
 * You should have received a copy of the GNU General Public License
 * along with this program.  If not, see <http://www.gnu.org/licenses/>.
 */
/* The subset of <sys/time.h> the core uses, for the MSVC C runtime (MinGW ships the real one). */
#ifndef PXCORE_COMPAT_SYS_TIME_H
#define PXCORE_COMPAT_SYS_TIME_H

#include <winsock2.h> /* struct timeval */
#include <time.h>

#ifdef __cplusplus
extern "C" {
#endif

#ifndef PXCORE_COMPAT_TIMEZONE
#define PXCORE_COMPAT_TIMEZONE
struct timezone {
int tz_minuteswest;
int tz_dsttime;
};
#endif

static __inline int gettimeofday(struct timeval *tv, struct timezone *tz)
{
(void)tz;
if (tv) {
FILETIME ft;
unsigned long long t;
GetSystemTimePreciseAsFileTime(&ft);
t = ((unsigned long long)ft.dwHighDateTime << 32) | ft.dwLowDateTime;
t -= 116444736000000000ULL; /* 1601-01-01 to 1970-01-01, in 100 ns */
tv->tv_sec = (long)(t / 10000000ULL);
tv->tv_usec = (long)((t % 10000000ULL) / 10);
}
return 0;
}

#ifdef __cplusplus
}
#endif

#endif
