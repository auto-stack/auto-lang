# file-transfer — real HTTP client example

Three ordinary client programs over the ACE standard library HTTP surface
(`PLAN-1147` T-09). They are the reference shapes for the legacy compatibility
entries:

| file | entry | old case |
| --- | --- | --- |
| `download.at` | `http.download(url, path) -> bool` | C-01 (`plan349_tests::test_http_download`) |
| `resume.at` | `http.download_resume(url, path, offset) -> bool` | C-02 (`test_http_download_resume`) |
| `upload.at` | `http.upload(url, path, receipt) -> int` | C-03 (`test_multipart_file_functional`) |

All three take `http://host[:port]/path` and work over loopback; the target
path is a normal Windows path (Unicode included). Downloads stream into a
same-directory `<target>.part` staging file and publish it atomically, so the
target is never half-written. Uploads stream the file as the default `file`
multipart part under its base name and fill a 32-byte receipt:

| offset | field |
| --- | --- |
| 0 | HTTP status |
| 4 | payload bytes moved |
| 8 | total (Content-Length, or the de-chunked body size) |
| 12 | error class: 0 ok, 1 status, 2 truncated, 3 head window, 4 I/O, 5 range, 6 validator, 7 limit |
| 16 | done flag |
| 20 | request head bytes |
| 24 | response head bytes |
| 28 | response body bytes |

`Transfer-Encoding: chunked` and `Connection: close` EOF framing are decoded;
a `Content-Length` body is the plain path. Exit codes: `0` success, `1`
failed (download/resume), `10 + class` (upload).

These are examples, not tests: the executed acceptance lives in
`experimental/ace/crates/av/tests/cases/httpfile_1147.rs`.
