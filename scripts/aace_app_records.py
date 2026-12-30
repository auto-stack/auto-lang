"""Lower mutable AutoUI record arrays to typed AACE field assignments."""

import json

from aace_app_clock import ClockLower, clock_program
from aace_app_ir import Program, api, parts, role, typed


def rows(node):
    return [x for x in node.walk() if x.kind == "age-view-data-record"]


def columns(record):
    fields = parts(record, "age-view-data-field")
    result = {role(x, "key"): x.one(role="value") for x in fields}
    if not result or len(fields) != len(result):
        raise record.error("empty record or repeated key")
    return result


def literal_type(node):
    value = json.loads(node.text())
    return {str: "str", bool: "bool", int: "int"}[type(value)]


class RecordLower(ClockLower):
    def stmt(self, t):
        if t.kind != "age-view-assign-viewdata-stmt":
            return super().stmt(t)
        name = role(t, "field")
        if self.p.fields.get(name, (None,))[0] != "records" or role(t, "op") != "=":
            raise t.error("expected assignment to a record array")
        initial = next(f for f in self.p.initial_fields if role(f, "field") == name)
        schema = {k: literal_type(v) for k, v in columns(rows(initial)[0]).items()}
        # Fold adjacent literals. Only dynamic values cross the ABI at run time.
        # Build in a temporary so a reference always reads the previous field.
        segments = []
        pool = self.p.strings

        def flush(fragment):
            segments.append(str(-pool.setdefault(fragment, len(pool))))

        text = "["
        for i, row in enumerate(rows(t)):
            values = columns(row)
            if values.keys() != schema.keys():
                raise row.error(f"expected keys {list(schema)}")
            text += ",{" if i else "{"
            for j, (key, value) in enumerate(values.items()):
                text += ("," if j else "") + json.dumps(key) + ":"
                ty = schema[key]
                code = typed(self.expr(value.children[0]), ty, value)
                try:
                    literal = json.loads(value.text())
                except json.JSONDecodeError:
                    flush(text)
                    text = ""
                    segments.append(api({"str": 53, "bool": 54, "int": 8}[ty], code))
                else:
                    text += json.dumps(literal, ensure_ascii=False)
            text += "}"
        flush(text + "]")
        var = self.bind("#records", "str")
        lines = [f"var {var} = {segments[0]}"]
        lines.extend(f"{var} = " + api(5, var, x) for x in segments[1:])
        lines.append(api(2, self.p.fields[name][1], var))
        return "\n".join(lines) + "\n"


def record_program(roots, entry, imports):
    p = Program(roots, entry, imports, lower_cls=RecordLower, record_fields=True)
    p.extra_host = r"""
fn record_encode(rows: Vec<serde_json::Value>) -> i32 {
    heap(|a| a.put_s(serde_json::to_string(&rows).expect("record values")))
}
fn record_decode(id: i32) -> Vec<serde_json::Value> {
    heap(|a| serde_json::from_str(a.s(id)).expect("typed record array"))
}
fn extra_host(a: &mut Arena, op: i32, x: i32, _: i32, _: i32) -> Option<i32> {
    let text = match op {
        53 => serde_json::to_string(a.s(x)).expect("string"),
        54 => (x != 0).to_string(),
        _ => return None,
    };
    Some(a.put_s(text))
}
"""
    return p

def desktop_program(roots, entry, imports):
    """Use the same handler language across demos, independent of their names."""
    if any(node.kind == "age-view-assign-viewdata-stmt" for node in roots[entry].walk()):
        return record_program(roots, entry, imports)
    return clock_program(roots, entry, imports)
