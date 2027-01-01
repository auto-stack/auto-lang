"""Lower generated AGE function trees and AutoUI events to the AACE scalar ABI."""
from dataclasses import dataclass
import json
import re
from aace_ui import require


def parts(t, kind):
    return [c for c in t.children if c.kind == kind]


def role(t, name):
    return t.one(role=name).text()


def typed(value, expected, node):
    if value[0] != expected:
        raise node.error(f"expected {expected}, found {value[0]} in {node.text()[:100]}")
    return value[1]


@dataclass
class Function:
    module: str
    name: str
    params: list
    result: str
    body: object
    symbol: str
    handler: bool
    input_field: str | None = None
    initializer: bool = False


def api(op, *args):
    require(len(args) <= 3, "too many host arguments")
    return f"ahost({op}, " + ", ".join([*args, *(["0"] * (3-len(args)))]) + ")"


UNARY_MATH = {"math.sin": 79, "math.cos": 80, "math.tan": 81, "math.sqrt": 82}
STUB = "fn ahost(op int, x int, y int, z int) int { return 0 }\n"
PRELUDE = STUB + "fn abit(x bool) int {\nif (x) { return 1 }\nreturn 0\n}\n"
ENTRY = "fn main() int { return 0 }\n"
OPS = {"plus": "+", "minus": "-", "star": "*", "slash": "/", "percent": "%",
       "eq": "==", "ne": "!=", "gt": ">", "ge": ">=", "lt": "<", "le": "<=",
       "andand": "&&", "oror": "||"}
COMPARE = ("==", "!=", ">", ">=", "<", "<=")


def scalar_type(ty):
    if ty.startswith("[]"):
        return f"List<{scalar_type(ty[2:])}>"
    return "float" if ty == "double" else ty


def message_types(t):
    return [scalar_type(group.source[c.start:c.end].decode("utf-8"))
            for group in parts(t, "age-msg-payload")
            for c in group.walk() if c.role == "payload"]


def element_props(t):
    """Collect only this control's attributes, never a nested widget's."""
    for child in t.children:
        if child.kind == "age-view-entry":
            yield role(child, "key"), child.one(role="value")
        elif child.kind not in ("age-view-element", "age-view-compound-element"):
            yield from element_props(child)


class Program:
    def __init__(self, trees, entry, imports, lower_cls=None, record_fields=False):
        self.fields = {}
        self.static_data = {}
        self.no_action = False
        self.signatures = {}
        self.functions = []
        # String handles <= 0 reference the immutable pool. All producers,
        # including model marshaling, intern empty and single-ASCII strings
        # found here. Such values can be compared by handle in target code.
        self.strings = {"": 0}
        self.canonical = {"0"}
        self.floats = {}
        self.imports = imports
        self.entry = entry
        messages = {}
        model = []
        declared = []
        for module, tree in trees.items():
            for t in tree.walk():
                if t.kind == "age-model-field":
                    name = role(t, "field")
                    require(name not in self.fields and name not in self.static_data,
                            f"duplicate field {name}")
                    data = parts(t, "age-view-data-lit")
                    if data and not record_fields:
                        # Serialized by the view as read-only records. They are
                        # never scalar ABI slots and cannot be assigned below.
                        self.static_data[name] = t.one(role="init")
                        continue
                    model.append(t)
                    ty = "records" if data else scalar_type(role(t, "ty"))
                    self.fields[name] = ty, str(len(self.fields))
                if t.kind == "age-msg-variant":
                    name = role(t, "name")
                    require(name not in messages and not name.startswith("__"),
                            f"duplicate or reserved message {name}")
                    messages[name] = message_types(t)
                if t.kind == "fn-tail":
                    params = [(role(p, "name"), scalar_type(role(p, "ty"))) for ps in parts(t, "params")
                              for p in ps.walk() if p.kind == "param"]
                    self.add(module, role(t, "name"), params, scalar_type(role(t, "ty")),
                             t.one(role="body"), False)
                if t.kind == "age-on-widget-handler":
                    declared.append((module, t))
        self.inferred_messages = {}
        for module, t in declared:
            name = role(t, "msg")
            params = []
            if name not in messages:
                require(not name.startswith("__"), f"reserved handler name: {name}")
                self.inferred_messages[name] = []
            for group in parts(t, "age-on-handler-params"):
                for i, param in enumerate([group, *parts(group, "age-on-handler-param-tail")]):
                    require(i < len(messages.get(name, ())), f"message payload mismatch: {name}")
                    ty = (scalar_type(role(param, "param_ann"))
                          if any(x.role == "param_ann" for x in param.children)
                          else messages[name][i])
                    params.append((role(param, "param"), ty))
            require([ty for _, ty in params] == messages.get(name, []),
                    f"message payload mismatch: {name}")
            self.add(module, name, params, "int", t, True)
        implemented = {f.name for f in self.functions if f.handler}
        self.unhandled = {name: args for name, args in messages.items() if name not in implemented}
        self.add_events(trees[entry])
        self.initial_fields = model
        if not any(f.handler for f in self.functions) and (self.fields or self.static_data
                                                           or not self.functions):
            # A static widget still has executable code. Lower its real model
            # defaults through exactly the same backend as an event handler.
            self.add(entry, "__init_fields", [], "int", trees[entry], True, initializer=True)
        self.units = [(lower_cls or Lower)(self, f).emit() for f in self.functions]
        for digit in "0123456789":
            self.strings.setdefault(digit, len(self.strings))

    def add_events(self, tree):
        clicks = 0
        for t in tree.walk():
            if t.kind != "age-view-element":
                continue
            tag = role(t.children[0], "tag")
            if tag not in ("input", "textarea", "button"):
                continue
            props = dict(element_props(t))
            key = "onclick" if tag == "button" else "oninput"
            callback = props.get(key)
            if callback is not None:
                if not parts(callback, "age-inline-lambda"):
                    continue  # Named event is explicitly bound by the view.
                callback = callback.one(kind="age-inline-lambda")
                require([n.kind for n in callback.children[:3]] == ["lparen", "rparen", "fat-arrow"],
                        "expected parameterless event closure")
            if tag == "button":
                if callback is None:
                    self.no_action = True
                else:
                    self.add(self.entry, f"__Click{clicks}", [], "int", callback, True)
                    clicks += 1
                continue
            value = props.get("value")
            require(value is not None, "missing input binding")
            while len(value.children) == 1:
                value = value.children[0]
            require(value.kind == "leading-dot", "input must bind a model field")
            field = role(value, "member")
            require(field in self.fields, f"expected writable scalar field {field}")
            ty = self.fields[field][0]
            require(ty in ("str", "float", "int"), f"unsupported input type {ty}")
            self.add(self.entry, "__Input_" + field, [("", ty)], "int", callback or t,
                     True, input_field=field)

    def add(self, module, name, params, result, body, handler, **options):
        require(name not in self.signatures, f"ambiguous function or handler {name}")
        f = Function(module, name, params, result, body, f"au{len(self.functions)}", handler, **options)
        self.functions.append(f)
        self.signatures[name] = f


class Lower:
    def __init__(self, program, fn):
        self.p, self.fn = program, fn
        self.env = {}
        self.count = 0
        self.hoisted_len = {}

    def bind(self, name, ty):
        label = f"v{self.count}"
        self.count += 1
        self.env[name] = (ty, label)
        return label

    def _plan_len_hoists(self):
        """Hoist s.len() once at entry for unassigned str params used in loops or >=2 times."""
        if self.fn.handler or self.fn.initializer or self.fn.input_field:
            return ""
        str_params = {n: self.env[n][1] for n, t in self.fn.params if t == "str"}
        if not str_params:
            return ""
        assigned = set()
        for node in self.fn.body.walk():
            if node.kind in ("assign-stmt", "age-on-assign"):
                assigned.add(role(node, "name" if node.kind == "assign-stmt" else "field"))
        candidates = {n: loc for n, loc in str_params.items() if n not in assigned}
        if not candidates:
            return ""
        counts = {n: 0 for n in candidates}
        in_loop = set()

        def walk(node, loop_depth):
            ld = loop_depth + (1 if node.kind == "while-stmt" else 0)
            if node.kind == "call":
                txt = node.children[0].text()
                if txt.endswith(".len") and "." in txt:
                    base = txt[:-4]
                    if base in counts and not any(g.children for g in parts(node, "args")):
                        counts[base] += 1
                        if ld > 0:
                            in_loop.add(base)
            for ch in node.children:
                walk(ch, ld)

        walk(self.fn.body, 0)
        prelude = ""
        for name, loc in candidates.items():
            if counts[name] >= 2 or name in in_loop:
                label = f"v{self.count}"
                self.count += 1
                self.hoisted_len[loc] = label
                prelude += f"var {label} = {api(7, loc)}\n"
        return prelude

    def emit(self):
        params = ", ".join(self.bind(n, t) + " int" for n, t in self.fn.params)
        hoists = self._plan_len_hoists()
        body = hoists
        if self.fn.initializer:
            for field in self.p.initial_fields:
                ty, slot = self.p.fields[role(field, "field")]
                initial = typed(self.expr(field.one(role="init")), ty, field)
                body += api(2, slot, initial) + "\n"
        elif self.fn.input_field:
            # Update the bound value before evaluating the source closure.
            body += api(2, self.p.fields[self.fn.input_field][1], "v0") + "\n"
            if self.fn.body.kind == "age-inline-lambda":
                body += self.block(self.fn.body)
        else:
            body += self.block(self.fn.body)
        pure_leaf = (
            not self.fn.handler
            and not self.fn.initializer
            and not self.fn.input_field
            and "for (" not in body
            and not re.search(r"\bahost\((?:2|12|14|16|71|72|75|76),", body)
            and all(int(n) >= len(self.p.functions) for n in re.findall(r"\bau(\d+)\(", body))
        )
        guard = "" if pure_leaf else "if (ahost(51, 0, 0, 0) != 0) { return 0 }\n"
        end = "return 0\n" if self.fn.handler else ""
        return f"fn {self.fn.symbol}({params}) int {{\n{guard}{body}{end}}}\n"

    def block(self, t):
        outer = self.env.copy()
        result = []
        for node in t.children:
            if node.kind in ("stmt", "age-on-widget-stmt", "age-on-branch-stmt", "age-view-stmt"):
                result.append(self.stmt(node.children[0]))
            elif node.kind not in ("lbrace", "rbrace", "semi", "age-on-else", "if", "if-cond",
                                   "else", "dot", "ident", "age-on-handler-params", "arrow",
                                   "lparen", "rparen", "fat-arrow"):
                raise node.error("unexpected block element")
        self.env = outer
        return "".join(result)

    def stmt(self, t):
        k = t.kind
        if k in ("if-stmt", "age-on-if", "age-view-if-stmt", "while-stmt"):
            cond = self.condition(t.one(role="cond"))
            if k == "while-stmt":
                guard_var = f"v{self.count}"
                self.count += 1
                loop_body = self.block(t.one(role="body"))
                return (
                    f"var {guard_var} = 16\n"
                    f"for ({cond}) {{\n"
                    f"if ({guard_var} == 0) {{\n"
                    f"if (ahost(51, 0, 0, 0) != 0) {{ break }}\n"
                    f"{guard_var} = 16\n"
                    f"}}\n"
                    f"{guard_var} = {guard_var} - 1\n"
                    f"{loop_body}}}\n"
                )
            content = self.block(t.one(role="then") if k == "if-stmt" else t)
            result = f"if ({cond}) {{\n{content}}}"
            for c in parts(t, "else-block") + parts(t, "age-on-else"):
                if k == "if-stmt" and parts(c, "if-stmt"):
                    branch = self.stmt(c.one(kind="if-stmt"))
                elif c.kind == "age-on-else" and parts(c, "age-on-if"):
                    branch = self.stmt(c.one(kind="age-on-if"))
                else:
                    branch = self.block(c.one(kind="block") if k == "if-stmt" else c)
                result += " else {\n" + branch + "}"
            return result + "\n"
        if k == "return-stmt":
            return "return " + typed(self.expr(t.one(role="value")), self.fn.result, t) + "\n"
        if k == "break":
            return "break\n"
        if k == "expr-stmt":
            return self.expr(t.one(role="value"))[1] + "\n"
        if k == "age-view-call-stmt":
            return self.expr(t.one(role="call"))[1] + "\n"
        if k == "age-on-let":
            t = next(x for x in t.walk() if x.kind == "age-on-let-tail")
            k = t.kind
        if k in ("var-stmt", "age-on-var", "age-on-let-tail"):
            value = t.one(role="value")
            ty = scalar_type(role(t, "ann")) if any(c.role == "ann" for c in t.children) else None
            if not ty:
                ty, rhs = self.expr(value)
                require(ty != "unit", f"cannot use a unit initializer in {t.text()[:80]}")
            elif ty.startswith("List<") and value.text().strip() == "[]":
                rhs = api(70)
            else:
                rhs = typed(self.expr(value), ty, t)
            return f"var {self.bind(role(t, 'name'), ty)} = {rhs}\n"
        if k in ("assign-stmt", "age-on-assign", "age-view-assign-stmt"):
            plain = k == "assign-stmt"
            field = k == "age-view-assign-stmt"
            name = role(t, "name" if plain else "field")
            if field and name in self.p.static_data:
                raise t.error(f"cannot assign static data field {name}")
            ty, loc = (self.p.fields if field else self.env)[name]
            rhs = typed(self.expr(t.one(role="value" if plain else "rhs")), ty, t)
            if not plain and role(t, "op") != "=":
                op = role(t, "op")
                require(op in ("+=", "-=", "*=", "/=", "%="), f"unknown assignment {op}")
                rhs = self.binary(ty, api(1, loc) if field else loc, op[0], rhs, t)[1]
            return (api(2, loc, rhs) if field else f"{loc} = {rhs}") + "\n"
        raise t.error("unknown statement")

    def condition(self, t, parent=None):
        if t.kind in ("if-cond", "condition-expr", "expr"):
            return self.condition(t.children[0], parent)
        if t.kind in ("oror", "andand"):
            left, _, right = t.children
            op = OPS[t.kind]
            value = f"{self.condition(left, op)} {op} {self.condition(right, op)}"
            return f"({value})" if parent and parent != op else value
        value = typed(self.expr(t), "bool", t)
        # Comparison results are already predicates. Avoid a scalar bool
        # conversion and a second comparison when used as a branch.
        # A parenthesized boolean may also lower to abit(...). Keep that
        # expression as a scalar operand so its outer &&/|| cannot capture
        # the inner operators. The compact form is only safe for comparisons.
        if (value.startswith("abit(") and value.endswith(")")
                and "&&" not in value and "||" not in value):
            return value[5:-1]
        return value + " == 1"

    def string_id(self, text):
        pool = self.p.strings
        handle = str(-pool.setdefault(text, len(pool)))
        if len(text) == 1 and text.isascii():
            self.p.canonical.add(handle)
        return handle

    def expr(self, t):
        k = t.kind
        c = t.children
        if k == "call":
            return self.call(t)
        if k == "int-literal":
            return "int", str(int(t.text()))
        if k == "str-lit":
            return "str", self.string_id(json.loads(t.text()))
        if k == "affix-num":
            pool = self.p.floats
            return "float", str(-pool.setdefault(t.text(), len(pool)))
        if k in ("true-kw", "false-kw"):
            return "bool", "1" if k == "true-kw" else "0"
        if k == "ident":
            return self.env[t.text()]
        if k == "leading-dot":
            ty, field = self.p.fields[role(t, "member")]
            return ty, api(1, field)
        if k in ("condition-postfix", "postfix-expr") and len(c) > 1:
            return self.postfix(self.expr(c[0]), c[1:])
        if len(c) == 1:
            return self.expr(c[0])
        if len(c) == 3 and c[0].kind == "lparen":
            return self.expr(c[1])
        if len(c) == 2 and c[0].kind in ("bang", "minus"):
            return self.neg(c[0].kind, self.expr(c[1]), t)
        if k not in OPS or len(c) != 3:
            raise t.error("unknown expression")
        if k in ("andand", "oror"):
            return "bool", f"abit({self.condition(t)})"
        op = OPS[k]
        ty, lhs = self.expr(c[0])
        rhs = typed(self.expr(c[2]), ty, t)
        return self.binary(ty, lhs, op, rhs, t)

    def postfix(self, value, steps):
        for step in steps:
            ty, obj = value
            if ty.startswith("List<") and any(c.role == "index" for c in step.children):
                index = typed(self.expr(step.one(role="index")), "int", step)
                value = ty[5:-1], api(74, obj, index)
            else:
                raise step.error(f"unsupported postfix step on {ty}")
        return value

    @staticmethod
    def _split_ahost5(expr):
        """If expr is `ahost(5, A, B, 0)`, return (A, B) respecting nested parens."""
        if not (expr.startswith("ahost(5, ") and expr.endswith(", 0)")):
            return None
        inner = expr[len("ahost(5, "):-len(", 0)")]
        depth = 0
        split_at = None
        for idx, ch in enumerate(inner):
            if ch == "(":
                depth += 1
            elif ch == ")":
                depth -= 1
            elif ch == "," and depth == 0:
                if split_at is not None:
                    return None
                split_at = idx
        if split_at is None:
            return None
        return inner[:split_at].strip(), inner[split_at + 1:].strip()

    def binary(self, ty, lhs, op, rhs, t):
        if ty == "str" and op == "+":
            pair = self._split_ahost5(lhs)
            if pair is not None:
                return "str", api(84, pair[0], pair[1], rhs)
            return "str", api(5, lhs, rhs)
        if op in COMPARE:
            if ty == "str" and op in ("==", "!=") and (
                    lhs in self.p.canonical or rhs in self.p.canonical):
                return "bool", f"abit({lhs} {op} {rhs})"
            if ty in ("str", "float"):
                return "bool", api((20 if ty == "str" else 30) + COMPARE.index(op), lhs, rhs)
            return "bool", f"abit({lhs} {op} {rhs})"
        if ty == "float":
            return ty, api(40 + "+-*/%".index(op), lhs, rhs)
        if ty == "int":
            return ty, self.int_op(op, lhs, rhs)
        raise t.error("invalid operator")

    def int_op(self, op, lhs, rhs):
        # Evaluate both operands exactly once. A positive literal divisor
        # cannot be zero or trigger INT_MIN / -1.
        if op in ("/", "%") and rhs.isdecimal() and 0 < int(rhs) <= 2147483647:
            return f"({lhs} {op} {rhs})"
        if (rhs == "0" and op in ("+", "-")) or (rhs == "1" and op == "*"):
            return lhs
        index = len(self.p.functions) + "+-*/%".index(op)
        return f"au{index}({lhs}, {rhs})"

    def neg(self, op, value, t):
        ty, x = value
        if op == "bang" and ty == "bool":
            return ty, f"(1 - {x})"
        if op == "minus" and ty == "float":
            return ty, api(45, x)
        if op == "minus" and ty == "int":
            return ty, self.int_op("-", "0", x)
        raise t.error("invalid prefix")

    @staticmethod
    def _unwrap_single(node):
        while len(node.children) == 1:
            node = node.children[0]
        return node

    def _is_unit_slice(self, a_node, b_node):
        """Return True iff b_node is guaranteed equal to a_node + 1 without overflow."""
        a = self._unwrap_single(a_node)
        b = self._unwrap_single(b_node)
        if a.kind in ("int-literal", "int-lit") and b.kind in ("int-literal", "int-lit"):
            return int(b.text()) == int(a.text()) + 1
        if a.kind == "ident" and b.kind == "plus" and len(b.children) == 3:
            bl = self._unwrap_single(b.children[0])
            br = self._unwrap_single(b.children[2])
            if (bl.kind == "ident" and bl.text() == a.text()
                    and br.kind in ("int-literal", "int-lit") and int(br.text()) == 1):
                return True
        return False

    def call(self, t):
        target = t.children[0]
        prefix = []
        while len(target.children) == 2 and target.children[0].kind in ("bang", "minus"):
            prefix.append(target.children[0].kind)
            target = target.children[1]
        raw_args = []
        for group in parts(t, "args"):
            for arg in group.children:
                if arg.kind == "arg-tail":
                    arg = arg.one(kind="arg")
                raw_args.append(arg)
        # Fuse s.slice(idx, idx + 1) before lowering idx + 1 so checked-add isn't emitted.
        if target.text().endswith(".slice") and len(raw_args) == 2 and self._is_unit_slice(raw_args[0], raw_args[1]):
            t2 = target
            while len(t2.children) == 1:
                t2 = t2.children[0]
            if len(t2.children) >= 2:
                ty, obj = self.postfix(self.expr(t2.children[0]), t2.children[1:-1])
                if ty == "str":
                    idx_val = typed(self.expr(raw_args[0]), "int", target)
                    value = ("str", api(83, obj, idx_val))
                    for p in reversed(prefix):
                        value = self.neg(p, value, t)
                    return value
        args = [self.expr(arg) for arg in raw_args]
        value = self.invoke(target, args)
        for p in reversed(prefix):
            value = self.neg(p, value, t)
        return value

    def invoke(self, target, args):
        name = target.text()
        if name in self.p.signatures:
            f = self.p.signatures[name]
            if f.module != self.fn.module:
                require(name in self.p.imports[self.fn.module].get(f.module, []),
                        f"missing import {f.module}.{name} in {self.fn.module}")
            require(not f.handler and len(f.params) == len(args), f"invalid call {name}")
            xs = [typed(a, param[1], target) for a, param in zip(args, f.params)]
            return f.result, f.symbol + "(" + ", ".join(xs) + ")"
        if name in ("math.floor", "math.round") and len(args) == 1:
            return "float", api(10 if name == "math.floor" else 13, typed(args[0], "float", target))
        if name == "print" and len(args) == 1:
            return "unit", api(14, typed(args[0], "str", target))
        if name in UNARY_MATH and len(args) == 1:
            return "float", api(UNARY_MATH[name], typed(args[0], "float", target))
        if name == "math.pow" and len(args) == 2:
            return "float", api(15, *(typed(a, "float", target) for a in args))
        if name == "dom.copy_text" and len(args) == 1:
            return "unit", api(16, typed(args[0], "str", target))
        if name.startswith("storage."):
            if (name == "storage.get" and len(args) == 1 or name == "storage.set" and len(args) == 2):
                return "str", api(10 + len(args), *(typed(x, "str", target) for x in args))
        while len(target.children) == 1:
            target = target.children[0]
        if len(target.children) < 2:
            raise target.error(f"unknown call {name}")
        ty, obj = self.postfix(self.expr(target.children[0]), target.children[1:-1])
        method = name.rsplit(".", 1)[-1]
        if ty.startswith("List<"):
            elem = ty[5:-1]
            if method == "len" and not args:
                return "int", api(73, obj)
            if method == "push" and len(args) == 1:
                return "unit", api(71, obj, typed(args[0], elem, target))
            if method == "pop" and not args:
                return elem, api(72, obj)
        if ty == "str" and not args:
            if method == "is_digit":
                return "bool", api(17, obj)
            if method == "to_float":
                return "float", api(18, obj)
        if ty == "str" and method == "slice" and len(args) == 2:
            return "str", api(6, obj, *(typed(x, "int", target) for x in args))
        if not args:
            if method == "len" and ty == "str":
                if obj in self.hoisted_len:
                    return "int", self.hoisted_len[obj]
                return "int", api(7, obj)
            if method == "to_string" and ty in ("int", "float"):
                return "str", api(8 if ty == "int" else 9, obj)
            if method == "floor" and ty == "float":
                return ty, api(10, obj)
        raise target.error(f"unknown method {name}")


def checked_int(index, op):
    """Emit safe scalar arithmetic with a cold sticky-failure exit."""
    fail = "return ahost(52, 0, 0, 0)"
    lo, hi = "(-2147483647 - 1)", "2147483647"
    if op in ("+", "-"):
        # a op b is safe iff a lies within the shifted i32 bounds. Test
        # only the bound that cannot overflow for this sign of b.
        high_sign = ">" if op == "+" else "<"
        shift = "-" if op == "+" else "+"
        guard = (f"if (b {high_sign} 0) {{\n"
                 f"if (a > ({hi} {shift} b)) {{ {fail} }}\n"
                 f"}} else {{\nif (a < ({lo} {shift} b)) {{ {fail} }}\n}}\n")
    elif op in ("/", "%"):
        guard = (f"if (b == 0) {{ {fail} }}\n"
                 f"if (b == -1 && a == {lo}) {{ {fail} }}\n")
    else:
        # Native signed i32 checked multiplication: fast path for small
        # operands (|a|, |b| < 46340 cannot overflow i32), exact 4-quadrant
        # division bounds otherwise, avoiding a host call on every multiply.
        guard = (
            f"if (a > -46340 && a < 46340 && b > -46340 && b < 46340) {{ return a * b }}\n"
            f"if (a > 0) {{\n"
            f"if (b > 0) {{\nif (a > ({hi} / b)) {{ {fail} }}\n"
            f"}} else {{\nif (b < 0) {{\nif (b < ({lo} / a)) {{ {fail} }}\n}}\n}}\n"
            f"}} else {{\n"
            f"if (a < 0) {{\n"
            f"if (b > 0) {{\nif (a < ({lo} / b)) {{ {fail} }}\n"
            f"}} else {{\nif (b < 0) {{\nif (a < ({hi} / b)) {{ {fail} }}\n}}\n}}\n"
            f"}}\n}}\n"
        )
    return f"fn au{index}(a int, b int) int {{\n{guard}return a {op} b\n}}\n"


def partition(p, limit=24000):
    """Bound each SDK arena. Cross-unit calls use typed, generated import veneers."""
    # Collection programs may reserve more headroom for import veneers.
    limit = min(limit, getattr(p, "unit_limit", limit))
    groups = []
    start, length = 0, 0
    for i, body in enumerate(p.units):
        if length and length + len(body) > limit:
            groups.append(range(start, i))
            start, length = i, 0
        length += len(body)
    groups.append(range(start, len(p.units)))
    for group in groups:
        bodies = "".join(p.units[i] for i in group)
        used = {int(s) for s in re.findall(r"\bau(\d+)\(", bodies)}
        # Co-locate small nonrecursive leaves (including 1-hop leaf helpers
        # whose own callees are 0-dep leaves) when they fit within budget.
        # Replicas keep the exact checked body and scalar ABI; originals stay exported.
        budget = limit // 8
        inlined = set(group)
        fn_count = len(p.functions)
        def fn_deps(idx):
            return {int(s) for s in re.findall(r"\bau(\d+)\(", p.units[idx].split("\n", 1)[1])}

        for i in sorted(used.difference(inlined)):
            if i in inlined or i >= fn_count or p.functions[i].handler:
                continue
            leaf = p.units[i]
            deps = fn_deps(i)
            ext_fns = {j for j in deps if j < fn_count and j not in inlined}
            if i in ext_fns:
                continue
            # Allow 0-dep leaves or 1-hop helpers whose external deps are all small 0-dep leaves.
            bundle = [i]
            ok = True
            for d in sorted(ext_fns):
                if p.functions[d].handler:
                    ok = False
                    break
                d_deps = fn_deps(d)
                if any(k < fn_count and k not in inlined for k in d_deps):
                    ok = False
                    break
                bundle.append(d)
            if not ok:
                continue
            total_size = sum(len(p.units[k]) for k in bundle)
            if total_size > min(1200, budget):
                continue
            for k in bundle:
                if k in inlined:
                    continue
                bodies += p.units[k]
                inlined.add(k)
                used.discard(k)
                used.update(fn_deps(k))
            budget -= total_size
        used.difference_update(inlined)
        for offset, op in enumerate("+-*/%"):
            index = len(p.functions) + offset
            if index in used:
                used.remove(index)
                bodies += checked_int(index, op)
        for index in sorted(used.difference(group)):
            f = p.functions[index]
            args = [f"x{j}" for j in range(len(f.params))]
            bodies += f"fn {f.symbol}(" + ", ".join(a + " int" for a in args) + ") int {\n"
            for j, a in enumerate(args[3:]):
                bodies += api(50, str(j), a) + "\n"
            bodies += "return " + api(1000 + index, *args[:3]) + "\n}\n"
        yield group, PRELUDE + bodies + ENTRY
