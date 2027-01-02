#--- {"source": "!a ? b : c"}
#--- {"source": "(!a) ? b : c"}
#--- {"source": "((!a)) ? b : c"}
#--- {"source": "not(a) ? b : c"}
#--- {"source": "!!a ? b : c"}
#--- {"source": "!(!a) ? b : c"}
#--- {"source": "a != d ? b : c"}
#--- {"source": "a !~ d ? b : c"}
#--- {"source": "a.!=(d) ? b : c"}
#--- {"source": "a.!=(d, e) ? b : c"}
#--- {"source": "a.! ? b : c"}
#--- {"source": "a&.! ? b : c"}
#--- {"source": "a&.!=(d) ? b : c"}
#--- {"source": "(a; !b) ? b : c"}
#--- {"source": "() ? b : c"}
#--- {"source": "!a && d ? b : c"}
#--- {"source": "a == d ? b : c"}
#--- {"source": "!a.d(e) ? b : c"}
#--- {"source": "a != d.e ? b : c"}
#--- {"source": "(!(a && d)) ? b : c"}
#--- {"source": "if !a\n  b\nelse\n  c\nend"}
#--- {"source": "if !a\n  b\nend"}
#--- {"source": "if !a\nelse\n  c\nend"}
#--- {"source": "if !a\n  b\nelse\nend"}
#--- {"source": "if !a then b else c end"}
#--- {"source": "if !a then else c end"}
#--- {"source": "if !a\nelse c\nend"}
#--- {"source": "if !a; else; c; end"}
#--- {"source": "if !a\n  # d\nelse # e\n  c\nend"}
#--- {"source": "unless !a\n  b\nelse\n  c\nend"}
#--- {"source": "unless a != b\nelse\n  c\nend"}
#--- {"source": "if !a\n  b\nelsif c\n  d\nelse\n  e\nend"}
#--- {"source": "if a\n  b\nelsif !c\n  d\nelse\n  e\nend"}
#--- {"source": "if a\n  b\nelse\n  if !c\n    d\n  else\n    e\n  end\nend"}
#--- {"source": "if !a\n  if !b\n    c\n  else\n    d\n  end\nelse\n  e\nend"}
#--- {"source": "if !a\n  b\nelse\n  !c ? d : e\nend"}
#--- {"source": "if !a # b\n  c\nelse\n  d\nend"}
#--- {"source": "if begin; !a; end\n  b\nelse\n  c\nend"}
#--- {"source": "if not a\n  b\nelse\n  c\nend"}
#--- {"source": "if (!a) then b\nelse c end"}
#--- {"source": "if !a\n  b; else c end"}
#--- {"source": "if !a\n  b\nelse   c\nend"}
#--- {"source": "a ? (!b ? c : d) : e"}
#--- {"source": "if !a\n  <<~A\n    1\n  A\nelse\n  b\nend"}
#--- {"source": "if !\n  a\n  b\nelse\n  c\nend"}
#--- {"source": "!a ? !b ? c : d : e"}
#--- {"source": "if !a && b\n  c\nelse\n  d\nend"}
#--- {"source": "b if !a"}
#--- {"source": "a.!=() ? # rubocop:disable Style/NegatedIfElseCondition\nb: c\n"}
#--- {"source": "a != b ? # rubocop:disable Style/NegatedIfElseCondition\nb: c\n"}
