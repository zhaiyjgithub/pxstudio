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
/*
 * The pthread mutex subset the core uses (common/log, libsigrok), mapped onto
 * Win32 critical sections for the MSVC C runtime. MinGW builds use winpthreads.
 */
#ifndef PXCORE_COMPAT_PTHREAD_H
#define PXCORE_COMPAT_PTHREAD_H

#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#include <windows.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef CRITICAL_SECTION pthread_mutex_t;
typedef int pthread_mutexattr_t;

static __inline int pthread_mutex_init(pthread_mutex_t *m, const pthread_mutexattr_t *a)
{
(void)a;
InitializeCriticalSection(m);
return 0;
}

static __inline int pthread_mutex_destroy(pthread_mutex_t *m)
{
DeleteCriticalSection(m);
return 0;
}

static __inline int pthread_mutex_lock(pthread_mutex_t *m)
{
EnterCriticalSection(m);
return 0;
}

static __inline int pthread_mutex_trylock(pthread_mutex_t *m)
{
return TryEnterCriticalSection(m) ? 0 : 16 /* EBUSY */;
}

static __inline int pthread_mutex_unlock(pthread_mutex_t *m)
{
LeaveCriticalSection(m);
return 0;
}

#ifdef __cplusplus
}
#endif

#endif
