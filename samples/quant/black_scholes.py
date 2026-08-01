"""QUANT-901 fixture: mock Python options pricing (Black-Scholes call).

@QuantKernel
"""

from __future__ import annotations

import math


def black_scholes_call(S, K, T, r, sigma):
    """European call price via Black-Scholes (erf-based N(x))."""
    d1 = (math.log(S / K) + (r + 0.5 * sigma * sigma) * T) / (sigma * math.sqrt(T))
    d2 = d1 - sigma * math.sqrt(T)
    Nd1 = 0.5 * (1.0 + math.erf(d1 / math.sqrt(2.0)))
    Nd2 = 0.5 * (1.0 + math.erf(d2 / math.sqrt(2.0)))
    return S * Nd1 - K * math.exp(-r * T) * Nd2


def black_scholes_put(S, K, T, r, sigma):
    """European put via put-call parity on the call price."""
    call = black_scholes_call(S, K, T, r, sigma)
    return call - S + K * math.exp(-r * T)
