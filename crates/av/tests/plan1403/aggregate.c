#include "aggregate.h"

Small3 bump(Small3 v) {
    return (Small3){v.a + 1, v.b + 2, v.c + 3};
}
Trio rotate(Trio v, float f) {
    return (Trio){v.z + f, v.x - f, v.y * f};
}
Quad swapq(int32_t n, Quad v, double d) {
    return (Quad){{v.hi.b + d, v.hi.a - n}, {v.lo.b * d, v.lo.a + n}};
}
Mix mixed(Mix v, int64_t n, double d) {
    return (Mix){v.x + d, v.n - n};
}
Large big(uint64_t k, Large v, uint64_t j) {
    return (Large){v.c + k, v.b * j, v.a + k + j};
}
Pair pressure(double a, double b, double c, double d, double e, double f,
              double g, Trio v, double h) {
    return (Pair){a + b + c + d + e + f + g + v.x, v.y + 2 * v.z + 3 * h};
}
