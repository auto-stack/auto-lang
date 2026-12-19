#include "scalar.h"
#include <string.h>

static uint64_t calls;
#ifndef VERSION
#define VERSION 1398
#endif

double mix(int64_t a, float b, uint32_t c, double d, float e, uint64_t f, double g) {
    ++calls;
    return (double)a + 2.*b + 3.*c + 4.*d + 5.*e + 6.*f + 7.*g;
}
#ifndef PARTIAL
float ninth(float a, float b, float c, float d, float e, float f, float g, float h, float i) {
    return a + 2*b + 3*c + 4*d + 5*e + 6*f + 7*g + 8*h + 9*i;
}
#endif
uint64_t spill(uint64_t a, uint64_t b, uint64_t c, uint64_t d, uint64_t e, uint64_t f,
               uint64_t g, double x, uint64_t h, uint64_t i, float y, uint64_t j,
               uint64_t k, uint64_t l, uint64_t m, uint64_t n) {
    return a+2*b+3*c+4*d+5*e+6*f+7*g+8*h+9*i+10*j+11*k+12*l+13*m+14*n+
           15*(uint64_t)x+16*(uint64_t)y;
}
double fps(double a, double b, double c, double d, double e, double f, double g, double h,
           float i, uint64_t x, double j) {
    return a+2*b+3*c+4*d+5*e+6*f+7*g+8*h+9*i+10*j+11*x;
}
uint64_t lane(int64_t a, float b, uint32_t c, double d, float e, uint64_t f, double g, uint32_t index) {
    uint32_t bits_b, bits_e;
    uint64_t bits_d, bits_g;
    memcpy(&bits_b, &b, 4);
    memcpy(&bits_e, &e, 4);
    memcpy(&bits_d, &d, 8);
    memcpy(&bits_g, &g, 8);
    uint64_t values[] = {(uint64_t)a, bits_b, c, bits_d, bits_e, f, bits_g};
    return index < 7 ? values[index] : 0;
}
int32_t version(void) { return VERSION; }
int32_t negate(int32_t n) { return -n; }
int64_t high(int64_t n) { return n; }
bool truth(bool flag) { return !flag; }
char32_t glyph(char32_t code) { return code; }
char32_t invalid(void) { return 0xd800; }
float single(float x) { return x; }
double dbl(double x) { return x; }
void touch(uint64_t n) { calls += n; }
uint64_t count(void) { return calls; }
int32_t checked(double a, double b, double c, double d, double e, double *out) {
    if (e < 0) return -1;
    *out = a+b+c+d+e;
    return 0;
}
#ifdef NEEDS
extern int missing_dependency_1398(void);
int dependency(void) { return missing_dependency_1398(); }
#endif
uint32_t bits(uint32_t word) { return word; }
