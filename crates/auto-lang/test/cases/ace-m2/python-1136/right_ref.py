"""Independent native-Python reference for the `400-python-object-on-the-right`
case of python-operators.case.ad.

Run as ``python -P -B right_ref.py`` (``-I`` would hide the user site
PyTorch is installed in). The PLAN-1136 rejection input written by hand:
`1.0 + x1` is the reflected `__radd__` of the tensor, computed by PyTorch.
"""
import torch


def main():
    x1 = torch.tensor(2.0, requires_grad=True)
    r = 1.0 + x1
    print(float(torch.tensor(r.item(), dtype=torch.float32)))


if __name__ == "__main__":
    main()
