// auto-ffi-c provider cb_c/1 target=TARGET
#include <stdint.h>
typedef double (*Binary)(double x, double y);
typedef int32_t (*Worker)(void* ctx, int32_t v);
// auto-ffi-c fn combine form=pure ret=f64
double combine(Binary cb, double a, double b);
// auto-ffi-c fn install form=pure ret=i32 storable=cb
int32_t install(Worker cb, void* ctx, int32_t n);
// auto-ffi-c fn sync_worker form=pure ret=i32
int32_t sync_worker(Worker cb, void* ctx, int32_t n);
// auto-ffi-c fn cached form=pure ret=i32
int32_t cached(int32_t n);
// auto-ffi-c fn twice form=pure ret=i32 async=true
int32_t twice(int32_t x, double factor);
// auto-ffi-c fn delayed form=fallible ret=i32 errors=bad:-7 async=true
int32_t delayed(int32_t mode, int32_t x);
