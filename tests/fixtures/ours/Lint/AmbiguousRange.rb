#--- {"source": "a + 1..b\na..b * 2\na.b..c\n-a..-1\n1.b..2\n'a'.b..[1].b\na[1]..b.c[1]\n!a..b\na && b..c\n@a..$b\n@@a..A::B\nself..nil\n$1..$~\n(a + 1)..2\na...b + 1\n"}
#--- {"source": "1/3r..2/3r\na/3r..2\n1..a&.b\n..a + 1\n(a.b..)\na.+(1)..2\n(->{}..a { })\ndef a = (yield..super)\n1..defined?(a)\n\"a\"..:b\na = 1..b\n"}
#--- {"source": "a.b..c\na..b.c\na..b(1)\na&.b..c\nA.b..-a\na[1]..2\n", "config": {"RequireParenthesesForMethodChains": true}}
