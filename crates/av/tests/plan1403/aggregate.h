// auto-ffi-c provider agg_c/1 target=TARGET
#include <stdint.h>

typedef struct { uint8_t a; uint8_t b; uint8_t c; } Small3;
typedef struct { float x; float y; float z; } Trio;
typedef struct { double a; double b; } Pair;
typedef struct { Pair lo; Pair hi; } Quad;
typedef struct { double x; int64_t n; } Mix;
typedef struct { uint64_t a; uint64_t b; uint64_t c; } Large;

// auto-ffi-c fn bump form=pure ret=struct:Small3
Small3 bump(Small3 v);
// auto-ffi-c fn rotate form=pure ret=struct:Trio
Trio rotate(Trio v, float f);
// auto-ffi-c fn swapq form=pure ret=struct:Quad
Quad swapq(int32_t n, Quad v, double d);
// auto-ffi-c fn mixed form=pure ret=struct:Mix
Mix mixed(Mix v, int64_t n, double d);
// auto-ffi-c fn big form=pure ret=struct:Large
Large big(uint64_t k, Large v, uint64_t j);
// auto-ffi-c fn pressure form=pure ret=struct:Pair
Pair pressure(double a, double b, double c, double d, double e, double f, double g, Trio v, double h);
