#--- {"source": "def é\n  return if a\n  é\n  raise 'é' unless b\n  # c\n  d\n  return if a\n  # rubocop:enable Layout/LineLength\n\n  d\n  return if a\n  # rubocop:disable Layout/LineLength\n  d\n  fail if a\n  # :nocov:\n  d\n  return if a; b\n  return if a\nend\n"}
#--- {"source": "a\nreturn b(<<A) if c\nd\nA\ne\nraise <<~A, b unless c\n  d\nA\n\ne\nreturn if b(<<A)\nA\ne\nputs(<<A) && return if c\nA\ne\nraise(a, b.c(<<A)) if d\nA\ne\nraise a.b(<<A, <<B) if d\nA\nB\ne\n"}
#--- {"source": "a\r\nif b\r\n  return\r\nend\r\nc\r\nif b\r\n  return c\r\nelse\r\n  d\r\nend\r\ne\r\nunless b\r\n  raise\r\nend # f\r\n# simplecov:disable\r\nc\r\na.b { return } if c\r\nd\r\nreturn if c\r\nif d\r\n  return [\r\n    1]\r\nend\r\n"}
#--- {"source": "begin\n  return if a\nrescue\n  return if b\n  c\nelse\n  fail if b\n  return d if e\n  f\nensure\n  g and return if h\n  i\nend\nb { return if it\n  c }\nreturn if a\n__END__\nb\n"}
#--- {"source": "return if a\n  \nb\nreturn a ? b : c if d\ne\nself.raise if a\nb\nreturn unless a\nwhile b\nend\nexit if a\nb\nabort('c') if a\nb\n"}
#--- {"why": "The comment is the last line.", "source": "a\nreturn if b\n# rubocop:enable Layout/LineLength\nc"}
