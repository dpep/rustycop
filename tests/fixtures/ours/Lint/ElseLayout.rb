#--- {"source": "if a\n  b\nelse c\nend\nif a\n  b\nelsif c\n  d\nelse e\n  f\nend\nunless a\n  b\nelse é; g\nend\nif a then b else c end\nif a then b\nelse c end\nif a then b\nelse c\n  d\nend\n"}
#--- {"source": "  x = if a\n    b\n  else (c)\n  end\nif a\n  b\nelse (c; d)\nend\nif a\n  b\nelse ()\nend\nif a\nelse if b\n  c\nelse d\nend end\na ? b :\n  c\nif a\n  b\nelse(c)\nend\nif a\n  b\nelse # c\n  d\nend\n"}
#--- {"source": "if a\n  b\nelse c\nend\n", "config": {"IndentationWidth": 3}}
