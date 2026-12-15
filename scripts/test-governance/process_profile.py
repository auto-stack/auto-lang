"""Optional Windows Job notifications. Job accounting, not event delivery, is authoritative."""
from __future__ import annotations

from collections import Counter
import ctypes
from ctypes import wintypes as W
import json
import ntpath
import re
import threading

from native_meter import IO, required


class Association(ctypes.Structure):
    _fields_ = [('key', ctypes.c_void_p), ('port', W.HANDLE)]


class UnicodeString(ctypes.Structure):
    _fields_ = [('length', W.USHORT), ('capacity', W.USHORT), ('data', ctypes.c_void_p)]


class ProcessBasic(ctypes.Structure):
    _fields_ = [('reserved', ctypes.c_size_t * 4), ('pid', ctypes.c_size_t),
                ('parent', ctypes.c_size_t)]


NEW_PROCESS = 6
EXIT_PROCESS = 7
ABNORMAL_EXIT_PROCESS = 8
MAX_RECORDS = 100_000
TEST_BINARY = re.compile(r'-[0-9a-f]{16}\.exe$')


def test_selector(command):
    """Retain only the libtest selector, never the rest of the command or environment."""
    match = re.search(r'(?:^|\s)--exact\s+(?:"([^"]+)"|(\S+))', command)
    if match:
        return match.group(1) or match.group(2)
    if re.search(r'(?:^|\s)--list(?:\s|$)', command):
        return '<list>'
    return None


def bind(kernel):
    signatures = {
        'CreateIoCompletionPort': ([W.HANDLE, W.HANDLE, ctypes.c_size_t, W.DWORD], W.HANDLE),
        'GetQueuedCompletionStatus': ([W.HANDLE, ctypes.POINTER(W.DWORD),
                                       ctypes.POINTER(ctypes.c_size_t), ctypes.POINTER(ctypes.c_void_p),
                                       W.DWORD], W.BOOL),
        'PostQueuedCompletionStatus': ([W.HANDLE, W.DWORD, ctypes.c_size_t, ctypes.c_void_p], W.BOOL),
        'IsProcessInJob': ([W.HANDLE, W.HANDLE, ctypes.POINTER(W.BOOL)], W.BOOL),
        'GetProcessIoCounters': ([W.HANDLE, ctypes.POINTER(IO)], W.BOOL),
    }
    for name, (arguments, result) in signatures.items():
        function = getattr(kernel, name)
        function.argtypes, function.restype = arguments, result
    query = ctypes.WinDLL('ntdll').NtQueryInformationProcess
    query.argtypes = [W.HANDLE, W.ULONG, ctypes.c_void_p, W.ULONG, ctypes.POINTER(W.ULONG)]
    query.restype = W.LONG
    return query


class JobProfile:
    def __init__(self, kernel, job):
        self.kernel = kernel
        self.job = job
        self.query = bind(kernel)
        self.rows = []
        self.live = {}
        self.notes = Counter()
        self.error = None
        self.thread = threading.Thread(target=self.collect, daemon=True)
        self.port = required(kernel.CreateIoCompletionPort(-1, None, 0, 1), 'create profile port')
        try:
            association = Association(1, self.port)
            required(kernel.SetInformationJobObject(job, 7, ctypes.byref(association),
                                                    ctypes.sizeof(association)), 'associate profile port')
            self.thread.start()
        except BaseException:
            kernel.CloseHandle(self.port)
            raise

    def selector(self, handle):
        buffer = ctypes.create_string_buffer(65536 + ctypes.sizeof(UnicodeString))
        if self.query(handle, 60, buffer, len(buffer), None) != 0:
            return None
        value = UnicodeString.from_buffer(buffer)
        start = ctypes.addressof(buffer)
        if not value.data or not start <= value.data <= start + len(buffer) - value.length:
            return None
        return test_selector(ctypes.wstring_at(value.data, value.length // 2))

    def opened(self, pid):
        if pid in self.live:
            self.notes['duplicate_start'] += 1
            return
        if len(self.rows) >= MAX_RECORDS:
            self.notes['record_limit'] += 1
            return
        handle = self.kernel.OpenProcess(0x1000, False, pid)
        if not handle:
            self.notes['open_failed'] += 1
            return
        try:
            member = W.BOOL()
            if not self.kernel.IsProcessInJob(handle, self.job, ctypes.byref(member)) or not member:
                self.notes['membership_unverified'] += 1
                return
            image = ctypes.create_unicode_buffer(32768)
            size = W.DWORD(len(image))
            name = '<unknown>'
            if self.kernel.QueryFullProcessImageNameW(handle, 0, image, ctypes.byref(size)):
                name = ntpath.basename(image.value).lower()
            basic = ProcessBasic()
            parent = None
            if self.query(handle, 0, ctypes.byref(basic), ctypes.sizeof(basic), None) == 0:
                parent = basic.parent
            selector = self.selector(handle) if TEST_BINARY.search(name) else None
            row = dict(pid=pid, parent=parent, image=name, selector=selector)
            self.rows.append(row)
            self.live[pid] = handle, row
        finally:
            if pid not in self.live:
                self.kernel.CloseHandle(handle)

    def closed(self, pid):
        if pid not in self.live:
            self.notes['unpaired_exit'] += 1
            return
        handle, row = self.live.pop(pid)
        try:
            times = [W.FILETIME() for _ in range(4)]
            if not self.kernel.GetProcessTimes(handle, *(ctypes.byref(value) for value in times)):
                self.notes['times_failed'] += 1
                return
            start, end, kernel, user = [(value.dwHighDateTime << 32) + value.dwLowDateTime
                                        for value in times]
            if end < start or not start:
                self.notes['invalid_interval'] += 1
                return
            row.update(start_100ns=start, end_100ns=end, cpu_ms=(kernel + user) / 10000,
                       elapsed_ms=(end - start) / 10000)
            counters = IO()
            if self.kernel.GetProcessIoCounters(handle, ctypes.byref(counters)):
                row['io'] = counters.counters()
            else:
                self.notes['io_unavailable'] += 1
        finally:
            self.kernel.CloseHandle(handle)

    def collect(self):
        message, key, value = W.DWORD(), ctypes.c_size_t(), ctypes.c_void_p()
        try:
            while True:
                required(self.kernel.GetQueuedCompletionStatus(
                    self.port, ctypes.byref(message), ctypes.byref(key), ctypes.byref(value),
                    0xffffffff), 'read profile port')
                if not key.value:
                    break
                if message.value == NEW_PROCESS:
                    self.opened(value.value)
                elif message.value in (EXIT_PROCESS, ABNORMAL_EXIT_PROCESS):
                    self.closed(value.value)
            for pid in list(self.live):
                self.closed(pid)
        except Exception as error:
            self.error = str(error)
        finally:
            for handle, _ in self.live.values():
                self.kernel.CloseHandle(handle)

    def stop(self):
        try:
            required(self.kernel.PostQueuedCompletionStatus(self.port, 0, 0, None), 'stop profile port')
            self.thread.join(timeout=5)
            if self.thread.is_alive():
                raise OSError('profile port drain deadline exceeded')
        finally:
            self.kernel.CloseHandle(self.port)

    def save(self, path, result):
        summary = {key: result[key] for key in ('job_processes', 'job_io', 'workload_cpu_ms', 'wall_ms',
                                                 'meter_cpu_ms', 'exit', 'error')}
        timed = [row for row in self.rows if 'cpu_ms' in row]
        summary.update(observed=len(self.rows), timed=len(timed),
                       missing=result['job_processes'] - len(self.rows),
                       cpu_gap_ms=result['workload_cpu_ms'] - sum(row['cpu_ms'] for row in timed),
                       notes=dict(self.notes), profile_error=self.error)
        with path.open('x', encoding='utf-8') as output:
            json.dump(dict(schema='job-process-profile/1', summary=summary, processes=self.rows), output)
        return summary
