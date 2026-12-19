#include "aggregate.h"
#include <assert.h>
#include <stdio.h>

extern Small3 r_bump(Small3);
extern Trio r_rotate(Trio, float);
extern Quad r_swapq(int32_t, Quad, double);
extern Mix r_mixed(Mix, int64_t, double);
extern Large r_big(uint64_t, Large, uint64_t);
extern Pair r_pressure(double, double, double, double, double, double, double, Trio, double);

int main(void) {
    Small3 s = r_bump((Small3){10,20,30});
    assert(s.a == 11 && s.b == 22 && s.c == 33);
    Trio t = r_rotate((Trio){1,2,4}, 1.5f);
    assert(t.x == 5.5 && t.y == -0.5 && t.z == 3);
    Quad q = r_swapq(3, (Quad){{1,2},{4,8}}, 2.5);
    assert(q.lo.a == 10.5 && q.lo.b == 1 && q.hi.a == 5 && q.hi.b == 4);
    Mix m = r_mixed((Mix){1.25,-7}, 5, 3.25);
    assert(m.x == 4.5 && m.n == -12);
    Large l = r_big(2, (Large){11,22,33}, 5);
    assert(l.a == 35 && l.b == 110 && l.c == 18);
    Pair p = r_pressure(1,2,3,4,5,6,7,(Trio){1,2,4},8);
    assert(p.a == 29 && p.b == 34);
    puts("C->Rust 6");
}
