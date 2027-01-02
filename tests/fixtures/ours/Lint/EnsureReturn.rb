#--- {"source": "begin\n  return\nensure\n  return 1\n  a { return }\n  lambda { return }\n  ->(b) { return }\n  def a; return; end\n  def a\n  ensure\n    return 2\n  end\nend\n"}
#--- {"source": "a do\n  b\nensure\n  begin\n    c\n  ensure\n    return if d\n  end\nend\ndef a\nensure\n  return\nend\n"}
