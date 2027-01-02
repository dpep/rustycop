#--- {"source": "{\n  a: 1\n} if b\n[\n  1\n] unless b\na {\n  b\n} if c\na do b\nend if c\na(\n  1) if b\na.\n  b { c } if d\n  é = [\n    1,\n\n 2\n   ] if b\na if b &&\n  c\na\\\n  b if c\n"}
#--- {"source": "a(<<~A) if b(<<~B)\n  a\nA\n  b\nB\n  x([<<~A,\n  a\n  A\n    1]) if b\n  x([<<-A,\n  a\n  A\n    1]) if b\n  [\"a\n  b\", 1,\n    2] if c\n  [<<A, 1,\n  a\nA\n    2, <<A] if <<B\na\nA\nb\nB\n  [\n    'a\nb', `a\n  b`\n  ] unless %w[a\n  b]\n"}
#--- {"source": "[\n  (a\n   b)\n] if d\n[\n  (a(\n   1) if c)\n] if e\n"}
#--- {"source": "x = [\n  1\n] if a\n  y = ([\n    1\n  ] if a)\nbegin\n  a\nend if b\n(a\n b) if c\n(\n) if a\n"}
#--- {"source": "  [\r\n    1\r\n  ] if a\r\n"}
#--- {"source": "\t[\n\t\t1\n\t] if a\n"}
#--- {"source": "  [\n    1\n  ] if a\n", "others": {"Layout/IndentationWidth": {"Width": 4}}}
