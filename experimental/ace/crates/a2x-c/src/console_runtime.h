/* PLAN-1068 console/1 C11 implementation for ordinary language filesets. */
#include <inttypes.h>
#include <stdio.h>

enum {
    A2X_CONSOLE_CALL_BYTES = 65536,
    A2X_CONSOLE_RUN_BYTES = 1048576
};

static size_t a2x_console_remaining = A2X_CONSOLE_RUN_BYTES;

static inline a2x_result a2x_console_write(FILE *stream, const void *bytes, size_t length) {
    if (length >= A2X_CONSOLE_CALL_BYTES || length + 1 > a2x_console_remaining) {
        return a2x_fwd_i32(A2X_TRAP_RESOURCE);
    }
    unsigned char line[A2X_CONSOLE_CALL_BYTES];
    if (length != 0) {
        memcpy(line, bytes, length);
    }
    line[length] = '\n';
    if (fwrite(line, 1, length + 1, stream) != length + 1 || fflush(stream) != 0) {
        return a2x_fwd_i32(A2X_TRAP_RESOURCE);
    }
    a2x_console_remaining -= length + 1;
    return a2x_value(0);
}

static inline a2x_result a2x_console_text(FILE *stream, a2x_str_view text) {
    return a2x_console_write(stream, text.data, text.len);
}

static inline a2x_result a2x_console_i32(FILE *stream, int32_t value) {
    char bytes[12];
    int length = snprintf(bytes, sizeof bytes, "%" PRId32, value);
    if (length < 0 || (size_t)length >= sizeof bytes) {
        return a2x_fwd_i32(A2X_TRAP_RESOURCE);
    }
    return a2x_console_write(stream, bytes, (size_t)length);
}

static inline a2x_result a2x_console_bool(FILE *stream, bool value) {
    return value ? a2x_console_write(stream, "true", 4) : a2x_console_write(stream, "false", 5);
}

static inline a2x_result a2x_console_char(FILE *stream, uint32_t scalar) {
    unsigned char bytes[4];
    size_t length;
    if (scalar < 0x80) {
        bytes[0] = (unsigned char)scalar;
        length = 1;
    } else if (scalar < 0x800) {
        bytes[0] = (unsigned char)(0xc0 | (scalar >> 6));
        length = 2;
    } else if (scalar < 0x10000) {
        bytes[0] = (unsigned char)(0xe0 | (scalar >> 12));
        length = 3;
    } else {
        bytes[0] = (unsigned char)(0xf0 | (scalar >> 18));
        length = 4;
    }
    for (size_t i = length - 1; i > 0; --i) {
        bytes[i] = (unsigned char)(0x80 | (scalar & 0x3f));
        scalar >>= 6;
    }
    return a2x_console_write(stream, bytes, length);
}
