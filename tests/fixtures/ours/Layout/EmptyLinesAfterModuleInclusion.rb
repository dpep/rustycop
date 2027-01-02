#--- {"source": "include A"}
#--- {"source": "include A\n"}
#--- {"source": "include A\nb"}
#--- {"source": "class A\n  include B\n  c\nend"}
#--- {"source": "class A\n  include B # d\n  c\nend"}
#--- {"source": "class A\n  include B\n  extend C\n  prepend D\n  c\nend"}
#--- {"source": "class A\n  include B\n  include C if d\n  e\nend"}
#--- {"source": "class A\n  include B if d\n  e\nend"}
#--- {"source": "class A\n  include B\n  e if d\nend"}
#--- {"source": "class A\n  include B\n  e while d\nend"}
#--- {"source": "class A\n  include B\n  (include C) until d\nend"}
#--- {"source": "class A\n  include B\n  # c\n  d\nend"}
#--- {"source": "class A\n  include B\n  # rubocop:enable all\n  d\nend"}
#--- {"source": "class A\n  include B\n  # rubocop:enable all\n\n  d\nend"}
#--- {"source": "class A\n  include B\n  # rubocop:disable all\n  d\nend"}
#--- {"source": "class A\n  include B; c\n  d\nend"}
#--- {"source": "class A\n  include B, <<~C\n  C\n  d\nend"}
#--- {"source": "class A\n  include(B, <<~C).e\n  C\n  d\nend"}
#--- {"source": "class A\n  include B,\n    C\n  d\nend"}
#--- {"source": "a do\n  include B\n  c\nend"}
#--- {"source": "def a\n  include B\n  c\nend"}
#--- {"source": "begin\n  include B\n  c\nend"}
#--- {"source": "include(B)\n  .c"}
#--- {"source": "a&.b include(C),\n  d"}
#--- {"source": "a and include(B)\nc"}
#--- {"source": "x = include B\nc"}
#--- {"source": "include\nb"}
#--- {"source": "a.include B\nc"}
#--- {"source": "include B\n\f\nc"}
#--- {"source": "class A\n  include B\nend"}
#--- {"source": "case a\nwhen b\n  include C\n  d\nend"}
#--- {"source": "begin\n  include B\nrescue\nend"}
#--- {"source": "include B\n__END__\nc"}
#--- {"source": "x(include(B),\n  c)"}
#--- {"source": "super(include(B),\n  c)"}
#--- {"source": "{a: include(B),\n  c: 1}"}
#--- {"source": "include B\nself&.include C\nd"}
#--- {"source": "include B do\nend\nc"}
#--- {"source": "include B\ninclude C do\nend\nd"}
#--- {"source": "include B\n  x\ny"}
