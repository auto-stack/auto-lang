// Freestanding integration witness, prepared with GNU as before the test.
// Synthetic runs rename the production entry to _begin (code unchanged).
.ifdef synthetic
.global _start
.type _start, %function
_start:
    ldr x0, [sp]
    sub sp, sp, #64
    stp xzr, xzr, [sp]       // argc = 0, argv terminator
    stp xzr, xzr, [sp, #16]  // env terminator, AT_NULL (missing)
    stp xzr, xzr, [sp, #32]
    str xzr, [sp, #48]
    cmp x0, #1
    b.eq enter
    mov x1, #6
    str x1, [sp, #24]
    mov x1, #123             // invalid
    mov x2, #16384           // valid, deliberately different from Spark
    cmp x0, #2
    csel x1, x1, x2, eq
    str x1, [sp, #32]
enter:
    bl _begin
    brk #0
.size _start, .-_start
.endif

.global ac_begin
.set ac_begin, ac_start
.global ac_start
.type ac_start, %function
ac_start:
    mov x9, sp
    tst x9, #15
    b.ne failed
    stp x29, x30, [sp, #-64]!
    stp x19, x20, [sp, #16]
    stp x21, x22, [sp, #32]
    mov x29, sp
    ldr x19, =mn_pagesz
    ldr x20, [x19]
    mov x0, #6
    bl getauxval
    cmp x0, x20
    b.ne failed
    mov x0, #65535
    bl getauxval
    cbnz x0, failed
    mov x0, #64
    mov x1, #1
    mov x2, x19
    mov x3, #8
    bl mn_syscall3
    cmp x0, #8
    b.ne failed
    ldr x0, [sp, #64]
    cmp x0, #2
    b.ne done
    // argv[1] names two private pages. Read byte 1 of page two through
    // pread64's fourth arg, and byte 0 through mmap's sixth arg.
    mov x0, #56
    mov x1, #-100
    ldr x2, [sp, #80]
    mov x3, #0
    mov x4, #0
    bl mn_syscall4
    tbnz x0, #63, failed
    mov x21, x0
    mov x0, #67
    mov x1, x21
    add x2, sp, #48
    mov x3, #1
    add x4, x20, #1
    bl mn_syscall4
    cmp x0, #1
    b.ne failed
    ldrb w0, [sp, #48]
    cmp w0, #0x42
    b.ne failed
    mov x0, #222
    mov x1, #0
    mov x2, x20
    mov x3, #1
    mov x4, #2
    mov x5, x21
    mov x6, x20
    bl mn_syscall6
    tbnz x0, #63, failed
    mov x22, x0
    ldrb w0, [x22]
    cmp w0, #0x41
    b.ne failed
    mov x0, #215
    mov x1, x22
    mov x2, x20
    bl mn_syscall2
    cbnz x0, failed
    mov x0, #57
    mov x1, x21
    bl mn_syscall1
    cbnz x0, failed
    mov x0, #57
    mov x1, x21
    bl mn_syscall1
    cmn x0, #9               // -EBADF, unmodified
    b.ne failed
    ldr x0, [x19]
    cmp x0, x20
    b.ne failed
    cmp sp, x29
    b.ne failed
done:
    ldp x19, x20, [sp, #16]
    ldp x21, x22, [sp, #32]
    ldp x29, x30, [sp], #64
    ret                      // exercise the genuine unexpected-return path
failed:
    mov x0, #71
    bl mn_exit
    brk #0
.size ac_start, .-ac_start
