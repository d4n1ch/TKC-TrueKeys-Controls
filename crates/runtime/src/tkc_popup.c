/* Only copy borrowed data. Do not unwind through Rust, call into the game,
   or attempt to resume a fault inside the game. MSVC x64, no CRT. */
unsigned long _exception_code(void);
#pragma intrinsic(_exception_code)

#define ACCESS_VIOLATION 0xC0000005UL
#define IN_PAGE_ERROR    0xC0000006UL
#define READ_FAULT(code) ((code) == ACCESS_VIOLATION || (code) == IN_PAGE_ERROR)

unsigned long tkc_hint_fields(const volatile unsigned char *widget,
                              unsigned long *flags, long *count,
                              unsigned __int64 *text) {
    __try {
        *flags = *(const volatile unsigned long *)(widget + 0x14C);
        *count = *(const volatile long *)(widget + 0x1C8);
        *text = *(const volatile unsigned __int64 *)(widget + 0x160);
        return 0;
    } __except (READ_FAULT(_exception_code())) {
        return _exception_code();
    }
}

unsigned long tkc_hint_text(const volatile unsigned char *src,
                            unsigned char *dst, unsigned int capacity,
                            unsigned int *copied) {
    unsigned int n = 0;
    __try {
        while (n < capacity) {
            unsigned char c = src[n];
            if (c == 0) break;
            dst[n++] = c;
        }
        *copied = n;
        return 0;
    } __except (READ_FAULT(_exception_code())) {
        return _exception_code();
    }
}
