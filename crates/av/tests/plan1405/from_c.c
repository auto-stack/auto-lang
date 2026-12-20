#include <assert.h>
#include <stdint.h>
#include <stdio.h>

extern double r_combine(double (*)(double, double), double, double);
extern int32_t r_install(int32_t (*)(void*, int32_t), void*, int32_t);
extern int32_t r_twice(int32_t, double, void (*)(uint64_t, int32_t, int64_t), uint64_t, const uint8_t*);
static double add(double a, double b) { return a * 2 + b; }
static int32_t mul(void *ctx, int32_t n) { return *(int32_t*)ctx * n; }
static int calls;
static void done(uint64_t id, int32_t status, int64_t val) {
    assert(id == 0x100000001ULL && status == 0 && val == 45);
    ++calls;
}
int main(void) {
    static int32_t factor = 3;
    uint8_t cancel = 0;
    assert(r_combine(add, 1.25, 4.) == 6.5);
    assert(r_install(mul, &factor, 21) == 63);
    assert(r_twice(18, 2.5, done, 0x100000001ULL, &cancel) == 0 && calls == 1);
    puts("C->Rust 3");
}
