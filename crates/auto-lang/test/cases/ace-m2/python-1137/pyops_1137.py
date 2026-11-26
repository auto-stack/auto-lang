"""Deterministic dispatch fixture for python-reflected-arithmetic.case.ad.

Every class here is small, pure and records the method that ran in one
process-wide event list. The two lanes and the independent reference import
the SAME module, so "which method ran, in what order" is observed identically
by all three:

* AV — the embedded interpreter of the prepared `py` provider imports it
  because the lane test first runs a ``use.py sys: path`` program on the same
  session, appending this directory to ``sys.path`` (no start-up environment
  variable is relied on);
* A2PY — the generated program runs with ``-I -B``, so the lane test copies
  this file next to the generated entry, whose directory is on ``sys.path``;
* the reference — ``python -I -B reflected_ref.py`` adds this directory
  itself.

A forward method answers from its OWN value with one arithmetic rule, its
reflected twin with a DIFFERENT rule, so a printed result names the method
that produced it even without the event list. Results are plain Python
numbers (int or float), which both lanes extract as Auto scalars.
"""
EVENTS = []


def reset():
    EVENTS.clear()


def events():
    """The recorded method events of this process, oldest first."""
    return " ".join(EVENTS)


def make(tag, value):
    """A Python value whose creation is an observable event."""
    EVENTS.append("make:" + tag)
    return Left(value)


class Left:
    """Forward methods succeed; there are NO reflected methods."""

    def __init__(self, value):
        self.value = value

    def __add__(self, other):
        EVENTS.append("L.add")
        return self.value + 100

    def __sub__(self, other):
        EVENTS.append("L.sub")
        return self.value - 100

    def __mul__(self, other):
        EVENTS.append("L.mul")
        return self.value * 2

    def __truediv__(self, other):
        EVENTS.append("L.div")
        return self.value / 2


class Right:
    """Forward methods refuse; reflected methods succeed."""

    def __init__(self, value):
        self.value = value

    def __add__(self, other):
        EVENTS.append("R.add?")
        return NotImplemented

    def __sub__(self, other):
        EVENTS.append("R.sub?")
        return NotImplemented

    def __mul__(self, other):
        EVENTS.append("R.mul?")
        return NotImplemented

    def __truediv__(self, other):
        EVENTS.append("R.div?")
        return NotImplemented

    def __radd__(self, other):
        EVENTS.append("R.radd")
        return self.value + 200

    def __rsub__(self, other):
        EVENTS.append("R.rsub")
        return self.value - 200

    def __rmul__(self, other):
        EVENTS.append("R.rmul")
        return self.value * 3

    def __rtruediv__(self, other):
        EVENTS.append("R.rdiv")
        return self.value / 4


class Sub(Right):
    """A real subclass of ``Right`` that overrides every reflected method."""

    def __radd__(self, other):
        EVENTS.append("S.radd")
        return self.value + 300

    def __rsub__(self, other):
        EVENTS.append("S.rsub")
        return self.value - 300

    def __rmul__(self, other):
        EVENTS.append("S.rmul")
        return self.value * 5

    def __rtruediv__(self, other):
        EVENTS.append("S.rdiv")
        return self.value / 8


class Same:
    """Forward methods refuse and reflected methods exist — but Python never
    reflects between two instances of ONE type."""

    def __init__(self, value):
        self.value = value

    def __add__(self, other):
        EVENTS.append("E.add?")
        return NotImplemented

    def __sub__(self, other):
        EVENTS.append("E.sub?")
        return NotImplemented

    def __mul__(self, other):
        EVENTS.append("E.mul?")
        return NotImplemented

    def __truediv__(self, other):
        EVENTS.append("E.div?")
        return NotImplemented

    def __radd__(self, other):
        EVENTS.append("E.radd")
        return self.value + 400

    def __rsub__(self, other):
        EVENTS.append("E.rsub")
        return self.value - 400

    def __rmul__(self, other):
        EVENTS.append("E.rmul")
        return self.value * 6

    def __rtruediv__(self, other):
        EVENTS.append("E.rdiv")
        return self.value / 16


class Base:
    """Forward methods succeed; NO reflected methods."""

    def __init__(self, value):
        self.value = value

    def __add__(self, other):
        EVENTS.append("B.add")
        return self.value + 10

    def __sub__(self, other):
        EVENTS.append("B.sub")
        return self.value - 10

    def __mul__(self, other):
        EVENTS.append("B.mul")
        return self.value * 7

    def __truediv__(self, other):
        EVENTS.append("B.div")
        return self.value / 32


class Kid(Base):
    """A real subclass of ``Base`` whose reflected override refuses."""

    def __radd__(self, other):
        EVENTS.append("K.radd?")
        return NotImplemented

    def __rsub__(self, other):
        EVENTS.append("K.rsub?")
        return NotImplemented

    def __rmul__(self, other):
        EVENTS.append("K.rmul?")
        return NotImplemented

    def __rtruediv__(self, other):
        EVENTS.append("K.rdiv?")
        return NotImplemented


class Seen:
    """No forward methods; the reflected methods answer from the TYPE of
    the other operand, so the result shows what the left value crossed as."""

    def __init__(self, value):
        self.value = value

    def __radd__(self, other):
        EVENTS.append("S.radd")
        return self.value + (100 if isinstance(other, str) else 200)


class Boom:
    """Every forward method raises; there are NO reflected methods."""

    def __init__(self, value):
        self.value = value

    def __add__(self, other):
        EVENTS.append("X.add!")
        raise ValueError("boom-1137-add")

    def __sub__(self, other):
        EVENTS.append("X.sub!")
        raise ValueError("boom-1137-sub")

    def __mul__(self, other):
        EVENTS.append("X.mul!")
        raise ValueError("boom-1137-mul")

    def __truediv__(self, other):
        EVENTS.append("X.div!")
        raise ValueError("boom-1137-div")
