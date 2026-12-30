"""Clock-capable AACE lowering. All timekeeping logic stays in the user's handlers."""
import json
import re
from aace_app_ir import Lower, Program, api, require, role, typed


class ClockLower(Lower):
    def invoke(self, target, args):
        if target.text() == "Time.now_sec" and not args:
            return "int", api(77)
        if target.text().endswith(".contains") and len(args) == 1:
            while len(target.children) == 1:
                target = target.children[0]
            obj = self.postfix(self.expr(target.children[0]), target.children[1:-1])
            return "bool", api(78, typed(obj, "str", target), typed(args[0], "str", target))
        return super().invoke(target, args)

    def expr(self, t):
        if t.kind != "age-format-string":
            return super().expr(t)
        require(role(t, "prefix") == "f", "unsupported string format")
        # The generated AGE tree gives us a single quoted token for f-strings.
        # Accept named locals and model fields. Reject unsupported placeholders
        # instead of treating them as literal text.
        text = json.loads(role(t, "quoted"))
        values = []
        for i, value in enumerate(re.split(r"\$\{(\.?[a-zA-Z_]\w*)\}", text)):
            if not i % 2:
                if "${" in value:
                    raise t.error("invalid or unsupported interpolation")
                if value:
                    values.append(self.string_id(value))
                continue
            if value.startswith("."):
                ty, slot = self.p.fields[value[1:]]
                obj = api(1, slot)
            else:
                ty, obj = self.env[value]
            if ty in ("int", "float"):
                obj = api(8 if ty == "int" else 9, obj)
            elif ty != "str":
                raise t.error(f"unsupported interpolation type: {ty}")
            values.append(obj)
        result = values[0] if values else "0"
        for value in values[1:]:
            result = api(5, result, value)
        return "str", result

    def stmt(self, t):
        if t.kind == "age-on-for":
            ty, source = self.expr(t.one(role="iter"))
            require(ty.startswith("List<"), "expected a list in for loop")
            outer = self.env.copy()
            items = self.bind("$items", ty)
            index = self.bind("$index", "int")
            elem = self.bind(role(t, "name"), ty[5:-1])
            body = "".join(self.stmt(c.children[0]) for c in t.children
                           if c.kind == "age-on-branch-stmt")
            self.env = outer
            return (f"var {items} = {source}\nvar {index} = 0\n"
                    f"for (ahost(51, 0, 0, 0) == 0 && ({index} < {api(73, items)})) {{\n"
                    f"var {elem} = {api(74, items, index)}\n{body}"
                    f"{index} = {self.int_op('+', index, '1')}\n}}\n")
        if t.kind == "age-on-push":
            ty, obj = self.env[role(t, "receiver")]
            require(ty.startswith("List<") and role(t, "method") == "push", "expected list.push")
            return api(71, obj, typed(self.expr(t.one(role="arg")), ty[5:-1], t)) + "\n"
        return super().stmt(t)


def clock_program(roots, entry, imports):
    return Program(roots, entry, imports, lower_cls=ClockLower)
