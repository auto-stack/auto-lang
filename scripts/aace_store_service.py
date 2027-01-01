"""Resolve embedded REST calls to their original typed AACE functions.

This operation is compile-time only. A desktop package can dispatch a subset
of Http calls to an unambiguous service from its own checked metadata. Dynamic
URL components must occupy an entire integer path or query parameter.
"""
import re


def _pieces(node):
    if node[:2] == ("binary", "+"):
        yield from _pieces(node[2])
        yield from _pieces(node[3])
    elif node[0] == "lit" and isinstance(node[1], str):
        if "\x00" in node[1]:
            raise ValueError("invalid path literal")
        yield node[1]
    elif node[0] == "call" and node[1][0] == "member" and node[1][2] in ("to_string", "to_str", "str") and not node[2]:
        yield node[1][1]
    elif node[0] in ("id", "model", "member"):
        yield node
    else:
        raise ValueError(f"unsupported local URL component {node}")


def local_call(method, args, endpoints, names):
    verb = {
        "get": "GET", "get_json": "GET", "post": "POST", "post_json": "POST",
        "put": "PUT", "put_json": "PUT", "delete": "DELETE",
    }.get(method)
    if not verb or len(args) != (2 if verb in ("POST", "PUT") else 1):
        raise ValueError(f"unsupported local HTTP method or arguments {method}")
    dynamic, pieces = {}, []
    for value in _pieces(args[0]):
        if isinstance(value, str):
            pieces.append(value)
        else:
            marker = "\x00" + str(len(dynamic))
            dynamic[marker] = value
            pieces.append(marker)
    path, _, query = "".join(pieces).partition("?")
    if not path.startswith("/") or path.startswith("//"):
        raise ValueError("expected a package-local API path")
    segments = path.split("/")
    found = []
    for endpoint in endpoints:
        parts = endpoint["path"].split("/")
        if endpoint["method"] != verb or len(parts) != len(segments):
            continue
        provided = {}
        for part, segment in zip(parts, segments):
            if part.startswith(":") and segment in dynamic and part[1:] not in provided:
                provided[part[1:]] = dynamic[segment]
            elif part != segment:
                break
        else:
            found.append((endpoint["function"], provided))
    if len(found) != 1:
        raise ValueError(f"unknown or ambiguous {verb} endpoint {path!r}")
    name, supplied = found[0]
    fn = names.get(("back.api", name))
    if fn is None:
        raise ValueError(f"no synchronous handler for {verb} {path}")
    if query:
        for item in query.split("&"):
            key, _, marker = item.partition("=")
            if not re.fullmatch(r"[A-Za-z_]\w*", key) or marker not in dynamic or key in supplied:
                raise ValueError(f"invalid local query {key!r}")
            supplied[key] = dynamic[marker]
    for key, ty in fn.params:
        if key in supplied and ty not in ("int", "str", "Str"):
            raise ValueError(f"non-scalar dynamic URL field {key}")
    if len(args) == 2:
        payload = args[1]
        if (payload[:2] in (("call", ("member", ("id", "json"), "from_value")),
                            ("call", ("member", ("id", "json"), "stringify")))
                and len(payload[2]) == 1 and payload[2][0][0] == "object"):
            for k, value in payload[2][0][1].items():
                if k in supplied:
                    raise ValueError(f"duplicate local parameter {k}")
                supplied[k] = value
        elif payload[0] == "object":
            for k, value in payload[1].items():
                if k in supplied:
                    raise ValueError(f"duplicate local parameter {k}")
                supplied[k] = value
        elif payload[0] != "lit":
            missing = [n for n, _ in fn.params if n not in supplied]
            if not missing:
                raise ValueError("expected json.from_value with a record payload")
            for n in missing:
                supplied[n] = ("__json_field__", payload, n)
        else:
            raise ValueError("expected json.from_value with a record payload")
    if supplied.keys() != {n for n, _ in fn.params}:
        raise ValueError(f"wrong local API parameters for {name}")
    return fn, [supplied[n] for n, _ in fn.params]
