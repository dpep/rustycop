#--- {"source": "a(**b.merge(c))\na(**b.merge(c, d))\na(**b.merge(c: 1))\na(**b.merge({ c: 1, **d }))\na(1, **b.merge(c), d: 1)\na(d: 1, **b.merge(c))\na(**b.merge)\na(**b&.merge(c))\na&.b(**c.merge(d))\na(**b.merge(c, &d))\na(**b.merge(c) { })\na.b **c.merge(d)\na({**b.merge(c)})\n[**b.merge(c)]\na(**b.merge(*c))\n"}
#--- {"source": "a(**b.merge(c), **d.merge(e))\na({**x}, **b.merge(c))\n({**x}).y(**b.merge(c))\nsuper(**b.merge(c))\n"}
#--- {"source": "a(**b.merge(\n  c: 1, # d\n  e: 2\n))\n"}
#--- {"source": "a(**b.merge({}))\na(**b.c.merge(d).merge(e))\n"}
