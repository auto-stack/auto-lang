"""Independent native-Python reference for python-operators.case.ad (PLAN-1136).

Run as ``python -P -B gradient_ref.py`` (``-I`` would hide the user site
PyTorch is installed in). It is the user's PyTorch gradient example written by
hand: the same inputs and the same forward expression as the Auto source,
computed by PyTorch itself. It reads no compiler output.
"""
import torch


def main():
    x1 = torch.tensor(2.0, requires_grad=True)
    x2 = torch.tensor(3.0, requires_grad=True)
    a = x1 * x2
    b = a + 1.0
    y = torch.relu(b)
    y.backward()
    # the Auto program reads each scalar through a 32-bit ``float``
    print(float(torch.tensor(y.item(), dtype=torch.float32)))
    print(float(torch.tensor(x1.grad.item(), dtype=torch.float32)))
    print(float(torch.tensor(x2.grad.item(), dtype=torch.float32)))


if __name__ == "__main__":
    main()
