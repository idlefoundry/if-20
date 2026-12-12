"""The same meshes used for the stationary plate, centered on independent pivots."""

def make_cells(spec, i):
    W = spec['width']
    import parts as P
    P.parts = []
    sprites = {}

    def batch(name, n, make):
        sprites[name] = [len(cells), n]
        for k in range(n):
            j = len(P.parts)
            make(k)
            cells.append(P.parts[j:])
    cells = []
    for r, m, sel in spec['motion'].values():
        name = m + ('-det' if sel else '')
        if name in sprites:
            continue

        def knob(k):
            n = len(P.parts)
            P.dial(0, 0, 64 * W / 3840, -57 + k * 38 if sel else -150 + 6.25 * k, m, sel)
            del P.parts[n:n + 3]
        batch(name, 4 if sel else 49, knob)

    def switch(k):
        u = W / 1360
        if i in (5, 6, 7):
            n = len(P.parts)
            P.toggle(0, 0, u * (1.48 if i == 5 else 1), i == 7)
            if k == 0:
                for j in range(n, len(P.parts)):
                    a, b, x, y, z, args, t, f, g = P.parts[j]
                    if a == 'rod':
                        args = (args[0], -args[1], *args[2:])
                    P.parts[j] = (a, b, x, -y, z, args, -t, f, g)
        else:
            P.slide(0, 0, 34 * u, 17 * u, 0.9 if k else 0.1, True)
    batch('switch', 2, switch)
    if i == 8:
        batch('horizontal', 2, lambda k: P.slide(0, 0, 34 * P.unit, 17 * P.unit, 0.9 if k else 0.1))

    def trigger(k):
        u = P.unit
        P.cyl(0, 0, 2, 12 * u, 3, P.X)
        P.cyl(0, 0, 7 - 4 * k, 9.5 * u, 6, 'ruby' if k else P.R, b=2 * u)
    batch('trigger', 2, trigger)
    if i == 4:
        for n in (24, 14):
            batch('gear' + str(n), 1, lambda k: P.gear(0, 0, 20, 7, n, P.G if n == 24 else 'bronze'))
        for m in ['satin', 'azure', 'jade', 'red']:

            def ball(k):
                P.bead(0, 0, 23, 10, m)
                if m == 'satin':
                    P.ring(0, 0, 24, 16, 12.4, 1.5, P.G)
            batch(m + '-orb', 1, ball)
    return (sprites, cells)
