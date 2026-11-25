"""Independent native-Python reference for the torch cases of
python-reflected-arithmetic.case.ad (PLAN-1137).

Run as ``python -P -B torch_ref.py`` (``-I`` would hide the user site
PyTorch is installed in). The same PyTorch tensor on the right, then on the
left, of each operator — written by hand, computed by PyTorch itself. The
Auto program prints each scalar through a 32-bit ``float``; the values here
are exact at that width.
"""
import torch


def main():
    t = torch.tensor(2.0)
    print((8.0 - t).item())
    print((t - 8.0).item())
    print((8.0 / t).item())
    print((t / 8.0).item())
    print((8.0 + t).item())
    print((8.0 * t).item())
    # the runtime left values: an int 8, an f32 8.0 and an f64 8.0
    print((8 - t).item())
    print((8.0 / t).item())
    print((8.0 * t).item())


if __name__ == "__main__":
    main()
