"""Pure AACE package-service resolution and cross-unit ABI regressions."""
from types import SimpleNamespace
import unittest

from aace_app_ir import partition
from aace_store_service import local_call
from aace_store_dispatch import query_methods, route_code


def literal(text):
    return ("lit", text)


def path(*segments):
    node = literal(segments[0])
    for value in segments[1:]:
        segment = (literal(value) if isinstance(value, str) else
                   ("call", ("member", value, "to_string"), []))
        node = ("binary", "+", node, segment)
    return node


def record(**fields):
    return ("call", ("member", ("id", "json"), "from_value"), [("object", fields)])


class LocalCall(unittest.TestCase):
    def setUp(self):
        self.endpoints = [
            dict(method="GET", path="/items/:id", function="read"),
            dict(method="PUT", path="/items/:id", function="update"),
            dict(method="POST", path="/items", function="create"),
            dict(method="DELETE", path="/items/:id", function="remove"),
            dict(method="GET", path="/events", function="events"),
        ]
        self.names = {("back.api", name): SimpleNamespace(params=params) for name, params in (
            ("read", [("page", "int"), ("id", "int")]),
            ("update", [("name", "str"), ("id", "int")]),
            ("create", [("name", "str")]),
            ("remove", [("id", "int")]),
        )}
        self.key = ("id", "selected")
        self.page = ("model", "current")
        self.label = ("id", "label")
        self.item = path("/items/", self.key)

    def dispatch(self, method, *args):
        return local_call(method, args, self.endpoints, self.names)

    def test_parameters_follow_handler_order(self):
        for name, method, args, expected in (
            ("read", "get_json", [path("/items/", self.key, "?page=", self.page)],
             [self.page, self.key]),
            ("update", "put", [self.item, record(name=self.label)], [self.label, self.key]),
            ("create", "post", [literal("/items"), record(name=self.label)], [self.label]),
            ("remove", "delete", [self.item], [self.key]),
        ):
            with self.subTest(method=method):
                fn, ordered = self.dispatch(method, *args)
                self.assertIs(fn, self.names["back.api", name])
                self.assertEqual(ordered, expected)

    def test_reject_incomplete_or_out_of_package_calls(self):
        for method, args in (
            ("patch", [self.item, record(name=self.label)]),
            ("put", [self.item]),
            ("get_json", [literal("https://example.com/items")]),
            ("get_json", [literal("//example.com/items")]),
            ("get_json", [literal("/items/\x000")]),
            ("get_json", [("id", "url")]),
            ("get_json", [literal("/events")]),
            ("get_json", [path("/items/", self.key, "/extra")]),
            ("get_json", [path("/items/prefix", self.key)]),
            ("get_json", [path("/items/", self.key, "?page=", self.page, "&page=", self.key)]),
            ("get_json", [self.item]),
            ("put", [self.item, literal("body")]),
            ("put", [self.item, record(name=self.label, id=self.key)]),
            ("put", [self.item, record(name=self.label, extra=self.key)]),
        ):
            with self.subTest(method=method, args=args), self.assertRaises(ValueError):
                self.dispatch(method, *args)

    def test_reject_ambiguous_path_and_non_scalar_parameter(self):
        self.names["back.api", "remove"].params = [("id", "str")]
        fn, ordered = self.dispatch("delete", self.item)
        self.assertIs(fn, self.names["back.api", "remove"])
        self.assertEqual(ordered, [self.key])
        self.names["back.api", "remove"].params = [("id", "bool")]
        with self.assertRaisesRegex(ValueError, "non-scalar"):
            self.dispatch("delete", self.item)
        self.endpoints.append(dict(method="DELETE", path="/items/:item", function="remove"))
        with self.assertRaisesRegex(ValueError, "ambiguous"):
            self.dispatch("delete", self.item)


class Dispatch(unittest.TestCase):
    def test_read_only_view_boundary(self):
        def fn(symbol, result="int", module="calendar", handler=False):
            return SimpleNamespace(symbol=symbol, params=[("day", "int")],
                                   handler=handler, result=result, module=module)
        program = SimpleNamespace(functions=[fn("day"), fn("edit", handler=True),
                                            fn("load", module="back.api"), fn("reset", result="unit")])
        code = query_methods(program, lambda f, args: f.symbol + "(" + ",".join(args) + ")")
        self.assertEqual(code.count("fn query_"), 1)
        self.assertIn("fn query_day(&self", code)
        self.assertIn("day(arg(values.next().unwrap()))", code)
        self.assertIn("std::mem::take(a)", code)

    def test_invalid_page_tables(self):
        for paths, reason in (
            (["/books"], "missing root"),
            (["/", "/books/:book-id", "/books/:other-id"], "ambiguous"),
            (["/", "/:key/:key"], "duplicate parameter"),
            (["/", "/a//b"], "unsupported route"),
        ):
            with self.subTest(paths=paths), self.assertRaisesRegex(ValueError, reason):
                route_code(SimpleNamespace(routes=[(path, "page") for path in paths], names={}), None)
        program = SimpleNamespace(routes=[("/", "home")], names={
            ("home", "Init"): SimpleNamespace(params=[("id", "int")])})
        with self.assertRaisesRegex(ValueError, "Init requires arguments"):
            route_code(program, None)


class StoreUnits(unittest.TestCase):
    def test_abi_for_mixed_arguments_crossing_program_specific_limit(self):
        first = "fn au0() int {\nreturn au1(1, 2, 3, 4, 5, 6)\n}\n"
        second = "fn au1(x0 int, x1 int, x2 int, x3 int, x4 int, x5 int) int {\nreturn x3\n}\n"
        types = ["int", "str", "bool", "str", "bool", "int"]
        p = SimpleNamespace(units=[first, second], functions=[
            SimpleNamespace(handler=True, symbol="au0", params=[]),
            SimpleNamespace(handler=False, symbol="au1", params=list(enumerate(types))),
        ])
        self.assertEqual(len(list(partition(p))), 1)
        p.unit_limit = max(len(first), len(second))
        [(_, caller), (_, callee)] = partition(p)
        self.assertIn("ahost(50, 0, x3, 0)\nahost(50, 1, x4, 0)\nahost(50, 2, x5, 0)\n"
                      "return ahost(1001, x0, x1, x2)", caller)
        self.assertIn(second, callee)


if __name__ == "__main__":
    unittest.main()
