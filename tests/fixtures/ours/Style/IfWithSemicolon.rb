#--- {"source": "if a; b end\nif a; b else c end\nunless a; b else c end\nif a; b elsif c; d else e end\nif a; b elsif c; d end\nif a; b; c end\nif a; else c end\nif a; end\nif a then b end\n"}
#--- {"source": "if a; b else if c then d end end\nif a; b = 1, 2 else c end\nif a; b, c = 1 else c end\nif a; b { } else c end\nif a; b do end end\nif a = 1; b 1 else c.d 1, 2 end\nif a && b; c || d else e ? 1 : 2 end\nif not a; !b 1 else !b end\n"}
#--- {"source": "def z\n  while z do\nif a; b = c 1 else d = e rescue f end\nif a; b.c = d 1 else b[1] = 2 end\nif a; b[1] else b + 1 end\nif a; b.+ 1 else b < 1 end\nif a; yield 1 else super 1 end\nif a; defined? b else b = defined? c end\nif a; b ||= c 1 else d = yield 1 end\nif a; b = c 1 do end else d end\n  end\nend\n"}
#--- {"source": "x = if a; b else c end\n1 + if a; b else c end\n!if a; b else c end\nnot(if a; b else c end)\nif a; b else c end.foo\nfoo[if a; b else c end]\nfoo(if a; b else c end)\nif a; b else c end && d\n"}
#--- {"source": "def z\n  if a; return 1 else b end\n  if a; return else b end\n  if a; b if c; d end\nend\n"}
#--- {"source": "if a; if b; c end else d end\nif a; if b; c end; d end\n"}
