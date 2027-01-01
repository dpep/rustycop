#--- {"source": "if é = 1\nend\nb if (c = 1)\nd while e.f = 1 and g[0] = 2\nuntil (@h = 1; i)\nend\n(j = 1) ? k : l\n(m, n = o) if (p, q = r)\nb = 1 unless A::B = 2\n"}
#--- {"source": "if a { b = 1 } || c { d = _1 } || ->(e) { f = 1 } || defined?(g = 1)\nend\nif a&.b = 1\nend\nif a&.b(c = 1)\nend\nif a(b = 1)\nend\nif a.b(c = 1)\nend\nif a == (b = 1) || !(c = 1) || (d = 1).e\nend\n"}
#--- {"source": "begin a end while b = 1\nif ()\nend\nif a += 1\nelsif b ||= 2\nelsif c = 3\nend\nif (a = 1; b = 2)\nend\nif a in {b:} and c = 1\nend\nif [a = 1, b = 2]\nend\nif \"#{a = 1}\"\nend\n"}
#--- {"config": {"AllowSafeAssignment": false}, "source": "if (é = 1)\r\nend\r\nif (a.b = 1) || (c[1] = 2) || ((d = 1))\r\nend\r\n"}
