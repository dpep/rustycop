#--- {"source": "def a?\n  nil\nend"}
#--- {"source": "def a?\n  return\nend"}
#--- {"source": "def a?\n  return nil\nend"}
#--- {"source": "def a?\n  return nil if b\n  c\nend"}
#--- {"source": "def a?\n  return if b\n  return\nend"}
#--- {"source": "def a?\n  return b\nend"}
#--- {"source": "def a?\n  return nil, nil\nend"}
#--- {"source": "def a?\n  (return nil)\nend"}
#--- {"source": "def a?\n  b && return\nend"}
#--- {"source": "def a?\n  b and return\nend"}
#--- {"source": "def a?\n  b or return nil\n  c\nend"}
#--- {"source": "def a?\n  b || (return)\n  c\nend"}
#--- {"source": "def a?\n  b ? return : c\n  d\nend"}
#--- {"source": "def a?\n  if b\n    nil\n  else\n    c\n  end\nend"}
#--- {"source": "def a?\n  nil if b\nend"}
#--- {"source": "def a?\n  c unless b\n  nil\nend"}
#--- {"source": "def a?\n  if b\n  elsif c\n    nil\n  else\n    d; nil\n  end\nend"}
#--- {"source": "def a?\n  unless b\n    nil\n  else\n    nil\n  end\nend"}
#--- {"source": "def a?\n  begin\n    nil\n  end\nend"}
#--- {"source": "def a?\n  b do\n    return\n  end\n  c\nend"}
#--- {"source": "def a?\n  case b\n  when c then nil\n  end\nend"}
#--- {"source": "def a?\n  (nil)\nend"}
#--- {"source": "def a?\n  (b; nil)\nend"}
#--- {"source": "def a?\n  nil\nrescue\n  nil\nend"}
#--- {"source": "def a?\n  b\n  (nil if c)\nend"}
#--- {"source": "def a?\n  return (nil)\nend"}
#--- {"source": "def a?\n  return()\n  b\nend"}
#--- {"source": "def a?\n  [b, (return if c)]\n  nil\nend"}
#--- {"source": "def a?\n  def b\n    return\n  end\nend"}
#--- {"source": "def a\n  nil\nend"}
#--- {"source": "def a?; end"}
#--- {"source": "def self.a?\n  nil\nend"}
#--- {"source": "def a? = nil"}
#--- {"source": "def a? = b ? nil : c"}
#--- {"source": "def é?\n  return\nend"}
#--- {"source": "def a?\n  nil\nend", "config": {"AllowedMethods": ["a?"], "AllowedPatterns": ["^ab"]}}
#--- {"source": "def ab?\n  nil\nend", "config": {"AllowedMethods": ["a?"], "AllowedPatterns": ["^ab"]}}
#--- {"source": "def b?\n  nil\nend", "config": {"AllowedMethods": ["a?"], "AllowedPatterns": ["^ab"]}}
