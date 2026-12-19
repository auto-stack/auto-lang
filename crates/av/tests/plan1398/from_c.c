// Typed consumer of the generated Rust shim.
#include <stdint.h>
#include <assert.h>
#include <stdio.h>
extern double r_mix_v1(int64_t,float,uint32_t,double,float,uint64_t,double);
extern float r_ninth_v1(float,float,float,float,float,float,float,float,float);
extern uint64_t r_spill_v1(uint64_t,uint64_t,uint64_t,uint64_t,uint64_t,uint64_t,uint64_t,double,uint64_t,uint64_t,float,uint64_t,uint64_t,uint64_t,uint64_t,uint64_t);
extern double r_fps_v1(double,double,double,double,double,double,double,double,float,uint64_t,double);
extern uint64_t r_lane_v1(int64_t,float,uint32_t,double,float,uint64_t,double,uint32_t);

int main(void) {
    assert(r_mix_v1(1,2.5f,3,4.25,5.5f,6,7.25)==146.25);
    assert(r_mix_v1(1,2.5f,3,4.25,6.5f,6,7.25)==151.25);
    assert(r_mix_v1(1,2.5f,3,4.25,5.5f,6,8.25)==153.25);
    assert(r_ninth_v1(1,2,3,4,5,6,7,8,9)==285);
    assert(r_spill_v1(1,2,3,4,5,6,7,15,8,9,16,10,11,12,13,14)==1496);
    assert(r_fps_v1(1,2,3,4,5,6,7,8,9,11,10)==506);
    const uint64_t bits[] = {0xfffffffe00000001ULL,0x40200000,3,0x4011000000000000ULL,0x80000000,0x200000001ULL,0x401d000000000000ULL};
    for (uint32_t i=0;i<7;++i)
        assert(r_lane_v1(-8589934591LL,2.5f,3,4.25,-0.0f,8589934593ULL,7.25,i)==bits[i]);
    puts("C->Rust 146.25 151.25 153.25 285 1496 506 bits=7");
}
