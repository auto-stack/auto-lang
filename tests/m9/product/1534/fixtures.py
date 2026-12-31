"""Hand-checked PLAN-1534 V-01/V-02 expectations. All offsets are UTF-8 bytes."""
from dataclasses import dataclass


@dataclass(frozen=True)
class Argument:
    start: int
    text: str
    concrete: str
    bound: str
    satisfied: bool = True

    @property
    def span(self):
        return self.start, self.start + len(self.text.encode())


@dataclass(frozen=True)
class Application:
    span: tuple[int, int]
    text: str
    args: tuple[Argument, ...]  # In declaration slot order for these 1364 examples
    value: int | None = None  # Only individual successful function calls have a value


def choose_ab(start):
    return Application((start, start + 12), "choose(a, b)", (
        Argument(start + 7, "a", "Alpha", "First"),
        Argument(start + 10, "b", "Beta", "Second"),
    ), 42)


def choose_ba(start, *, valid):
    return Application((start, start + 12), "choose(b, a)", (
        Argument(start + 7, "b", "Beta", "First", valid),
        Argument(start + 10, "a", "Alpha", "Second"),
    ), 43 if valid else None)


ANCHOR = "multi-bound-alternating-instances"
ORIGINAL = (choose_ab(453), choose_ba(478, valid=True), choose_ab(503))

# Frozen source identities and application spans from 1527 @ 3b8c7c3649.
# The argument slices include complete constructors, not just type names.
CASES = {
    "multi-param-bounds-compose": (
        "3b7be52f45739b40d8243629e11c280fe7ea1f022e38a3c8fa33dcfad0448de1",
        (Application((310, 347), "combine(FirstOnly(40), SecondOnly(2))", (
            Argument(318, "FirstOnly(40)", "FirstOnly", "First"),
            Argument(333, "SecondOnly(2)", "SecondOnly", "Second"),
        ), 42),)),
    "multi-bound-nested-record": (
        "c54e99e19e8adb88e2d17306fc1d3432f72a5125e8a59e24ae838dde57c685cd",
        (Application((343, 356), "combine(a, b)", (
            Argument(351, "a", "Both<int>", "First"),
            Argument(354, "b", "Both<bool>", "Second"),
        ), 42),)),
    ANCHOR: ("b06a09cbee3de21eddf2760f2fa9f4173161a8677f54024859fdae2104bc394e", ORIGINAL),
    "multi-bound-first-missing": (
        "1dd4bb03ac5826155497ffaf5981e444a182f14bb193554a4f193d0775102707",
        (Application((246, 284), "combine(SecondOnly(40), SecondOnly(2))", (
            Argument(254, "SecondOnly(40)", "SecondOnly", "First", False),
            Argument(270, "SecondOnly(2)", "SecondOnly", "Second"),
        )),)),
    "multi-bound-second-missing": (
        "f9044c0a3982fca3c19fabf551cf12aeb88e67c2981c7c2c0eaa5e2bee54610b",
        (Application((264, 296), "combine(FirstOnly(40), Plain(2))", (
            Argument(272, "FirstOnly(40)", "FirstOnly", "First"),
            Argument(287, "Plain(2)", "Plain", "Second", False),
        )),)),
    "multi-bound-lookalike-unclaimed": (
        "2d4bf12b0eadcf6319614c73a0d77ea9775a341323ad0b4e06324382bc84e0f2",
        (Application((275, 311), "combine(Lookalike(40), Lookalike(2))", (
            Argument(283, "Lookalike(40)", "Lookalike", "First", False),
            Argument(298, "Lookalike(2)", "Lookalike", "Second", False),
        )),)),
    "inherited-bound-nested-record": (
        "8aee4dce651d1dbc93050bb671aa38fea97e53e5823917e12c26beea093b090f",
        (Application((251, 261), "Outer<Num>", (Argument(257, "Num", "Num", "Base"),)),
         Application((337, 352), "Outer<Box<int>>", (Argument(343, "Box<int>", "Box<int>", "Base"),)))),
    "mixed": ("a525034be7c4387878b9a70bca2f395e968c3db2304831723da7e42006fa1a15",
              (choose_ab(446), choose_ba(471, valid=False), choose_ab(496))),
    "swapped": ("2fd345cfbf57a6adb57ba0628036cb5275e3c46587e3dd02a8e34fd7ad26a279",
                (choose_ba(460, valid=False), choose_ab(485), choose_ab(510))),
    "legal-x": ("1cc4e5e7be95766984ab2ecc4ccfc0c41374f7b8179473b6eae66bfc52080a10", (choose_ab(446),)),
    "legal-z": ("f715f1543dd02196c2f8fb8e2e0b7a64bb88823c2ae57ec0e902dfa76aafebba", (choose_ab(446),)),
    "restored": ("b06a09cbee3de21eddf2760f2fa9f4173161a8677f54024859fdae2104bc394e", ORIGINAL),
}
