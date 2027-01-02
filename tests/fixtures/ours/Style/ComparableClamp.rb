#--- {"source": "if x < l\n  l\nelsif x > h\n  h\nelse\n  x\nend"}
#--- {"source": "if l > x\n  l\nelsif h < x\n  h\nelse\n  x\nend"}
#--- {"source": "if x > h\n  h\nelsif x < l\n  l\nelse\n  x\nend"}
#--- {"source": "if h < x\n  h\nelsif l > x\n  l\nelse\n  x\nend"}
#--- {"source": "if x <= l\n  l\nelsif x > h\n  h\nelse\n  x\nend"}
#--- {"source": "if x < l\n  l\nelsif x < h\n  h\nelse\n  x\nend"}
#--- {"source": "if x < l\n  l\nelsif x > h\n  h\nelse\n  y\nend"}
#--- {"source": "if x < l\n  h\nelsif x > h\n  l\nelse\n  x\nend"}
#--- {"source": "if x < l\n  x\nelsif x > h\n  h\nelse\n  x\nend"}
#--- {"source": "if x < l\n  (l)\nelsif x > h\n  h\nelse\n  x\nend"}
#--- {"source": "if (x) < l\n  l\nelsif (x) > h\n  h\nelse\n  (x)\nend"}
#--- {"source": "if a.b < 1\n  1\nelsif a.b > 2\n  2\nelse\n  a.b\nend"}
#--- {"source": "if x < 'l'\n  \"l\"\nelsif x > h\n  h\nelse\n  x\nend"}
#--- {"source": "if x < 1\n  1\nelsif x > 10\n  0xa\nelse\n  x\nend"}
#--- {"source": "if x < l\n  l\nelsif x > h\n  h\nelse\n  x\n  y\nend"}
#--- {"source": "if x.<(l)\n  l\nelsif x > h\n  h\nelse\n  x\nend"}
#--- {"source": "if x&.<(l)\n  l\nelsif x > h\n  h\nelse\n  x\nend"}
#--- {"source": "if x < l\n  l\nelsif l < x\n  l\nelse\n  x\nend"}
#--- {"source": "if x + 1 < l\n  l\nelsif x + 1 > h\n  h\nelse\n  x + 1\nend"}
#--- {"source": "if x[1] < l\n  l\nelsif x[1] > h\n  h\nelse\n  x[1]\nend"}
#--- {"source": "if -x < l\n  l\nelsif -x > h\n  h\nelse\n  -x\nend"}
#--- {"source": "if 'x' < l\n  l\nelsif \"x\" > h\n  h\nelse\n  'x'\nend"}
#--- {"source": "if 'x' < l\n  l\nelsif 'x' > h\n  h\nelse\n  \"x\"\nend"}
#--- {"source": "if 'x' > l\n  l\nelsif 'x' < h\n  h\nelse\n  \"x\"\nend"}
#--- {"source": "x < l ? l : (x > h ? h : x)"}
#--- {"source": "if x < l\n  l\nelsif x > h\n  h\nend"}
#--- {"source": "if a\n  b\nelsif x < l\n  l\nelsif x > h\n  h\nelse\n  x\nend"}
#--- {"source": "if x < l then l elsif x > h then h else x end"}
#--- {"source": "[[x, l].max, h].min"}
#--- {"source": "[h, [x, l].max].min"}
#--- {"source": "[[x, h].min, l].max"}
#--- {"source": "[l, [x, h].min].max"}
#--- {"source": "[[x, l].min, h].min"}
#--- {"source": "[[x, l, 1].max, h].min"}
#--- {"source": "[[x, l].max, h, 1].min"}
#--- {"source": "[[x, l].max, h].min(1)"}
#--- {"source": "[[x, l].max(1), h].min"}
#--- {"source": "[[x, l]&.max, h].min"}
#--- {"source": "[[x, l].max, h]&.min"}
#--- {"source": "[x, l].max"}
#--- {"source": "[[a, b].max, [c, d].max].min"}
#--- {"source": "[*a, [b, c].max].min"}
#--- {"source": "%w[a b].min"}
#--- {"source": "[[[a, b].max, c].min, d].max"}
#--- {"source": "min"}
#--- {"source": "a.min"}
