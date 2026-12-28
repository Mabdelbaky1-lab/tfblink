// Proof only: the few functions that a freestanding module needs from outside (memory, copying, 128-bit multiplication).
typedef unsigned long long u64; typedef __SIZE_TYPE__ size_t; typedef unsigned __int128 u128; typedef unsigned char u8;
size_t fg_grow(size_t pages) { return __builtin_wasm_memory_grow(0, pages); }
_Noreturn void fg_trap(void) { __builtin_trap(); }
__asm__(".globl big_copy\n.type big_copy,@function\nbig_copy:\n.functype big_copy (i64, i64, i64) -> ()\nlocal.get 0\nlocal.get 1\nlocal.get 2\nmemory.copy 0, 0\nend_function\n");
__asm__(".globl big_set\n.type big_set,@function\nbig_set:\n.functype big_set (i64, i32, i64) -> ()\nlocal.get 0\nlocal.get 1\nlocal.get 2\nmemory.fill 0\nend_function\n");
void big_copy(void *, const void *, size_t); void big_set(void *, int, size_t);
typedef u64 __attribute__((aligned(1), may_alias)) w64;
void *memcpy(void *d, const void *s, size_t n) {
  if (n > 48) { big_copy(d, s, n); return d; }
  u8 *a = d; const u8 *b = s; while (n >= 8) { *(w64 *)a = *(const w64 *)b; a += 8; b += 8; n -= 8; } while (n) { *a++ = *b++; n--; } return d; }
void *memmove(void *d, const void *s, size_t n) { if ((size_t)((u8 *)d - (const u8 *)s) >= n) return memcpy(d, s, n); big_copy(d, s, n); return d; }
void *memset(void *d, int c, size_t n) { big_set(d, c, n); return d; }
int memcmp(const void *x, const void *y, size_t n) { const u8 *a = x, *b = y; while (n >= 8 && *(const w64 *)a == *(const w64 *)b) { a += 8; b += 8; n -= 8; } for (; n; a++, b++, n--) if (*a != *b) return *a - *b; return 0; }
int bcmp(const void *x, const void *y, size_t n) { return memcmp(x, y, n); }
size_t strlen(const char *s) { size_t n = 0; while (s[n]) n++; return n; }
u128 __multi3(u128 a, u128 b) {
  u64 x = a, y = b, m = 0xFFFFFFFF, p = (x & m) * (y & m), q = (x >> 32) * (y & m) + (p >> 32), r = (x & m) * (y >> 32) + (q & m);
  u64 hi = (x >> 32) * (y >> 32) + (q >> 32) + (r >> 32) + x * (u64)(b >> 64) + (u64)(a >> 64) * y; return (u128)hi << 64 | (u64)(r << 32 | (p & m)); }
typedef union { u128 w; struct { u64 l, h; } p; } pair;
u128 __ashlti3(u128 a, int k) { pair x = { a }, r; if (k & 64) { r.p.h = x.p.l << (k & 63); r.p.l = 0; } else if (!k) return a; else { r.p.h = x.p.h << k | x.p.l >> (64 - k); r.p.l = x.p.l << k; } return r.w; }
u128 __lshrti3(u128 a, int k) { pair x = { a }, r; if (k & 64) { r.p.l = x.p.h >> (k & 63); r.p.h = 0; } else if (!k) return a; else { r.p.l = x.p.l >> k | x.p.h << (64 - k); r.p.h = x.p.h >> k; } return r.w; }
static u128 divide(u128 n, u128 d, u128 *rest) {
  pair a = { n }, b = { d }; if (!a.p.h && !b.p.h) { *rest = a.p.l % b.p.l; return a.p.l / b.p.l; }
  pair q, r; q.p.l = q.p.h = r.p.l = r.p.h = 0;
  for (int i = 127; i >= 0; i--) { u64 bit = i > 63 ? a.p.h >> (i - 64) & 1 : a.p.l >> i & 1; r.p.h = r.p.h << 1 | r.p.l >> 63; r.p.l = r.p.l << 1 | bit;
    if (r.p.h > b.p.h || (r.p.h == b.p.h && r.p.l >= b.p.l)) { u64 l = r.p.l - b.p.l; r.p.h -= b.p.h + (r.p.l < b.p.l); r.p.l = l; if (i > 63) q.p.h |= 1ull << (i - 64); else q.p.l |= 1ull << i; } }
  *rest = r.w; return q.w; }
u128 __udivti3(u128 n, u128 d) { u128 r; return divide(n, d, &r); }
u128 __umodti3(u128 n, u128 d) { u128 r; divide(n, d, &r); return r; }
