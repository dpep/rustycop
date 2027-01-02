#--- {"source": "if a then b else c end\nunless a then b else c end\nif a then b elsif c then d else e end\nif a then b end\nif a then else c end\nif a; b else c end\nif a then (b; c) else d end\nif a then b else c; d end\nif a then b else (c) end\n"}
#--- {"source": "def z\n  while z do\nif a then b 1 else c = 1 end\nif a || b then b.c 1 else c + 1 end\nif a then !b else not c end\nif a then yield 1 else super 1 end\nif a then yield(1) else super(1) end\nif a then defined? b else defined?(c) end\nif a then b ? 1 : 2 else a[1] end\nif a then b and c else a.b = 1 end\nif a then b rescue c else alias d e end\n  end\nend\n"}
#--- {"source": "x = if a then b else c end\n1 + if a then b else c end\nif a then b else c end.foo\nif a then b else c end || d\n!if a then b else c end\nif a then b else c end ? 1 : 2\nfoo(if a then b else c end)\n"}
#--- {"source": "if a then if b then c else d end else e end\n"}
#--- {"source": "def z\n  while z do if a then return 1 else break end; if a then next 1 else redo end end\nend\n"}
#--- {"source": "x = if a then b else c end\nif a then b elsif c then d else e end\n  unless a then else c end\n", "config": {"AlwaysCorrectToMultiline": true}}
#--- {"source": "if a then b else c end\n", "config": {"AlwaysCorrectToMultiline": true}, "others": {"Layout/IndentationWidth": {"Width": 4}}}
