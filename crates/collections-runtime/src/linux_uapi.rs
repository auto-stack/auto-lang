//! Raw syscall numbers are for the runtime target, independent of the link host.
//! AArch64 uses asm-generic, including ppoll, clone and dup3.
use crate::linux_os::*;

#[cfg(target_arch = "x86_64")]
mod arch {
    pub const STAT_MODE: usize = 24;
    pub const STAT_MTIME: usize = 96;
    pub const O_DIRECTORY: i32 = 0o200000;
    pub const SYS_ACCEPT4: isize = 288;
    pub const SYS_BIND: isize = 49;
    pub const SYS_CHDIR: isize = 80;
    pub const SYS_CLOCK_GETTIME: isize = 228;
    pub const SYS_CLONE: isize = 56;
    pub const SYS_CLOSE: isize = 3;
    pub const SYS_CONNECT: isize = 42;
    pub const SYS_DUP2: isize = 33;
    pub const SYS_EXECVE: isize = 59;
    pub const SYS_EXIT: isize = 60;
    pub const SYS_EXIT_GROUP: isize = 231;
    pub const SYS_FCHMODAT: isize = 268;
    pub const SYS_FLOCK: isize = 73;
    pub const SYS_FORK: isize = 57;
    pub const SYS_FSTAT: isize = 5;
    pub const SYS_FSYNC: isize = 74;
    pub const SYS_FUTEX: isize = 202;
    pub const SYS_GETCWD: isize = 79;
    pub const SYS_GETDENTS64: isize = 217;
    pub const SYS_GETPID: isize = 39;
    pub const SYS_GETRANDOM: isize = 318;
    pub const SYS_GETSOCKNAME: isize = 51;
    pub const SYS_GETSOCKOPT: isize = 55;
    pub const SYS_GETTID: isize = 186;
    pub const SYS_INOTIFY_ADD_WATCH: isize = 254;
    pub const SYS_INOTIFY_INIT1: isize = 294;
    pub const SYS_IOCTL: isize = 16;
    pub const SYS_KILL: isize = 62;
    pub const SYS_LINKAT: isize = 265;
    pub const SYS_LISTEN: isize = 50;
    pub const SYS_LSEEK: isize = 8;
    pub const SYS_MADVISE: isize = 28;
    pub const SYS_MKDIRAT: isize = 258;
    pub const SYS_MMAP: isize = 9;
    pub const SYS_MPROTECT: isize = 10;
    pub const SYS_MUNMAP: isize = 11;
    pub const SYS_NANOSLEEP: isize = 35;
    pub const SYS_NEWFSTATAT: isize = 262;
    pub const SYS_OPENAT: isize = 257;
    pub const SYS_PIPE2: isize = 293;
    pub const SYS_POLL: isize = 7;
    pub const SYS_READ: isize = 0;
    pub const SYS_READLINKAT: isize = 267;
    pub const SYS_RECVFROM: isize = 45;
    pub const SYS_RENAMEAT: isize = 264;
    pub const SYS_RT_SIGACTION: isize = 13;
    pub const SYS_SCHED_GETAFFINITY: isize = 204;
    pub const SYS_SCHED_YIELD: isize = 24;
    pub const SYS_SENDTO: isize = 44;
    pub const SYS_SETPGID: isize = 109;
    pub const SYS_SETSOCKOPT: isize = 54;
    pub const SYS_SHUTDOWN: isize = 48;
    pub const SYS_SOCKET: isize = 41;
    pub const SYS_SYMLINKAT: isize = 266;
    pub const SYS_UNAME: isize = 63;
    pub const SYS_UNLINKAT: isize = 263;
    pub const SYS_UTIMENSAT: isize = 280;
    pub const SYS_WAIT4: isize = 61;
    pub const SYS_WRITE: isize = 1;
}

#[cfg(target_arch = "aarch64")]
mod arch {
    pub const STAT_MODE: usize = 16;
    pub const STAT_MTIME: usize = 88;
    pub const O_DIRECTORY: i32 = 0o40000;
    pub const SYS_ACCEPT4: isize = 242;
    pub const SYS_BIND: isize = 200;
    pub const SYS_CHDIR: isize = 49;
    pub const SYS_CLOCK_GETTIME: isize = 113;
    pub const SYS_CLONE: isize = 220;
    pub const SYS_CLOSE: isize = 57;
    pub const SYS_CONNECT: isize = 203;
    pub const SYS_DUP3: isize = 24;
    pub const SYS_EXECVE: isize = 221;
    pub const SYS_EXIT: isize = 93;
    pub const SYS_EXIT_GROUP: isize = 94;
    pub const SYS_FCHMODAT: isize = 53;
    pub const SYS_FLOCK: isize = 32;
    pub const SYS_FSTAT: isize = 80;
    pub const SYS_FSYNC: isize = 82;
    pub const SYS_FUTEX: isize = 98;
    pub const SYS_GETCWD: isize = 17;
    pub const SYS_GETDENTS64: isize = 61;
    pub const SYS_GETPID: isize = 172;
    pub const SYS_GETRANDOM: isize = 278;
    pub const SYS_GETSOCKNAME: isize = 204;
    pub const SYS_GETSOCKOPT: isize = 209;
    pub const SYS_GETTID: isize = 178;
    pub const SYS_INOTIFY_ADD_WATCH: isize = 27;
    pub const SYS_INOTIFY_INIT1: isize = 26;
    pub const SYS_IOCTL: isize = 29;
    pub const SYS_KILL: isize = 129;
    pub const SYS_LINKAT: isize = 37;
    pub const SYS_LISTEN: isize = 201;
    pub const SYS_LSEEK: isize = 62;
    pub const SYS_MADVISE: isize = 233;
    pub const SYS_MKDIRAT: isize = 34;
    pub const SYS_MMAP: isize = 222;
    pub const SYS_MPROTECT: isize = 226;
    pub const SYS_MUNMAP: isize = 215;
    pub const SYS_NANOSLEEP: isize = 101;
    pub const SYS_NEWFSTATAT: isize = 79;
    pub const SYS_OPENAT: isize = 56;
    pub const SYS_PIPE2: isize = 59;
    pub const SYS_PPOLL: isize = 73;
    pub const SYS_READ: isize = 63;
    pub const SYS_READLINKAT: isize = 78;
    pub const SYS_RECVFROM: isize = 207;
    pub const SYS_RENAMEAT: isize = 38;
    pub const SYS_RT_SIGACTION: isize = 134;
    pub const SYS_SCHED_GETAFFINITY: isize = 123;
    pub const SYS_SCHED_YIELD: isize = 124;
    pub const SYS_SENDTO: isize = 206;
    pub const SYS_SETPGID: isize = 154;
    pub const SYS_SETSOCKOPT: isize = 208;
    pub const SYS_SHUTDOWN: isize = 210;
    pub const SYS_SOCKET: isize = 198;
    pub const SYS_SYMLINKAT: isize = 36;
    pub const SYS_UNAME: isize = 160;
    pub const SYS_UNLINKAT: isize = 35;
    pub const SYS_UTIMENSAT: isize = 88;
    pub const SYS_WAIT4: isize = 260;
    pub const SYS_WRITE: isize = 64;
}

pub(crate) use arch::*;

pub(crate) unsafe fn poll(fds: usize, count: usize, ms: usize) -> isize {
    #[cfg(target_arch = "x86_64")]
    {
        sc3(SYS_POLL, fds, count, ms)
    }
    #[cfg(target_arch = "aarch64")]
    {
        let mut ts = [(ms / 1000) as i64, ((ms % 1000) * 1_000_000) as i64];
        let timeout = if (ms as i32) < 0 {
            0
        } else {
            ts.as_mut_ptr() as usize
        };
        sc6(SYS_PPOLL, fds, count, timeout, 0, 8, 0)
    }
}

pub(crate) unsafe fn dup_to(fd: usize, to: usize) -> isize {
    #[cfg(target_arch = "x86_64")]
    {
        sc2(SYS_DUP2, fd, to)
    }
    #[cfg(target_arch = "aarch64")]
    {
        if fd == to {
            fd as isize
        } else {
            sc3(SYS_DUP3, fd, to, 0)
        }
    }
}

pub(crate) unsafe fn fork_process() -> isize {
    #[cfg(target_arch = "x86_64")]
    {
        sc0(SYS_FORK)
    }
    #[cfg(target_arch = "aarch64")]
    {
        sc6(SYS_CLONE, 17, 0, 0, 0, 0, 0)
    } // SIGCHLD, private address space
}
