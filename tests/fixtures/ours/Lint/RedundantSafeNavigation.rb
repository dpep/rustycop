#--- {"source": "Foo&.a\nFOO&.a\nF1_O&.a\nself&.a\n1&.a\n[1]&.a\nnil&.a\n'a'&.a\na.to_s&.b\na.to_a { }&.b\na&.to_s&.b\na&.b\nÉÉ&.a\nÉa&.a\n"}
#--- {"source": "if a&.is_a?(B)\nend\na&.respond_to?(:b) && c\na&.respond_to?(:to_s) && c\na.to_s&.respond_to?(:to_s)\n!a&.kind_of?(B)\na&.is_a?(B)\nfoo(a&.is_a?(B))\na&.eql?(1) ? 1 : 2\nx while a&.equal?(1)\ncase a&.is_a?(B)\nwhen 1 then 2\nend\nif b\n  a&.is_a?(B)\nend\nFoo&.respond_to?(:to_s)\na&.respond_to?(:b, 1) || c\n"}
#--- {"source": "a&.to_h || {}\na&.to_h { |x| x } || {}\na&.to_h { _1 } || {}\na&.to_a || []\na&.to_i || 0\na&.to_f || 0.0\na&.to_s || ''\na&.to_s || \"\"\na&.to_s || 'a'\na&.to_i || 1\na&.to_a || {}\na.to_a || []\na&.to_a { } || []\na&.b.to_s or ''\na&.to_s ||\n  ''\n"}
#--- {"source": "a.foo\na&.bar\n", "config": {"InferNonNilReceiver": true}}
#--- {"source": "a.nil?\na&.bar\na.present?\na&.baz\n", "config": {"InferNonNilReceiver": true}}
#--- {"source": "if a\n  a&.b\nend\nunless a\n  a&.b\nend\nif a&.b&.c\n  a&.d\nelse\n  a&.e\nend\nif x\nelsif a\n  a&.b\nelse\n  a&.c\nend\n", "config": {"InferNonNilReceiver": true}}
#--- {"source": "a = b.c\nb&.d\nfoo(b.e)\nb&.f\n[b.g, b&.h]\n{ i: c.j, k: c&.l }\n", "config": {"InferNonNilReceiver": true}}
#--- {"source": "a.foo\n[1].each { |a| a&.b }\n[1].each { |b| a&.b }\nit.foo\n[1].each { it&.b }\ndef a(b)\n  b&.c\nend\n", "config": {"InferNonNilReceiver": true}}
#--- {"source": "case a.b\nwhen c.d then a&.e\nwhen f then c&.d\nend\nbegin\n  a.b\nrescue B\n  a&.c\nensure\n  a&.d\nend\nx && a.b && a&.c\ny.b || y&.c\n", "config": {"InferNonNilReceiver": true}}
#--- {"source": "def m(a)\n  a.foo if a\n  a&.bar\nend\n_1.foo\n[1].map { _1&.b }\n", "config": {"InferNonNilReceiver": true}}
#--- {"source": "a.foo\na&.bar\n", "config": {"InferNonNilReceiver": true, "AdditionalNilMethods": ["foo"]}}
