#!/usr/bin/env python3
"""Generator of the fixed RSA keys in `fixtures.rs` (next to this file).

What it generates: the fifteen `pub(super) const <NAME>: Fx` items at the end of
`fixtures.rs` (everything from the first `#[rustfmt::skip]` line to the end of
the file).  The hand-written part above that line (the module doc, `Fx`, the
DER / JWK helpers) is kept byte for byte.  The keys are made outside the rsa
crate because rsa 0.10 cannot generate a key below 1024 bits, cannot build
unbalanced primes and never generates multi-prime keys, and because the
fixtures are the tests' oracle: they must not come from the code under test.

Regenerate (from the repository root; rewrites `fixtures.rs` in place):

    python3 -I crates/api/elidex-api-crypto/src/tests/rsa/gen_fixtures.py

Check without writing (exit 1 and a message on stderr if the file differs):

    python3 -I crates/api/elidex-api-crypto/src/tests/rsa/gen_fixtures.py --check

Measurement inputs (not fixtures; nothing is written to `fixtures.rs`):

    python3 -I crates/api/elidex-api-crypto/src/tests/rsa/gen_fixtures.py --mf OUT.json

writes the two M-f keys (plan section 6) for `measure_prime_cap_time`.

Seeds: every fixture draws from its own `random.Random(seed)` (the `FIXTURES`
table below: const name, short name, seed), so the output is deterministic.
Primes: a random odd start in the requested range, stepped by 2 with a sieve
over the odd primes below 20000, a trial division by the first 200 of them,
then Miller-Rabin with base 2 and 24 random bases.  The shape of each fixture
is in the table of the `fixtures.rs` module doc.

Python: stdlib only (`math`, `random`, `sys`, `pathlib`).
Needs 3.8 or later (`math.prod`, `pow(a, -1, m)`); the committed output was
produced and checked with Python 3.15.2.  `BIG_12288` (two 6144-bit primes)
dominates the run time.
"""
import math
import random
import sys
from pathlib import Path

# (const name in fixtures.rs, short name, seed)
FIXTURES = [
    ("SMALL_512", "small512", 5121),
    ("E3_1024", "e3_1024", 1031),
    ("UNBALANCED_2048", "unbal", 2051),
    ("MULTI3_2048", "multi3", 3031),
    ("MULTI4_2048", "multi4", 4041),
    ("REC_E65537_2048", "rec_c1", 6011),
    ("REC_E2P33M1_2048", "rec_c2", 6022),
    ("WIDE_K_2048", "wide_b", 7071),
    ("K_POW2_2048", "kpow2", 8081),
    ("K0_2048", "k0", 8091),
    ("SHORT_D_1024", "short_d", 9091),
    ("BIG_12288", "big12288", 12288),
    ("PRIMES_U8", "primes_u8", 8008),
    ("PRIMES_U9", "primes_u9", 9009),
    ("PRIMES_U32", "primes_u32", 32032),
]
SEEDS = {name: seed for _, name, seed in FIXTURES}

SMALL = [p for p in range(3, 20000) if all(p % q for q in range(2, int(p ** 0.5) + 1))]

def is_prime(n, rng, rounds=24):
    if n < 2: return False
    for p in SMALL[:200]:
        if n % p == 0: return n == p
    d, s = n - 1, 0
    while d % 2 == 0: d //= 2; s += 1
    bases = [2] + [rng.randrange(3, n - 1) for _ in range(rounds)]
    for a in bases:
        x = pow(a, d, n)
        if x in (1, n - 1): continue
        for _ in range(s - 1):
            x = x * x % n
            if x == n - 1: break
        else: return False
    return True

def gen_prime(rng, bits, lo_frac=0.95, ok=lambda p: True):
    """prime p with bits(p) == bits, p >= lo_frac * 2^bits, ok(p) true."""
    lo = int(lo_frac * (1 << 64)) << (bits - 64)
    hi = (1 << bits) - 1
    while True:
        c = rng.randrange(lo, hi) | 1
        while c <= hi:
            if all(c % p for p in SMALL) and ok(c) and is_prime(c, rng): return c
            c += 2
        # ran off the end: restart

def inv(a, m): return pow(a, -1, m)

def lcm(a, b): return a * b // math.gcd(a, b)

def key(primes, e, d_mod="lambda"):
    primes = sorted(primes, reverse=True)
    n = math.prod(primes)
    lam = 1
    for p in primes: lam = lcm(lam, p - 1)
    phi = math.prod(p - 1 for p in primes)
    d = inv(e, lam if d_mod == "lambda" else phi)
    out = {"n": n, "e": e, "d": d, "primes": primes,
           "dp": d % (primes[0] - 1), "dq": d % (primes[1] - 1), "qi": inv(primes[1], primes[0]), "oth": []}
    prod = primes[0] * primes[1]
    for r in primes[2:]:
        out["oth"].append({"r": r, "d": d % (r - 1), "t": inv(prod % r, r)})
        prod *= r
    return out

def build(name):
    rng = random.Random(SEEDS[name])
    if name == "small512":
        e = 65537
        ps = [gen_prime(rng, 256, ok=lambda p: math.gcd(e, p - 1) == 1) for _ in range(2)]
        while len(set(ps)) < 2 or math.prod(ps).bit_length() != 512:
            ps = [gen_prime(rng, 256, ok=lambda p: math.gcd(e, p - 1) == 1) for _ in range(2)]
        return key(ps, e)
    if name == "e3_1024":
        ok = lambda p: (p - 1) % 3 != 0
        ps = [gen_prime(rng, 512, ok=ok) for _ in range(2)]
        return key(ps, 3)
    if name == "unbal":
        e = 65537
        ok = lambda p: math.gcd(e, p - 1) == 1
        ps = [gen_prime(rng, 768, 0.95, ok), gen_prime(rng, 1280, 0.95, ok)]
        assert math.prod(ps).bit_length() == 2048
        return key(ps, e)
    if name == "multi3":
        e = 65537
        ok = lambda p: math.gcd(e, p - 1) == 1
        ps = [gen_prime(rng, b, 0.95, ok) for b in (683, 683, 682)]
        assert math.prod(ps).bit_length() == 2048 and len(set(ps)) == 3
        return key(ps, e)
    if name == "multi4":
        e = 65537
        ok = lambda p: math.gcd(e, p - 1) == 1
        ps = [gen_prime(rng, 512, 0.95, ok) for _ in range(4)]
        assert math.prod(ps).bit_length() == 2048 and len(set(ps)) == 4
        return key(ps, e)
    if name in ("rec_c1", "rec_c2"):
        e = 65537 if name == "rec_c1" else (1 << 33) - 1
        ok = lambda p: math.gcd(e, p - 1) == 1
        a, b = (900, 1148) if name == "rec_c1" else (850, 1198)
        ps = [gen_prime(rng, a, 0.95, ok), gen_prime(rng, b, 0.95, ok)]
        assert math.prod(ps).bit_length() == 2048
        return key(ps, e, d_mod="phi")
    if name == "k0":
        # e = 65537, d = e^-1 mod 2^W, which is just under 2^W (the alternating
        # series 1 - 2^16 + 2^32 - ...), so n must be above it: both primes come
        # from the top 2^-18 of the 1024-bit range.
        e, W = 65537, 2048
        ps = [gen_prime(rng, 1024, 1 - 2.0 ** -18) for _ in range(2)]
        n = math.prod(ps)
        d = inv(e, 1 << W)
        assert n.bit_length() == W and d < n and n % 2 == 1 and ps[0] != ps[1]
        return {"n": n, "e": e, "d": d, "primes": sorted(ps, reverse=True)}
    if name == "wide_b":
        ok = lambda p: p % 3 == 2
        ps = [gen_prime(rng, 1024, 0.95, ok) for _ in range(2)]
        n = math.prod(ps); assert n.bit_length() == 2048
        phi = math.prod(p - 1 for p in ps)
        assert phi % 3 == 1
        d = (1 + 2 * phi) // 3
        assert (3 * d) % phi == 1 and d < n
        k = key(ps, 3)
        k["d"] = d
        k["dp"] = d % (k["primes"][0] - 1); k["dq"] = d % (k["primes"][1] - 1)
        return k
    if name == "kpow2":
        ps = [gen_prime(rng, 1024, 0.9) for _ in range(2)]
        n = math.prod(ps); W = 2048
        assert n.bit_length() == W and n >= 3 * (1 << (W - 2))
        d = ((1 << (W + 1)) + 1) // 3
        assert d < n and 3 * d - 1 == 1 << (W + 1)
        return {"n": n, "e": 3, "d": d, "primes": sorted(ps, reverse=True)}
    if name == "short_d":
        e = 65537
        # p = 2*g*a + 1, q = 2*g*b + 1, g a 100-bit odd prime: lambda(n) < 2^(1024-64)
        g = gen_prime(rng, 100, 0.9)
        while True:
            def mk():
                while True:
                    a = rng.getrandbits(411) | (3 << 409)
                    p = 2 * g * a + 1
                    if p.bit_length() == 512 and math.gcd(e, p - 1) == 1 and is_prime(p, rng): return p
            ps = [mk(), mk()]
            n = math.prod(ps)
            if ps[0] != ps[1] and n.bit_length() == 1024:
                k = key(ps, e)
                if k["d"].bit_length() <= 1024 - 64 - 1: return k
    if name == "big12288":
        e = 65537
        ok = lambda p: math.gcd(e, p - 1) == 1
        ps = [gen_prime(rng, 6144, 0.95, ok) for _ in range(2)]
        assert math.prod(ps).bit_length() == 12288
        return key(ps, e)
    if name.startswith("primes_u"):
        # The prime-count cap fixtures: u distinct 64-bit primes, each = 3 (mod 4)
        # and prime to e, so n is exactly 64u bits (u = 8 is 512 bits, enough to
        # sign with SHA-256; 576 / 2048 for u = 9 / 32).
        e = 65537
        u = int(name[len("primes_u"):])
        ok = lambda p: p % 4 == 3 and math.gcd(e, p - 1) == 1
        ps = set()
        while len(ps) < u:
            ps.add(gen_prime(rng, 64, 0.95, ok))
        return key(list(ps), e)
    raise SystemExit("unknown fixture " + name)

def hexify(v):
    """Minimal big-endian hex, padded to an even digit count."""
    h = "%x" % v
    return h if len(h) % 2 == 0 else "0" + h


def lit(h):
    """A Rust string literal; long values split into 96-digit `concat!` pieces."""
    if len(h) <= 96:
        return '"%s"' % h
    chunks = [h[i:i + 96] for i in range(0, len(h), 96)]
    return "concat!(\n" + "".join('        "%s",\n' % c for c in chunks) + "    )"


def render(const, k):
    out = ["#[rustfmt::skip]\n", "pub(super) const %s: Fx = Fx {\n" % const]
    out.append("    n: %s,\n    e: \"%s\",\n    d: %s,\n"
               % (lit(hexify(k["n"])), hexify(k["e"]), lit(hexify(k["d"]))))
    out.append("    primes: &[%s],\n" % ", ".join(lit(hexify(p)) for p in k["primes"]))
    if "dp" in k:
        out.append("    dp: %s,\n    dq: %s,\n    qi: %s,\n"
                   % (lit(hexify(k["dp"])), lit(hexify(k["dq"])), lit(hexify(k["qi"]))))
    else:
        out.append('    dp: "",\n    dq: "",\n    qi: "",\n')
    oth = k.get("oth", [])
    out.append("    oth: &[%s],\n" % ", ".join(
        "(%s, %s, %s)" % (lit(hexify(o["r"])), lit(hexify(o["d"])), lit(hexify(o["t"])))
        for o in oth))
    out.append("};\n")
    return "".join(out)


def build_mf():
    """The M-f inputs (plan section 6, PM 1700 (1)), written by `--mf OUT.json`.

    `jwk8192`: eight distinct 1024-bit primes, each = 3 (mod 4) and prime to e,
    n exactly 8192 bits, d = e^-1 mod lambda(n); only n, e, d are used (CRT-less
    JWK).  `pkcs8_16384`: eight 2048-bit primes, n exactly 16384 bits, the full
    key (CRT members and `oth`).  Seeds 8192 / 16384.
    """
    e = 65537
    ok = lambda p: p % 4 == 3 and math.gcd(e, p - 1) == 1
    out = {}
    for name, bits, seed in (("jwk8192", 1024, 8192), ("pkcs8_16384", 2048, 16384)):
        rng = random.Random(seed)
        ps = set()
        while len(ps) < 8:
            ps.add(gen_prime(rng, bits, 0.95, ok))
        k = key(list(ps), e)
        assert len(k["primes"]) == 8 and k["n"].bit_length() == 8 * bits
        assert all(p.bit_length() == bits for p in k["primes"])
        assert all(k["d"] * e % (p - 1) == 1 for p in k["primes"])
        out[name] = {
            "n": hexify(k["n"]), "e": hexify(e), "d": hexify(k["d"]),
            "primes": [hexify(p) for p in k["primes"]],
            "dp": hexify(k["dp"]), "dq": hexify(k["dq"]), "qi": hexify(k["qi"]),
            "oth": [[hexify(o["r"]), hexify(o["d"]), hexify(o["t"])] for o in k["oth"]],
        }
    return out


def main(argv):
    if len(argv) == 3 and argv[1] == "--mf":
        import json
        Path(argv[2]).write_text(json.dumps(build_mf()), encoding="utf-8")
        return 0
    check = argv[1:] == ["--check"]
    if argv[1:] and not check:
        raise SystemExit("usage: gen_fixtures.py [--check | --mf OUT.json]")
    target = Path(__file__).resolve().parent / "fixtures.rs"
    text = target.read_text(encoding="utf-8", newline="")
    marker = "\n#[rustfmt::skip]\n"
    cut = text.index(marker) + 1
    body = "\n".join(render(const, build(name)) for const, name, _ in FIXTURES)
    new = text[:cut] + body
    if check:
        if new != text:
            sys.stderr.write("%s differs from the generator's output\n" % target)
            return 1
        return 0
    target.write_text(new, encoding="utf-8", newline="")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
