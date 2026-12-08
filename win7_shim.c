/*
 * Windows 7 SP1 Compatibility Shim for Rust 1.78+ (x86_64-pc-windows-gnu)
 *
 * Polyfills the 5 Win8/Win10+ symbols imported by Rust std:
 *   1. WaitOnAddress                  (api-ms-win-core-synch-l1-2-0.dll -> Win7 SRWLOCK + CONDITION_VARIABLE)
 *   2. WakeByAddressSingle            (api-ms-win-core-synch-l1-2-0.dll -> Win7 CONDITION_VARIABLE)
 *   3. WakeByAddressAll               (api-ms-win-core-synch-l1-2-0.dll -> Win7 CONDITION_VARIABLE)
 *   4. GetSystemTimePreciseAsFileTime (kernel32.dll Win8+              -> Win7 GetSystemTimeAsFileTime)
 *   5. ProcessPrng                    (bcryptprimitives.dll Win10+     -> Win7 advapi32 SystemFunction036)
 *
 * Uses ONLY APIs present in Windows 7 SP1 (kernel32.dll + advapi32.dll).
 */

#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <stdint.h>
#include <string.h>

/* RtlGenRandom (SystemFunction036) from advapi32.dll - available since Windows XP */
typedef BOOLEAN (WINAPI *PFN_SystemFunction036)(PVOID, ULONG);

/* Striped wait table using Win7-native SRWLOCK + CONDITION_VARIABLE */
#define BUCKET_COUNT 64
typedef struct {
    SRWLOCK lock;
    CONDITION_VARIABLE cv;
} WaitBucket;

static WaitBucket g_buckets[BUCKET_COUNT];
static INIT_ONCE g_init_once = INIT_ONCE_STATIC_INIT;
static PFN_SystemFunction036 g_rtl_gen_random = NULL;

static BOOL CALLBACK init_buckets_cb(PINIT_ONCE once, PVOID param, PVOID *ctx) {
    (void)once; (void)param; (void)ctx;
    for (int i = 0; i < BUCKET_COUNT; i++) {
        InitializeSRWLock(&g_buckets[i].lock);
        InitializeConditionVariable(&g_buckets[i].cv);
    }
    HMODULE h = LoadLibraryA("advapi32.dll");
    if (h) {
        g_rtl_gen_random = (PFN_SystemFunction036)GetProcAddress(h, "SystemFunction036");
    }
    return TRUE;
}

static inline WaitBucket* bucket_for(volatile const void *addr) {
    InitOnceExecuteOnce(&g_init_once, init_buckets_cb, NULL, NULL);
    uintptr_t h = (uintptr_t)addr;
    h ^= (h >> 16);
    h ^= (h >> 6);
    return &g_buckets[h & (BUCKET_COUNT - 1)];
}

static inline int addr_equals(volatile const void *addr, const void *cmp, SIZE_T size) {
    switch (size) {
        case 1: return (*(volatile const uint8_t*)addr) == (*(const uint8_t*)cmp);
        case 2: return (*(volatile const uint16_t*)addr) == (*(const uint16_t*)cmp);
        case 4: return (*(volatile const uint32_t*)addr) == (*(const uint32_t*)cmp);
        case 8: return (*(volatile const uint64_t*)addr) == (*(const uint64_t*)cmp);
        default: return memcmp((const void*)addr, cmp, size) == 0;
    }
}

static BOOL WINAPI win7_WaitOnAddress(
    volatile VOID *Address,
    PVOID CompareAddress,
    SIZE_T AddressSize,
    DWORD dwMilliseconds
) {
    if (AddressSize != 1 && AddressSize != 2 && AddressSize != 4 && AddressSize != 8) {
        SetLastError(ERROR_INVALID_PARAMETER);
        return FALSE;
    }
    WaitBucket *b = bucket_for(Address);
    AcquireSRWLockExclusive(&b->lock);
    BOOL ok = TRUE;
    if (addr_equals(Address, CompareAddress, AddressSize)) {
        ok = SleepConditionVariableSRW(&b->cv, &b->lock, dwMilliseconds, 0);
    }
    ReleaseSRWLockExclusive(&b->lock);
    return ok;
}

static VOID WINAPI win7_WakeByAddressSingle(PVOID Address) {
    WaitBucket *b = bucket_for(Address);
    AcquireSRWLockExclusive(&b->lock);
    WakeAllConditionVariable(&b->cv);
    ReleaseSRWLockExclusive(&b->lock);
}

static VOID WINAPI win7_WakeByAddressAll(PVOID Address) {
    WaitBucket *b = bucket_for(Address);
    AcquireSRWLockExclusive(&b->lock);
    WakeAllConditionVariable(&b->cv);
    ReleaseSRWLockExclusive(&b->lock);
}

static VOID WINAPI win7_GetSystemTimePreciseAsFileTime(LPFILETIME lpSystemTimeAsFileTime) {
    GetSystemTimeAsFileTime(lpSystemTimeAsFileTime);
}

static BOOL WINAPI win7_ProcessPrng(PBYTE pbData, SIZE_T cbData) {
    InitOnceExecuteOnce(&g_init_once, init_buckets_cb, NULL, NULL);
    PFN_SystemFunction036 fn = g_rtl_gen_random;
    if (!fn) return FALSE;
    while (cbData > 0) {
        ULONG chunk = (cbData > 0x7FFFFFFFUL) ? 0x7FFFFFFFUL : (ULONG)cbData;
        if (!fn(pbData, chunk)) {
            return FALSE;
        }
        pbData += chunk;
        cbData -= chunk;
    }
    return TRUE;
}

/* Override MinGW import-table thunks directly so the final .exe never imports Win8/10 DLLs */
void *__imp_WaitOnAddress = (void*)win7_WaitOnAddress;
void *__imp_WakeByAddressSingle = (void*)win7_WakeByAddressSingle;
void *__imp_WakeByAddressAll = (void*)win7_WakeByAddressAll;
void *__imp_GetSystemTimePreciseAsFileTime = (void*)win7_GetSystemTimePreciseAsFileTime;
void *__imp_ProcessPrng = (void*)win7_ProcessPrng;

/* Direct symbol aliases in case any object calls without __imp_ */
BOOL WINAPI WaitOnAddress(volatile VOID *a, PVOID c, SIZE_T s, DWORD ms) {
    return win7_WaitOnAddress(a, c, s, ms);
}
VOID WINAPI WakeByAddressSingle(PVOID a) {
    win7_WakeByAddressSingle(a);
}
VOID WINAPI WakeByAddressAll(PVOID a) {
    win7_WakeByAddressAll(a);
}
VOID WINAPI GetSystemTimePreciseAsFileTime(LPFILETIME ft) {
    win7_GetSystemTimePreciseAsFileTime(ft);
}
BOOL WINAPI ProcessPrng(PBYTE b, SIZE_T n) {
    return win7_ProcessPrng(b, n);
}
