#--- {"source": "if a\n  b\n  c\nelse\n  b\n  d\nend\ne\n"}
#--- {"source": "if a\n  b; c\nelse\n  d; c\nend\n"}
#--- {"source": "def m\n  x = if a\n    b; 1\n  else\n    c; 1\n  end\nend\n"}
#--- {"source": "x = if a\n    b\n    1\n  elsif d\n    c\n    1\n  else\n    1\n  end\n"}
#--- {"source": "case a\nwhen 1 then b\nelse b\nend\ncase a\nin 1\n  b\n  c\nelse\n  c\nend\n"}
#--- {"source": "if x\n  x = 1\n  a\nelse\n  x = 1\n  b\nend\nif x.y\n  x = 1\n  a\nelse\n  x = 1\n  b\nend\nz\n"}
#--- {"source": "if x == y\n  x.y = 1\n  a\nelse\n  x.y = 1\n  b\nend\nz\n"}
#--- {"source": "if a\n  ()\nelse\n  ()\nend\nif a\n  b\nelse\nend\n"}
#--- {"source": "a ? b : b\nfoo(if a\n  b\nelse\n  b\nend)\nif a then b else b end\n"}
#--- {"source": "if a\n  b # c\nelse\n  b\nend\nunless a\n  b\n  c\nelse\n  b # rubocop:disable Style/IdenticalConditionalBranches\n  d\nend\ne\n"}
#--- {"source": "if a\n  b\nelse\n  if c\n    b\n  else\n    b\n  end\nend\n"}
#--- {"source": "def m = if a\n  b\nelse\n  b\nend\nbegin\n  if a\n    é; b ; \n  else\n    c ;b\n  end\nend\n"}
