// auto-ffi-c provider scalar_c/1 target=TARGET
#include <stdint.h>
#include <stdbool.h>
typedef uint32_t char32_t;
// auto-ffi-c fn mix form=pure ret=f64
double mix(int64_t a, float b, uint32_t c, double d, float e, uint64_t f, double g);
// auto-ffi-c fn ninth form=pure ret=f32
float ninth(float a, float b, float c, float d, float e, float f, float g, float h, float i);
// auto-ffi-c fn spill form=pure ret=u64
uint64_t spill(uint64_t a, uint64_t b, uint64_t c, uint64_t d, uint64_t e, uint64_t f, uint64_t g, double x, uint64_t h, uint64_t i, float y, uint64_t j, uint64_t k, uint64_t l, uint64_t m, uint64_t n);
// auto-ffi-c fn fps form=pure ret=f64
double fps(double a, double b, double c, double d, double e, double f, double g, double h, float i, uint64_t x, double j);
// auto-ffi-c fn lane form=pure ret=u64
uint64_t lane(int64_t a, float b, uint32_t c, double d, float e, uint64_t f, double g, uint32_t index);
// auto-ffi-c fn version form=pure ret=i32
int32_t version(void);
// auto-ffi-c fn negate form=pure ret=i32
int32_t negate(int32_t n);
// auto-ffi-c fn high form=pure ret=i64
int64_t high(int64_t n);
// auto-ffi-c fn truth form=pure ret=bool
bool truth(bool flag);
// auto-ffi-c fn glyph form=pure ret=char
char32_t glyph(char32_t code);
// auto-ffi-c fn invalid form=pure ret=char
char32_t invalid(void);
// auto-ffi-c fn single form=pure ret=f32
float single(float x);
// auto-ffi-c fn dbl form=pure ret=f64
double dbl(double x);
// auto-ffi-c fn touch form=pure ret=void
void touch(uint64_t n);
// auto-ffi-c fn count form=pure ret=u64
uint64_t count(void);
// auto-ffi-c fn checked form=fallible ret=f64 errors=neg:-1
int32_t checked(double a, double b, double c, double d, double e, double *out);
// auto-ffi-c fn bits form=pure ret=u32
uint32_t bits(uint32_t word);
