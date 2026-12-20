#include <pthread.h>
#include <stdint.h>
#include <stdatomic.h>

typedef double (*Binary)(double, double);
typedef int32_t (*Worker)(void*, int32_t);
typedef void (*Done)(uint64_t, int32_t, int64_t);

double combine(Binary cb, double a, double b) { return cb(a, b); }

static Worker saved;
static void *userdata;
static void *invoke(void *arg) {
    int32_t *v = arg;
    *v = saved(userdata, *v);
    return NULL;
}

int32_t install(Worker cb, void *ctx, int32_t n) {
    pthread_t t;
    saved = cb;
    userdata = ctx;
    if (pthread_create(&t, NULL, invoke, &n)) return -1;
    pthread_join(t, NULL);
    return n;
}

int32_t sync_worker(Worker cb, void *ctx, int32_t n) {
    int32_t result = install(cb, ctx, n);
    saved = NULL;
    userdata = NULL;
    return result;
}

int32_t cached(int32_t n) { return saved(userdata, n); }

// The reviewed header describes logical arguments. Async submissions append
// these three physical arguments instead of a synchronous out pointer.
int32_t twice(int32_t x, double factor, Done done, uint64_t id, const uint8_t *flag) {
    if (!flag || !id || factor != 2.5) return -1;
    done(id, 0, (int64_t)(x * factor));
    return 0;
}

// At most one gated job at a time. Mode 0 rejects, 1 completes with an
// external error, 2 defers until the harness releases it, 3 completes twice.
static Done pending;
static const _Atomic uint8_t *cancel;
static uint64_t token;
static atomic_int ready;
int is_ready(void) { return atomic_load(&ready); }

int release_job(void);

int32_t delayed(int32_t mode, int32_t x, Done done, uint64_t id, const uint8_t *flag) {
    if (!mode) return -7;
    if (mode == 2) {
        pending = done;
        cancel = (const _Atomic uint8_t *)flag;
        token = id;
        atomic_store(&ready, 1);
        return 0;
    }
    // B has been registered. Retire A before publishing B.
    if (mode == 4 && release_job() != 1) return -7;
    done(id, mode == 1 ? -7 : 0, x * 2);
    if (mode == 3) done(id, 0, 999);
    return 0;
}

// Invoke from a different thread, even after AV has closed the table.
// No access to the cancellation pointer after the first completion.
int release_job(void) {
    if (!atomic_exchange(&ready, 0)) return -1;
    int seen = atomic_load(cancel);
    pending(token, 0, 999);
    pending(token, 0, 998);
    return seen;
}
