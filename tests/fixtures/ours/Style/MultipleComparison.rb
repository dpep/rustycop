#--- {"source": "a = 1\na == 1 || a == 2\n1 == a || a == é\na == 1 || a == b || a == 2\na == 1 || a == 2 || a == b.c\na == b.c || a == 1 || a == 2\na == 1 || (a == 2 || a == 3)\na == 1 || b == 2\na == 1 or a == 2\n"}
#--- {"source": "a = b = 1\na == b || a == 1\na == b || a == 1 || a == 2\na == 1 || b == 2 || a == 3\na == 1 || a == 2 || b == 3\na == 1 || a != 2\na == 1 || a == 2 || c\n"}
#--- {"source": "a.b == 1 || a.b == 2\na.b == 1 || 2 == a.b\na == 1 || a == 2\na[1] == 'b' || a[1] == \"c\"\n@a == 1 || @a == 2\na.b == c || a.b == 1 || a.b == 2\na&.b == 1 || a&.b == 2\na.==(1) || a.==(2)\n"}
#--- {"source": "a = 1\na == b.c || a == 2\na.b == 1 || a.b == 2\na == 1 || a == b.c || a == d\n", "config": {"AllowMethodComparison": false}}
#--- {"source": "a = 1\na == 1 || a == 2\na == 1 || a == 2 || a == 3\n", "config": {"ComparisonsThreshold": 3}}
