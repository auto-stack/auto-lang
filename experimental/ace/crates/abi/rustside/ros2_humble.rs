//! auto-ffi provider ros2_humble/1 target=x86_64-unknown-linux-gnu profile=ros2-humble.v1
//!
//! PLAN-1007 T-C05: Real ROS2 Humble (`rclrs 0.8.0`) provider ABI for ACE/AV.
//! Carries the real ROS2 event/data path: DDS context and background executor,
//! `example_interfaces/srv/AddTwoInts` service client, zero-extra-copy
//! `rmw::Image` pub/sub pushed via `AceEventHostCtx` + `ForeignView`, Rust-side
//! payload allocation metering (C/RMW/FastDDS allocations remain `unknown` to
//! Rust and are never claimed 0), and clean owner release on shutdown.

// auto-ffi dep rclrs =0.8.0
// auto-ffi dep ros-env =0.3.0
// auto-ffi dep async-std =1.13.2

use rclrs::{
    Context, CreateBasicExecutor, ExecutorCommands, IntoPrimitiveOptions, Node, Publisher,
    QoSProfile, RclrsErrorFilter, SpinOptions, Subscription,
};
use ros_env::example_interfaces::srv::{AddTwoInts, AddTwoInts_Request, AddTwoInts_Response};
use ros_env::sensor_msgs::msg::rmw;
use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

const ERR_NOT_INIT: i32 = -1;
const ERR_BAD_ARG: i32 = -22;
const ERR_OVERFLOW: i32 = -34;
const ERR_TIMEOUT: i32 = -110;

static ALLOC_THRESHOLD: AtomicUsize = AtomicUsize::new(usize::MAX);
static LARGE_ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LARGE_BYTES: AtomicUsize = AtomicUsize::new(0);
static ALL_ALLOCS: AtomicUsize = AtomicUsize::new(0);

struct CountingAlloc;

#[global_allocator]
static ALLOC: CountingAlloc = CountingAlloc;

#[inline]
fn note_alloc(size: usize) {
    ALL_ALLOCS.fetch_add(1, Ordering::Relaxed);
    if size >= ALLOC_THRESHOLD.load(Ordering::Relaxed) {
        LARGE_ALLOCS.fetch_add(1, Ordering::Relaxed);
        LARGE_BYTES.fetch_add(size, Ordering::Relaxed);
    }
}

unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        note_alloc(layout.size());
        System.alloc(layout)
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        note_alloc(layout.size());
        System.alloc_zeroed(layout)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        note_alloc(new_size);
        System.realloc(ptr, layout, new_size)
    }
}

enum OwnedImage {
    Rmw(Box<rmw::Image>),
    Copied(Vec<u8>),
}

static NEXT_OWNER: AtomicU64 = AtomicU64::new(1);
static RELEASED_OWNERS: AtomicUsize = AtomicUsize::new(0);
static RECEIVED_FRAMES: AtomicUsize = AtomicUsize::new(0);
static BAD_CHECKSUMS: AtomicUsize = AtomicUsize::new(0);

fn owned_images() -> &'static Mutex<BTreeMap<u64, OwnedImage>> {
    static MAP: OnceLock<Mutex<BTreeMap<u64, OwnedImage>>> = OnceLock::new();
    MAP.get_or_init(|| Mutex::new(BTreeMap::new()))
}

unsafe extern "C" fn release_rmw_image(owner: u64) {
    RELEASED_OWNERS.fetch_add(1, Ordering::SeqCst);
    if let Ok(mut guard) = owned_images().lock() {
        guard.remove(&owner);
    }
}

fn store_owned_image(img: OwnedImage) -> (u64, *const u8, u64) {
    let owner = NEXT_OWNER.fetch_add(1, Ordering::Relaxed);
    let (ptr, len) = match &img {
        OwnedImage::Rmw(msg) => {
            let slice = msg.data.as_slice();
            (slice.as_ptr(), slice.len() as u64)
        }
        OwnedImage::Copied(buf) => (buf.as_ptr(), buf.len() as u64),
    };
    owned_images()
        .lock()
        .expect("owned images lock")
        .insert(owner, img);
    (owner, ptr, len)
}

enum RosSub {
    Image(Subscription<rmw::Image>),
}

struct ActiveSub {
    _sub: RosSub,
    av_sub_id: u64,
    ctx: i64,
}

struct RuntimeState {
    _commands: Arc<ExecutorCommands>,
    node: Node,
    generation: u64,
    stop: Arc<AtomicBool>,
    spin_thread: Option<std::thread::JoinHandle<()>>,
    topics: Vec<String>,
    pubs: BTreeMap<(i32, i32), Publisher<rmw::Image>>,
    subs: BTreeMap<i32, ActiveSub>,
}

fn runtime() -> &'static Mutex<Option<RuntimeState>> {
    static RT: OnceLock<Mutex<Option<RuntimeState>>> = OnceLock::new();
    RT.get_or_init(|| Mutex::new(None))
}

fn qos_for(qos: i32, depth: u32) -> QoSProfile {
    let base = if qos == 1 {
        QoSProfile::topics_default().reliable()
    } else {
        QoSProfile::topics_default().best_effort()
    };
    base.keep_last(depth.max(1))
}

fn topic_name(topics: &[String], topic_id: i32, fallback: &str) -> String {
    if topic_id > 0 {
        if let Some(name) = topics.get((topic_id - 1) as usize) {
            return name.clone();
        }
    }
    fallback.to_string()
}

fn expected_byte(index: usize, seed: usize) -> u8 {
    ((index + seed) % 251) as u8
}

/// Initialize the shared ROS2 Humble context, node, and background executor thread.
// auto-ffi fn ros_init symbol=ros2.init.v1 form=pure ret=i32
pub fn ros_init(node_name: &str, generation: i32) -> i32 {
    let mut guard = match runtime().lock() {
        Ok(g) => g,
        Err(_) => return ERR_NOT_INIT,
    };
    if let Some(rt) = guard.as_mut() {
        rt.generation = generation.max(1) as u64;
        return 1;
    }
    let stop = Arc::new(AtomicBool::new(false));
    let spin_stop = stop.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    let owned_node_name = if node_name.is_empty() {
        "ace_ros2_provider".to_string()
    } else {
        node_name.to_string()
    };
    let handle = std::thread::spawn(move || {
        let init = (|| -> Result<(Arc<ExecutorCommands>, Node, _), String> {
            let ctx = Context::default_from_env().map_err(|e| e.to_string())?;
            let executor = ctx.create_basic_executor();
            let commands = executor.commands().clone();
            let node = executor
                .create_node(&owned_node_name)
                .map_err(|e| e.to_string())?;
            Ok((commands, node, executor))
        })();
        match init {
            Ok((commands, node, mut executor)) => {
                let _ = tx.send(Ok((commands, node)));
                while !spin_stop.load(Ordering::SeqCst) {
                    let _ = executor
                        .spin(SpinOptions::spin_once().timeout(Duration::from_millis(15)))
                        .timeout_ok();
                }
            }
            Err(err) => {
                let _ = tx.send(Err(err));
            }
        }
    });
    match rx.recv() {
        Ok(Ok((commands, node))) => {
            *guard = Some(RuntimeState {
                _commands: commands,
                node,
                generation: generation.max(1) as u64,
                stop,
                spin_thread: Some(handle),
                topics: Vec::new(),
                pubs: BTreeMap::new(),
                subs: BTreeMap::new(),
            });
            1
        }
        _ => {
            stop.store(true, Ordering::SeqCst);
            let _ = handle.join();
            ERR_NOT_INIT
        }
    }
}

fn ensure_topic_slot(rt: &mut RuntimeState, topic: &str) -> Result<i32, i32> {
    if topic.is_empty() {
        return Err(ERR_BAD_ARG);
    }
    if let Some(idx) = rt.topics.iter().position(|t| t == topic) {
        return Ok(idx as i32 + 1);
    }
    rt.topics.push(topic.to_string());
    Ok(rt.topics.len() as i32)
}

/// Register a topic or service name and return its 1-based integer slot ID.
// auto-ffi fn ros_set_topic symbol=ros2.set_topic.v1 form=pure ret=i32
pub fn ros_set_topic(topic: &str) -> i32 {
    let mut guard = match runtime().lock() {
        Ok(g) => g,
        Err(_) => return ERR_NOT_INIT,
    };
    let Some(rt) = guard.as_mut() else {
        return ERR_NOT_INIT;
    };
    match ensure_topic_slot(rt, topic) {
        Ok(id) => id,
        Err(code) => code,
    }
}

/// Reset and arm the Rust-side payload allocation meter threshold in bytes.
// auto-ffi fn ros_meter_begin symbol=ros2.meter.begin.v1 form=pure ret=i32
pub fn ros_meter_begin(_tag: &str, threshold_bytes: i32) -> i32 {
    let thresh = if threshold_bytes < 0 {
        usize::MAX
    } else {
        threshold_bytes as usize
    };
    ALLOC_THRESHOLD.store(thresh, Ordering::SeqCst);
    LARGE_ALLOCS.store(0, Ordering::SeqCst);
    LARGE_BYTES.store(0, Ordering::SeqCst);
    ALL_ALLOCS.store(0, Ordering::SeqCst);
    0
}

/// Read Rust-side meter or owner-lifecycle counters (`which`: 0..=6).
// auto-ffi fn ros_meter_stat symbol=ros2.meter.stat.v1 form=pure ret=i32
pub fn ros_meter_stat(_tag: &str, which: i32) -> i32 {
    let val = match which {
        0 => LARGE_ALLOCS.load(Ordering::SeqCst),
        1 => LARGE_BYTES.load(Ordering::SeqCst),
        2 => ALL_ALLOCS.load(Ordering::SeqCst),
        3 => owned_images().lock().map(|g| g.len()).unwrap_or(usize::MAX),
        4 => RELEASED_OWNERS.load(Ordering::SeqCst),
        5 => RECEIVED_FRAMES.load(Ordering::SeqCst),
        6 => BAD_CHECKSUMS.load(Ordering::SeqCst),
        _ => return ERR_BAD_ARG,
    };
    val.min(i32::MAX as usize) as i32
}

fn ensure_image_publisher_by_name(
    rt: &mut RuntimeState,
    topic: &str,
    qos: i32,
) -> Result<(i32, Publisher<rmw::Image>), i32> {
    let topic_id = ensure_topic_slot(rt, topic)?;
    let key = (topic_id, if qos == 1 { 1 } else { 0 });
    if let Some(existing) = rt.pubs.get(&key) {
        return Ok((topic_id, existing.clone()));
    }
    let opts = topic.qos(qos_for(key.1, 8));
    let publisher = rt
        .node
        .create_publisher::<rmw::Image>(opts)
        .map_err(|_| ERR_NOT_INIT)?;
    rt.pubs.insert(key, publisher.clone());
    Ok((topic_id, publisher))
}

/// Create/cache an `rmw::Image` publisher on `topic` and wait for `min_subs` matched subscribers.
// auto-ffi fn ros_pub_prepare symbol=ros2.pub_prepare.v1 form=pure ret=i32
pub fn ros_pub_prepare(topic: &str, qos: i32, min_subs: i32) -> i32 {
    let publisher = {
        let mut guard = match runtime().lock() {
            Ok(g) => g,
            Err(_) => return ERR_NOT_INIT,
        };
        let Some(rt) = guard.as_mut() else {
            return ERR_NOT_INIT;
        };
        match ensure_image_publisher_by_name(rt, topic, qos) {
            Ok((_, p)) => p,
            Err(code) => return code,
        }
    };
    let want = min_subs.max(1) as usize;
    let deadline = Instant::now() + Duration::from_secs(4);
    while publisher.get_subscription_count().unwrap_or(0) < want && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(25));
    }
    std::thread::sleep(Duration::from_millis(150));
    publisher.get_subscription_count().unwrap_or(0) as i32
}

/// Poll `RECEIVED_FRAMES` until at least `target_frames` arrive or `timeout_ms` elapses.
// auto-ffi fn ros_wait_received symbol=ros2.wait_received.v1 form=pure ret=i32
pub fn ros_wait_received(_tag: &str, target_frames: i32, timeout_ms: i32) -> i32 {
    let want = target_frames.max(0) as usize;
    let deadline = Instant::now() + Duration::from_millis(timeout_ms.max(0) as u64);
    while RECEIVED_FRAMES.load(Ordering::SeqCst) < want && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    RECEIVED_FRAMES
        .load(Ordering::SeqCst)
        .min(i32::MAX as usize) as i32
}

/// Publish a deterministic `rmw::Image` frame (`qos = best_effort`) with C-allocated payload.
// auto-ffi fn ros_pub_image symbol=ros2.pub_image.v1 form=pure ret=i32
pub fn ros_pub_image(topic: &str, size: i32, seed: i32) -> i32 {
    if size <= 0 || seed < 0 {
        return ERR_BAD_ARG;
    }
    let publisher = {
        let mut guard = match runtime().lock() {
            Ok(g) => g,
            Err(_) => return ERR_NOT_INIT,
        };
        let Some(rt) = guard.as_mut() else {
            return ERR_NOT_INIT;
        };
        let slot = match ensure_topic_slot(rt, topic) {
            Ok(id) => id,
            Err(code) => return code,
        };
        if let Some(existing) = rt.pubs.get(&(slot, 1)).or_else(|| rt.pubs.get(&(slot, 0))) {
            existing.clone()
        } else {
            match ensure_image_publisher_by_name(rt, topic, 0) {
                Ok((_, p)) => p,
                Err(code) => return code,
            }
        }
    };
    let len = size as usize;
    let seed_usize = seed as usize;
    let mut seq = rclrs::rosidl_runtime_rs::Sequence::<u8>::new(len);
    for (idx, b) in seq.as_mut_slice().iter_mut().enumerate() {
        *b = expected_byte(idx, seed_usize);
    }
    let mut msg = rmw::Image::default();
    msg.height = 1;
    msg.width = len as u32;
    msg.step = len as u32;
    msg.encoding = "mono8".into();
    msg.data = seq;
    if publisher.publish(msg).is_err() {
        return -5;
    }
    len.min(i32::MAX as usize) as i32
}

/// Open an AV bounded `ForeignView` subscription backed by `rclrs::Subscription<rmw::Image>`.
// auto-ffi fn ros_sub_image_start symbol=ros2.sub_image_start.v1 form=complete_event
pub fn ros_sub_image_start(ctx: i64, port: u64, topic: i32, qos: i32, cap: i32, copy: i32) -> i32 {
    if topic <= 0 || cap <= 0 {
        return ERR_BAD_ARG;
    }
    let mut guard = match runtime().lock() {
        Ok(g) => g,
        Err(_) => return ERR_NOT_INIT,
    };
    let Some(rt) = guard.as_mut() else {
        return ERR_NOT_INIT;
    };
    let name = topic_name(&rt.topics, topic, "");
    if name.is_empty() {
        return ERR_BAD_ARG;
    }
    let av_sub_id = ace_sub_open(ctx, cap as u32, 0);
    if av_sub_id == 0 || av_sub_id > i32::MAX as u64 {
        return -12;
    }
    let copy_payload = copy != 0;
    let gen = rt.generation;
    let opts = name.as_str().qos(qos_for(qos, (cap as u32).max(4)));
    let subscription =
        match rt
            .node
            .create_subscription::<rmw::Image, _>(opts, move |msg: rmw::Image| {
                RECEIVED_FRAMES.fetch_add(1, Ordering::SeqCst);
                let slice = msg.data.as_slice();
                if slice.is_empty() {
                    BAD_CHECKSUMS.fetch_add(1, Ordering::SeqCst);
                    return;
                }
                let owned = if copy_payload {
                    OwnedImage::Copied(slice.to_vec())
                } else {
                    OwnedImage::Rmw(Box::new(msg))
                };
                let (owner, ptr, len) = store_owned_image(owned);
                let _ = ace_sub_push_view(ctx, av_sub_id, ptr, len, owner, gen, release_rmw_image);
            }) {
            Ok(s) => s,
            Err(_) => {
                let _ = ace_sub_close(ctx, av_sub_id);
                return -5;
            }
        };
    let id_i32 = av_sub_id as i32;
    rt.subs.insert(
        id_i32,
        ActiveSub {
            _sub: RosSub::Image(subscription),
            av_sub_id,
            ctx,
        },
    );
    let _ = ace_port_complete_i32(ctx, port, id_i32);
    0
}

/// Bind an `EventPort` to receive the next `ForeignView` from `sub_id`, failing with `-110` on timeout.
// auto-ffi fn ros_sub_recv symbol=ros2.sub_recv.v1 form=complete_event ret=view
pub fn ros_sub_recv(ctx: i64, port: u64, sub_id: i32, timeout_ms: i32) -> i32 {
    if sub_id <= 0 {
        return ERR_BAD_ARG;
    }
    let stop_flag = {
        let guard = match runtime().lock() {
            Ok(g) => g,
            Err(_) => return ERR_NOT_INIT,
        };
        let Some(rt) = guard.as_ref() else {
            return ERR_NOT_INIT;
        };
        if !rt.subs.contains_key(&sub_id) {
            return ERR_BAD_ARG;
        }
        rt.stop.clone()
    };
    let rc = ace_sub_recv_bind(ctx, sub_id as u64, port);
    if rc < 0 {
        return rc;
    }
    if timeout_ms > 0 {
        let budget = Duration::from_millis(timeout_ms as u64);
        std::thread::spawn(move || {
            let deadline = Instant::now() + budget;
            while Instant::now() < deadline && !stop_flag.load(Ordering::SeqCst) {
                let rem = deadline.saturating_duration_since(Instant::now());
                std::thread::sleep(rem.min(Duration::from_millis(25)));
            }
            let _ = ace_port_complete_status(ctx, port, ERR_TIMEOUT);
        });
    }
    0
}

/// Unsubscribe from ROS2 and close the host-side bounded subscription channel.
// auto-ffi fn ros_sub_stop symbol=ros2.sub_stop.v1 form=complete_event ret=unit
pub fn ros_sub_stop(ctx: i64, port: u64, sub_id: i32) -> i32 {
    if sub_id <= 0 {
        return ERR_BAD_ARG;
    }
    let removed = {
        let mut guard = match runtime().lock() {
            Ok(g) => g,
            Err(_) => return ERR_NOT_INIT,
        };
        guard.as_mut().and_then(|rt| rt.subs.remove(&sub_id))
    };
    if let Some(sub) = removed {
        let _ = ace_sub_close(sub.ctx, sub.av_sub_id);
        drop(sub._sub);
        let _ = ace_port_complete_unit(ctx, port);
        0
    } else {
        ERR_BAD_ARG
    }
}

/// Issue an asynchronous `example_interfaces/srv/AddTwoInts` call with bounded timeout.
// auto-ffi fn ros_add_two_ints symbol=ros2.add_two_ints.v1 form=complete_event
pub fn ros_add_two_ints(ctx: i64, port: u64, a: i32, b: i32, svc_id: i32, ms: i32) -> i32 {
    let (node, service_name) = {
        let guard = match runtime().lock() {
            Ok(g) => g,
            Err(_) => return ERR_NOT_INIT,
        };
        let Some(rt) = guard.as_ref() else {
            return ERR_NOT_INIT;
        };
        (
            rt.node.clone(),
            topic_name(&rt.topics, svc_id, "add_two_ints"),
        )
    };
    let budget = Duration::from_millis(ms.max(100) as u64);
    std::thread::spawn(move || {
        let client = match node.create_client::<AddTwoInts>(&service_name) {
            Ok(c) => c,
            Err(_) => {
                let _ = ace_port_complete_status(ctx, port, -5);
                return;
            }
        };
        let outcome = async_std::task::block_on(async move {
            let fut = async move {
                client.notify_on_service_ready().await.map_err(|_| -5)?;
                let req = AddTwoInts_Request {
                    a: i64::from(a),
                    b: i64::from(b),
                };
                let resp: AddTwoInts_Response =
                    client.call(&req).map_err(|_| -5)?.await.map_err(|_| -5)?;
                i32::try_from(resp.sum).map_err(|_| ERR_OVERFLOW)
            };
            match async_std::future::timeout(budget, fut).await {
                Ok(inner) => inner,
                Err(_) => Err(ERR_TIMEOUT),
            }
        });
        match outcome {
            Ok(sum) => {
                let _ = ace_port_complete_i32(ctx, port, sum);
            }
            Err(status) => {
                let _ = ace_port_complete_status(ctx, port, status);
            }
        }
    });
    0
}

/// Tear down all active ROS2 subscriptions, publishers, executor thread, and host views.
// auto-ffi fn ros_shutdown symbol=ros2.shutdown.v1 form=complete_event ret=unit
pub fn ros_shutdown(ctx: i64, port: u64, _timeout_ms: i32) -> i32 {
    std::thread::spawn(move || {
        let taken = runtime().lock().ok().and_then(|mut g| g.take());
        if let Some(mut rt) = taken {
            for (_, sub) in std::mem::take(&mut rt.subs) {
                let _ = ace_sub_close(sub.ctx, sub.av_sub_id);
                drop(sub._sub);
            }
            rt.pubs.clear();
            rt.stop.store(true, Ordering::SeqCst);
            let spin_thread = rt.spin_thread.take();
            drop(rt);
            if let Some(handle) = spin_thread {
                let _ = handle.join();
            }
        }
        let _ = ace_port_complete_unit(ctx, port);
    });
    0
}
