"""Independent reference for operator-methods.case.ad (PLAN-1136).

Run as ``python -I -B tensor_ref.py <case-name>``. The Auto ``Tensor`` holds
one number, so the integer cases are plain integer arithmetic (Auto ``int``
division truncates) and the float case rounds through ``struct`` at each
step — the width the language assigns to that value. It reads no compiler
output.
"""
import struct
import sys


def f32(x):
    """Round to f32 precision, ties to even, and widen back: an Auto ``float``."""
    return struct.unpack("<f", struct.pack("<f", x))[0]


def int_tensor_forward():
    # (2 * 3), (2 * 3) + 1, (2 + 3) * (3 - 2) // 2 — Auto `int` division
    x1, x2 = 2, 3
    a = x1 * x2
    b = a + 1
    c = (x1 + x2) * (x2 - x1) // x1
    return [a, b, c]


def order_and_once():
    # left, right, mul, left, add, right, add — then (2 * 3) + 2 + 3 = 11
    return ["left", "right", "mul", "left", "add", "right", "add", 11]


def tensor_forward():
    x1, x2 = f32(2.0), f32(3.0)
    a = f32(x1 * x2)
    b = f32(a + f32(1.0))
    c = f32(f32(f32(x1 + x2) * f32(x2 - x1)) / x1)
    return [a, b, c]


REFERENCES = {
    "330-int-tensor-forward": int_tensor_forward,
    "350-order-and-once": order_and_once,
    "360-tensor-forward": tensor_forward,
}


def show(value):
    # the text the Auto program prints: the console prints a number without
    # Python's float decoration (`6`, not `6.0`) and words plain
    if isinstance(value, str):
        return value
    return f"{value:g}"


if __name__ == "__main__":
    for item in REFERENCES[sys.argv[1]]():
        print(show(item))
