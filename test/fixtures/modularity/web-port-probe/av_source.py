"""Build ACE service fixtures using the checked AutoWeb file-channel helpers."""
import json
from pathlib import Path


def service_helpers():
    fixture = (Path(__file__).resolve().parents[5] / "auto-web/crates/auto-web/tests"
               / "fixtures/ace-p983/av-runtime-service.at").read_text(encoding="utf-8")
    helpers = "".join(fixture[fixture.index("fn " + start + "("):fixture.index("fn " + end + "(")]
                      for start, end in [("digit_of", "counter_path"),
                                         ("stage_ascii_w16", "open_counter"),
                                         ("write_response_text", "counter_body"),
                                         ("read_request_into", "cl_prefix_byte")])
    # The production example reserves 128 UTF-16 code units for its short
    # scratch path. The external probe nests four temporary directories.
    helpers = helpers.replace("mem_alloc(256)", "mem_alloc(2048)")
    return helpers


def write_service(source, path, token, *, failures=False):
    helpers = service_helpers()
    routes = f'#[api(method = "GET", path = "{path}")]\nfn probe() Str {{ return {json.dumps(token)} }}\n'
    check = ""
    if failures:
        assert path == "/value"
        routes += '''#[api(method = "GET", path = "/bad")]
fn bad() int { return 37 }
#[api(method = "GET", path = "/slow")]
fn slow() int { return 0 }
'''
        # Match the path in the actual staged GET request. A nonzero program
        # exit is translated to a 500 by AutoWeb, not by the probe.
        check = '''    let region = mem_alloc(4096)
    let total = read_request_into(region)
    let code = mem_read_u8(region, 5)
    let freed = mem_free(region)
    if total < 8 { return 2 }
    if code == 98 { return bad() }
    if code == 115 { return slow() }
'''
    source.write_text(routes + helpers + r'''fn main() int {
    let body Str = "\"" + probe() + "\""
    let count = write_response_text("200 OK", body)
    if count <= 0 { return 1 }
''' + check + '''    return 0
}
''', encoding="utf-8")


def write_blocking_service(source, token, direct):
    """Real AV file-channel service. A direct listener has no matching route."""
    route = "/native-only" if direct else "/api/value/:id"
    source.write_text(f'#[api(method = "GET", path = "{route}")]\n'
                      f'fn value(id int, suffix Str) Str {{ return {json.dumps(token)} }}\n'
                      + service_helpers() + r'''
fn main() int {
    let region = mem_alloc(4096)
    let n = read_request_into(region)
    let start Str = "GET /api/value/"
    var i = start.len()
    var id = 0
    for i < n {
        let c = mem_read_u8(region, i)
        if c < 48 || c > 57 { break }
        id = id * 10 + c - 48
        i = i + 1
    }
    let key Str = "?suffix="
    var k = 0
    for k < key.len() && i + k < n {
        if mem_read_u8(region, i + k) != key.char_at(k).to_codepoint() { break }
        k = k + 1
    }
    var j = i + k
    var suffix Str = ""
    for j < n && mem_read_u8(region, j) != 32 {
        suffix = suffix + char.from_codepoint(mem_read_u8(region, j)).to(Str)
        j = j + 1
    }
    let freed = mem_free(region)
    if i == start.len() || k != key.len() || suffix == "" {
        let count = write_response_text("400 Bad Request", "{}")
        if count <= 0 { return 1 }
        return 0
    }
    let body Str = "\"" + value(id, suffix) + "\""
    let count = write_response_text("200 OK", body)
    if count <= 0 { return 1 }
    return 0
}
''', encoding="utf-8")
