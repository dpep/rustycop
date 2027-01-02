#--- {"source": "a == b ? true : false"}
#--- {"source": "a.b? ? true : false"}
#--- {"source": "a&.b? ? true : false"}
#--- {"source": "a ? true : false"}
#--- {"source": "!a ? true : false"}
#--- {"source": "!!a ? true : false"}
#--- {"source": "not(not a) ? true : false"}
#--- {"source": "a == b || c ? true : false"}
#--- {"source": "a == b || c.d? ? true : false"}
#--- {"source": "a && b.c? ? true : false"}
#--- {"source": "a.b? && c ? true : false"}
#--- {"source": "(a == b) ? true : false"}
#--- {"source": "(a; b.c?) ? true : false"}
#--- {"source": "() ? true : false"}
#--- {"source": "a.nonzero? ? true : false"}
#--- {"source": "a.infinite? ? true : false"}
#--- {"source": "a != b ? true : false"}
#--- {"source": "a <=> b ? true : false"}
#--- {"source": "a =~ b ? true : false"}
#--- {"source": "b? ? true : false"}
#--- {"source": "a.b?(c) ? true : false"}
#--- {"source": "a.b? { } ? true : false"}
#--- {"source": "begin; a.b?; end ? true : false"}
#--- {"source": "(a.b? or c.d?) ? true : false"}
#--- {"source": "defined?(a) ? true : false"}
#--- {"source": "a == b && c.d? ? true : false"}
#--- {"source": "a == b ? false : true"}
#--- {"source": "a.b? ? false : true"}
#--- {"source": "!!a ? false : true"}
#--- {"source": "(a == b) ? false : true"}
#--- {"source": "a.b? && c.d? ? false : true"}
#--- {"source": "a == b || c.d? ? false : true"}
#--- {"source": "(a.b? and c.d?) ? false : true"}
#--- {"source": "if a == b\n  true\nelse\n  false\nend"}
#--- {"source": "if a == b\n  false\nelse\n  true\nend"}
#--- {"source": "unless a == b\n  true\nelse\n  false\nend"}
#--- {"source": "unless a == b\n  false\nelse\n  true\nend"}
#--- {"source": "if a\n  b\nelsif c.d?\n  true\nelse\n  false\nend"}
#--- {"source": "if a\n    b\nelsif c == d\n    false\nelse\n    true\nend"}
#--- {"source": "if a\n  b\nelsif c\n  d\nelsif e.f?\n  true\nelse\n  false\nend"}
#--- {"source": "if a.b?\n  true\nend"}
#--- {"source": "if a.b?\n  true\nelse\n  true\nend"}
#--- {"source": "if a.b?\n  (true)\nelse\n  false\nend"}
#--- {"source": "if a\nelse\n  b.c? ? true : false\nend"}
#--- {"source": "if a\n  c\nelse\n  if b == c then true else false end\nend"}
#--- {"source": "true if a.b?"}
#--- {"source": "if a\n  b\nelsif c.d? then true\nelse false end"}
#--- {"source": "if a == b && c == <<~D\n  D\nD\n  true\nelse\n  false\nend"}
