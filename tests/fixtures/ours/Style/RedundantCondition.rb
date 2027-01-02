#--- {"source": "if a\n  a\nelse\n  b\nend\na ? a : b\na ? a : 1..2\nif a\n  a\nend\n"}
#--- {"source": "if a.b?\n  true\nelse\n  c\nend\nif a.b? c, d\n  true\nelse\n  e f\nend\na.nil? ? true : a\na.b? ? true : true\n"}
#--- {"source": "if a\n  x = a\nelse\n  x = (b rescue c)\nend\nif a\n  X::Y = a\nelse\n  Z::Y = b\nend\n"}
#--- {"source": "if a\n  b.c(a)\nelse\n  b.c(d: 1)\nend\nif a\n  b << a\nelse\n  b << c\nend\nif a\n  b a\nelse\n  b(*c)\nend\na ? b(a) : b(c)\n"}
#--- {"source": "if a\n  a\nelse\n  (b;\n   c)\nend\nif a\n  a\nelse\n  b do\n  end\nend\nif a\n  a\nelse\n  nil\nend\n"}
#--- {"source": "if a # b\n  a\nelse\n  b\nend\nif a\n  a # b\nelse\n  c\nend\n"}
#--- {"source": "x.y(if a\n  a\nelse\n  b\nend)\nx = if a\n  a\nelse\n  not b\nend\nunless a\n  a\nelse\n  b\nend\n"}
#--- {"source": "if a\n  a\nelse\n  b.c d, e\nend\nif a\n  a\nelse\n  b.c = d\nend\nif a\n  a\nelse\n  b[c] = d\nend\n"}
#--- {"source": "if a\n  if b\n    b\n  else\n    c\n  end\nelsif d\n  d\nelse\n  e\nend\n"}
#--- {"source": "def m\n  if a\n    a\n  else\n    return b\n  end\n  if a\n    a\n  else\n    yield b\n  end\n  if a\n    a\n  else\n    b and c\n  end\nend\n"}
