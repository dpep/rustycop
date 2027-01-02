#--- {"source": "if a\nend\nif a then end\nunless a\nelse\n  b\nend\nif a\nelsif b\nelse\n  c\nend\nif a\n  b\nelsif c\nend\n"}
#--- {"source": "if a\n  # b\nend\nif a\n  # rubocop:disable Lint/Void\nend\nif a\n  b\nelsif c\n  # d\nelse\n  e\nend\n"}
#--- {"source": "if a\nelse b\nend\nif (a &&\n   é)\nelse\n  b\nend\nif a\nelse\n  if b\n    c\n  end\nend\nx = (if a\nend)\n"}
#--- {"source": "if a\nelse # b\n  c\nend\nfoo(if a\nend)\nif a then\nelse b end\nif a; else b; end\n"}
#--- {"source": "if a\n  # b\nend\nunless a # c\nend\n", "config": {"AllowComments": false}}
#--- {"source": "if a\\\n;else end\nif a\\\n  \\\n ; end\nif a\n\\\n;else end\n"}
#--- {"source": "if a\\\n;else end\nif a\n;else end\n", "ruby": "3.3"}
