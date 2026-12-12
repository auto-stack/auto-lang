"""Blocking AV owner and external consumer capability checks."""
import argparse
import http.client
import json
from pathlib import Path
import socket
import subprocess
import tempfile
import time
import uuid

from av_source import write_blocking_service


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--exe", type=Path, required=True)
    parser.add_argument("--mode", choices=("installed", "direct-installed", "direct-missing", "unsupported", "missing", "language-installed", "language-missing", "language-unsupported"), default="installed")
    args = parser.parse_args()
    token = "blocking_" + uuid.uuid4().hex
    with socket.socket() as reservation:
        reservation.bind(("127.0.0.1", 0))
        port = reservation.getsockname()[1]
    address = f"127.0.0.1:{port}"
    scratch = Path(tempfile.gettempdir())
    with tempfile.TemporaryDirectory(prefix="plan890-blocking-", dir=scratch) as directory:
        path = Path(directory) / "main.at"
        # The language-level listener was removed with AutoVM. Exercise
        # the original expression as a separate no-fallback control before
        # running the supported host-managed AV equivalent.
        mode = args.mode.removeprefix("language-")
        if args.mode.startswith("language-"):
            path.write_text(
                '#[api(method = "GET", path = "/api/value/:id")]\n'
                f'fn value(id int, suffix str) Str {{ return "{token}" }}\n'
                f'fn main() int {{ http.server_listen(http.server(), "{address}"); return 0 }}\n',
                encoding="utf-8",
            )
            old = [str(args.exe.resolve()), str(path), address]
            if mode == "installed":
                old.append("--install-adapter")
            if mode == "unsupported":
                old.append("--async-only")
            retired = subprocess.run(old, input="shutdown\n", text=True, capture_output=True, timeout=20)
            assert retired.returncode != 0, retired
            assert "source.undefined" in retired.stderr and "server_listen" in retired.stderr, retired
            with socket.socket() as released:
                released.bind(("127.0.0.1", port))
            print(json.dumps({"retired_expression": "http.server_listen", "exit": retired.returncode}))
        write_blocking_service(path, token, mode.startswith("direct-"))
        with tempfile.TemporaryFile(mode="w+", encoding="utf-8") as output, tempfile.TemporaryFile(mode="w+", encoding="utf-8") as errors:
            command = [str(args.exe.resolve()), str(path), address]
            if mode in ("installed", "direct-installed"):
                command.append("--install-adapter")
            if mode == "unsupported":
                command.append("--async-only")
            child = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=output, stderr=errors, text=True)
            try:
                if mode not in ("installed", "direct-installed"):
                    child.communicate(input="", timeout=20)
                    errors.seek(0)
                    diagnostics = errors.read()
                    assert child.returncode != 0, diagnostics
                    assert ("does not support blocking listeners" if mode == "unsupported" else "adapter is not installed") in diagnostics, diagnostics
                    with socket.socket() as released:
                        released.bind(("127.0.0.1", port))
                    print(json.dumps({"mode": args.mode, "child_exit": child.returncode, "no_listener": True}))
                    return
                deadline = time.monotonic() + 25
                def request(path):
                    connection = http.client.HTTPConnection("127.0.0.1", port, timeout=1)
                    try:
                        connection.request("GET", path)
                        response = connection.getresponse()
                        return response.status, response.read()
                    finally:
                        connection.close()
                observed = None
                while time.monotonic() < deadline:
                    if child.poll() is not None:
                        errors.seek(0)
                        raise AssertionError(errors.read())
                    try:
                        observed = request("/api/value/17?suffix=ok")
                        if observed == ((404, b"") if mode == "direct-installed" else (200, json.dumps(token).encode())):
                            break
                    except (OSError, http.client.HTTPException):
                        pass
                    time.sleep(0.05)
                if mode == "direct-installed":
                    assert observed == (404, b""), observed
                else:
                    assert observed == (200, json.dumps(token).encode()), observed
                    assert request("/api/value/17")[0] == 400
                    assert request("/api/value/not-an-int?suffix=ok")[0] == 400
                    assert request("/not-registered")[0] == 404
                child.stdin.write("shutdown\n")
                child.stdin.flush()
                assert child.wait(timeout=15) == 0
                errors.seek(0)
                diagnostics = errors.read()
                assert "shutdown wake=true controller_joined=true owner_thread_preserved=true scopes_delta=0" in diagnostics, diagnostics
                expected_calls = 0 if mode == "direct-installed" else 3
                assert f"scopes_delta=0 av={expected_calls}" in diagnostics, diagnostics
                output.seek(0)
                assert "blocking returned=true" in output.read()
                print(json.dumps({"mode": args.mode, "exact_json": mode != "direct-installed",
                                  "unknown_route":404, "owner_returned":True, "scopes_delta":0,
                                  "controller_joined":True}))
            finally:
                if child.poll() is None:
                    # Failure cleanup only, never counted as a successful return.
                    child.kill()
                    child.wait(timeout=5)


if __name__ == "__main__":
    main()
