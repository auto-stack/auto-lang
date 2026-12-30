"""Source-mapped component IR shared by the three desktop drivers.

The graphics stack supplies the view tree and resolved design bindings. This
module checks the model, text expressions and handler bodies against that tree.
Only the bounded, static component subset has a native lowering.
"""
import re
from hashlib import sha256


def span(node):
    return [node.start, node.end]


def _literal(node, ty):
    s = node.text()
    if ty == "int" and re.fullmatch(r"0|[1-9][0-9]{0,9}", s) and int(s) <= 2147483647:
        return int(s)
    if ty == "bool" and s in ("true", "false"):
        return s == "true"
    if ty == "str" and re.fullmatch(r'"[^"\\\x00-\x1f]+"', s):
        return s[1:-1]
    raise node.error(f"source.type-mismatch: expected a simple {ty} literal")


def _text(node, fields):
    if node.kind == "call":
        # Retain the development VM's helper calls. The native driver must
        # reject these explicitly until it has a call lowering.
        return dict(kind="call", span=span(node))
    s = node.text()
    if not s.startswith("`"):
        return dict(kind="text", span=span(node), parts=[dict(literal=_literal(node, "str"))])
    if not re.fullmatch(r"`[^`\\\x00-\x1f]+`", s):
        raise node.error("invalid text template")
    parts = []
    chunks = s[1:-1].split("$" + "{")
    if chunks[0]:
        parts.append(dict(literal=chunks[0]))
    for chunk in chunks[1:]:
        key, close, rest = chunk.partition("}")
        if not close or not key.startswith(".") or key[1:] not in fields:
            raise node.error(f"invalid model interpolation {key!r}")
        parts.append(dict(field=key[1:]))
        if rest:
            parts.append(dict(literal=rest))
    return dict(kind="text", span=span(node), parts=parts)


def _assignment(stmt, fields):
    node = stmt.one(kind="age-view-assign-stmt")
    field = node.one(role="field").text()
    if field not in fields:
        raise node.error(f"unknown field {field}")
    ty = fields[field]["type"]
    op = node.one(role="op").text()
    expr = node.one(role="rhs")
    if op == "=" and ty == "bool" and expr.text() == "!." + field:
        op, operand = "not", None
    elif op == "=":
        op, operand = "set", _literal(expr, ty)
    elif ty == "int" and op in ("+=", "-="):
        op, operand = ("add" if op == "+=" else "sub"), _literal(expr, ty)
    else:
        raise node.error(f"unsupported {ty} assignment {op}")
    return dict(field=field, op=op, value=operand, span=span(node))


def component_hir(root, layout, package):
    rows = list(root.walk())
    fields, events, texts = {}, {}, []
    for n in rows:
        if n.kind == "age-model-field":
            key = n.one(role="field").text()
            ty = n.one(role="ty").text()
            if key in fields or n.one(role="kw").text() != "var":
                raise n.error("expected a unique mutable model field")
            fields[key] = dict(slot=len(fields), type=ty, init=_literal(n.one(role="init"), ty),
                               span=span(n))
    for i, n in enumerate(rows):
        if n.kind in {"age-text-item", "age-text-props", "age-text-bare"}:
            texts.append(_text(n.one(role="text"), fields))
        if n.kind == "age-on-member":
            raise n.error("unsupported handler")
        if n.kind not in {"age-inline-lambda", "age-on-widget-handler"}:
            continue
        inline = n.kind == "age-inline-lambda"
        name = f"inline_{i}" if inline else n.one(role="msg").text()
        kind = "age-view-stmt" if inline else "age-on-widget-stmt"
        body = [_assignment(s, fields) for s in n.children if s.kind == kind]
        if name in events or not body or len(body) != sum(
                1 for row in n.walk() if row.kind == "age-view-assign-stmt"):
            raise n.error("unsupported, empty or duplicate handler")
        events[name] = dict(inline=inline, span=span(n), body=body)
    if set(events) != set(layout["handlers"]) or len(texts) != layout["text_count"]:
        raise root.error("component and view disagree on handlers or text slots")
    design = layout["design"]
    theme = design["theme"]
    names = set(package["imports"]) or {"Auto"}
    if not theme and "Auto" not in names:
        raise root.error("undeclared theme 'Auto'")
    if theme:
        used = [fields[theme]["init"]]
        used.extend(stmt["value"] for e in events.values() for stmt in e["body"]
                    if stmt["field"] == theme)
        for choice in used:
            if choice not in names:
                raise root.error(f"undeclared theme {choice!r}")
    return dict(schema="aace.ui.component/1", source_sha256=sha256(root.source).hexdigest(),
                component=layout["name"], desktop=package["desktop"],
                theme_digest=package["identity_digest"],
                imports=package["imports"], fields=fields, texts=texts, events=events, design=design,
                bindings=layout["bindings"], view=layout["view"])


def lower_scalars(hir):
    """Use the checked i32 ABI for mutable slots and immutable UTF-8 pool IDs."""
    strings, functions = [], []

    def scalar(value):
        if type(value) is str:
            if value not in strings:
                strings.append(value)
            return strings.index(value)
        return int(value)

    def function(expr, arity=0):
        name = f"ui_f{len(functions)}"
        functions.append(dict(name=name, expr=str(expr), arity=arity))
        return name

    initial = [function(scalar(f["init"])) for f in hir["fields"].values()]
    texts = []
    for item in hir["texts"]:
        if item["kind"] != "text":
            raise ValueError(f"native text helper unsupported at {item['span']}")
        texts.append([dict(literal_fn=function(scalar(part["literal"])))
                      if "literal" in part else part for part in item["parts"]])
    handlers = {}
    for event, handler in hir["events"].items():
        statements = []
        for stmt in handler["body"]:
            op, value = stmt["op"], stmt["value"]
            if op == "not":
                expr = "1 - x"
            elif op == "set":
                expr = str(scalar(value))
            else:
                expr = "x " + {"add": "+", "sub": "-"}[op] + f" {value}"
            statements.append(dict(slot=hir["fields"][stmt["field"]]["slot"],
                                   function=function(expr, int(op != "set")),
                                   read=op != "set"))
        handlers[event] = statements
    return dict(functions=functions, strings=strings, initial=initial, texts=texts, handlers=handlers)
