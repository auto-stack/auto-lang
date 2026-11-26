"""Independent native-Python reference for python-reflected-arithmetic.case.ad.

Run as ``python -I -B reflected_ref.py <case-name>``. Each case is the
corresponding Auto source written BY HAND as ordinary Python: the same
objects, the same infix expressions in the same order, computed by CPython's
own numeric protocol. It reads no compiler output and knows nothing about
Auto positions, so it is the oracle for the method that runs, its order and
the directed result — the two lanes are compared with it value by value
(the Rust lane tests compare numbers numerically: Auto prints ``105`` where
Python prints ``105.0``).
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import pyops_1137 as m  # noqa: E402

CASES = {}


def case(name):
    def register(fn):
        CASES[name] = fn
        return fn

    return register


def report(*values):
    for value in values:
        print(value)
    print(m.events())


def refuses(operation):
    """The caught twin: the operation raises, the handler runs once."""
    try:
        operation()
        print("no-error")
    except (TypeError, ValueError):
        print("caught")
    print(m.events())


@case("540-unrelated-forward")
def _():
    m.reset()
    a = m.Left(5)
    b = m.Right(7)
    report(a + b, a - b, a * b, a / b)


@case("550-reflect-after-refusal")
def _():
    m.reset()
    a = m.Same(5)
    b = m.Right(7)
    report(a + b, a - b, a * b, a / b)


@case("560-subclass-reflected")
def _():
    m.reset()
    a = m.Right(5)
    b = m.Sub(7)
    report(a + b, a - b, a * b, a / b)


@case("570-subclass-reflected-refuses")
def _():
    m.reset()
    a = m.Base(5)
    b = m.Kid(7)
    report(a + b, a - b, a * b, a / b)


@case("690-method-raises-with-reflected")
def _():
    m.reset()
    a = m.Boom(5)
    b = m.Right(7)
    refuses(lambda: a - b)


@case("700-text-left-operand")
def _():
    m.reset()
    a = m.Seen(7)
    report("x" + a)


@case("580-same-type-refuses")
def _():
    m.reset()
    a = m.Same(5)
    b = m.Same(7)
    refuses(lambda: a - b)


@case("590-both-refuse")
def _():
    m.reset()
    a = m.Same(5)
    b = m.Left(7)
    refuses(lambda: a - b)


@case("600-method-raises")
def _():
    m.reset()
    a = m.Boom(5)
    b = m.Left(7)
    refuses(lambda: a - b)


@case("640-left-failure-skips-right")
def _():
    m.reset()

    def program():
        return (m.Same(5) - m.Same(7)) + m.make("right", 1)

    refuses(program)


@case("650-evaluation-order-sub")
def _():
    m.reset()
    report(m.make("left", 5) - m.make("right", 7))


@case("660-evaluation-order-div")
def _():
    m.reset()
    report(m.make("left", 8) / m.make("right", 7))


@case("670-runtime-left-values")
def _():
    m.reset()
    b = m.Right(2)
    report(8 - b, 8.0 / b, 8.0 * b)


# The uncaught twins: the reference names the class CPython raises and
# records which methods ran before it — the position is an Auto fact the
# reference cannot know, so the lanes check it against the corpus oracle.
UNCAUGHT = {
    "610-uncaught-type-error": ("TypeError", lambda: m.Same(5) - m.Same(7)),
    "620-uncaught-method-raise": ("ValueError", lambda: m.Boom(5) - m.Left(7)),
    "630-nested-left-fails-first": (
        "TypeError",
        lambda: (m.Same(5) - m.Same(7)) + m.make("right", 1),
    ),
    "680-shifted-positions": ("TypeError", lambda: m.Same(5) - m.Same(7)),
}


def main():
    name = sys.argv[1]
    if name in CASES:
        CASES[name]()
        return
    class_name, program = UNCAUGHT[name]
    m.reset()
    try:
        program()
    except Exception as error:  # noqa: BLE001 - the reference reports the class
        print(type(error).__name__)
        print(m.events())
        print("raised")
        assert type(error).__name__ == class_name
        return
    raise SystemExit("the reference program must raise " + class_name)


if __name__ == "__main__":
    main()
