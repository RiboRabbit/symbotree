"""Pulse momentum — short/long energy MA crossover.

Illustrative scenario: Mara logs a stream of guest "energy" readings
(0..100) at the café counter. A short-window MA crossing above the long
window flips the pulse signal to +1 (lean into chatter); otherwise -1
(keep it quiet). Research prototype in Pandas; Symbotree QUANT-901/902
lifts it to a native C++ kernel.

@QuantKernel
"""

from __future__ import annotations

import numpy as np
import pandas as pd


def pulse_moving_average_crossover(energies, short_window=3, long_window=8):
    """Map Pandas rolling means + vectorized crossover into the unified ASG.

    Returns a Series of +1 / -1 pulse signals aligned to ``energies``.
    Complexity: O(n) over the series length with fixed windows.
    """
    df = pd.DataFrame({"energy": energies})
    df["ma_short"] = df["energy"].rolling(short_window).mean()
    df["ma_long"] = df["energy"].rolling(long_window).mean()
    # Vectorized crossover: +1 when short MA > long MA, else -1.
    df["signal"] = np.where(df["ma_short"] > df["ma_long"], 1, -1)
    return df["signal"]


def demo_pulse(energies=None):
    """Run a tiny demo series and return (energies, signals) as lists."""
    if energies is None:
        # Lived-in café hour: quiet open → lunch rush → afternoon lull.
        energies = [22, 25, 28, 40, 55, 70, 68, 50, 35, 30, 28, 45, 60, 72, 65]
    signals = pulse_moving_average_crossover(energies, short_window=3, long_window=8)
    return list(energies), [int(s) for s in signals.tolist()]


if __name__ == "__main__":
    energies, signals = demo_pulse()
    print("pulse demo (energy → signal):")
    for i, (e, s) in enumerate(zip(energies, signals)):
        lean = "chatter" if s > 0 else "quiet"
        print(f"  t={i:02d} energy={e:3d} signal={s:+d} ({lean})")
