"""Build ACE service fixtures using the checked AutoWeb file-channel helpers."""
import json
from pathlib import Path


def write_service(source, path, token, *, failures=False):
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
