#--- {"source": "a { it }", "ruby": "3.4"}
#--- {"source": "a {\n  it\n}", "ruby": "3.4"}
#--- {"source": "a do it.b end", "ruby": "3.4"}
#--- {"source": "a do\n  it.b\nend", "ruby": "3.4"}
#--- {"source": "a { _1.b }", "ruby": "3.4"}
#--- {"source": "a { _1 }", "ruby": "3.4"}
#--- {"source": "a { _1.b + _1 }", "ruby": "3.4"}
#--- {"source": "a { _1.b + _2 }", "ruby": "3.4"}
#--- {"source": "a { b.c(_1) { d } }", "ruby": "3.4"}
#--- {"source": "a { [_1, b { |c| c }] }", "ruby": "3.4"}
#--- {"source": "it = 1; a { _1.b }", "ruby": "3.4"}
#--- {"source": "a { _1.b }; it = 1", "ruby": "3.4"}
#--- {"source": "a { it = _1.b }", "ruby": "3.4"}
#--- {"source": "a { it = _1.b; c(_1) }", "ruby": "3.4"}
#--- {"source": "def b(it)\n  a { _1.c }\nend", "ruby": "3.4"}
#--- {"source": "def b\n  it = 1\nend\na { _1.c }", "ruby": "3.4"}
#--- {"source": "c { |it| a { _1.b } }", "ruby": "3.4"}
#--- {"source": "c { |(d, it)| a { _1.b } }", "ruby": "3.4"}
#--- {"source": "c { |d; it| a { _1.b } }", "ruby": "3.4"}
#--- {"source": "-> (it) { def b; a { _1.c }; end }", "ruby": "3.4"}
#--- {"source": "/(?<it>a)/ =~ b; c { _1.d }", "ruby": "3.4"}
#--- {"source": "/(?<a>a)/ =~ b; c { _1.d }", "ruby": "3.4"}
#--- {"source": "case a\nin it\n  c { _1.d }\nend", "ruby": "3.4"}
#--- {"source": "c { _1.d { |it| e } }", "ruby": "3.4"}
#--- {"source": "it += 1; a { _1.b }", "ruby": "3.4"}
#--- {"source": "it, b = 1; a { _1.b }", "ruby": "3.4"}
#--- {"source": "class A\n  it = 1\n  b { _1.c }\nend", "ruby": "3.4"}
#--- {"source": "class << self\n  it = 1\n  b { _1.c }\nend", "ruby": "3.4"}
#--- {"source": "it = 1\nmodule A\n  b { _1.c }\nend", "ruby": "3.4"}
#--- {"source": "for it in a\n  b { _1.c }\nend", "ruby": "3.4"}
#--- {"source": "a { \"#{_1}\" }", "ruby": "3.4"}
#--- {"source": "a { b(c: _1) }", "ruby": "3.4"}
#--- {"source": "a { |b| b.c }", "config": {"EnforcedStyle": "always"}, "ruby": "3.4"}
#--- {"source": "a { |b| b }", "config": {"EnforcedStyle": "always"}, "ruby": "3.4"}
#--- {"source": "a { |b| [b] }", "config": {"EnforcedStyle": "always"}, "ruby": "3.4"}
#--- {"source": "a { |b| c(b, b) }", "config": {"EnforcedStyle": "always"}, "ruby": "3.4"}
#--- {"source": "a { |b| c { b } }", "config": {"EnforcedStyle": "always"}, "ruby": "3.4"}
#--- {"source": "a { |b| c { b }; d(b) }", "config": {"EnforcedStyle": "always"}, "ruby": "3.4"}
#--- {"source": "a { |b| c { |b| b.d } }", "config": {"EnforcedStyle": "always"}, "ruby": "3.4"}
#--- {"source": "a { |b| b.c { d } }", "config": {"EnforcedStyle": "always"}, "ruby": "3.4"}
#--- {"source": "a { |b| b = 1; c(b) }", "config": {"EnforcedStyle": "always"}, "ruby": "3.4"}
#--- {"source": "a { |b| b += 1; c(b) }", "config": {"EnforcedStyle": "always"}, "ruby": "3.4"}
#--- {"source": "a { |b| c(b:) }", "config": {"EnforcedStyle": "always"}, "ruby": "3.4"}
#--- {"source": "a { |b| c(b: b) }", "config": {"EnforcedStyle": "always"}, "ruby": "3.4"}
#--- {"source": "a { |b| {b:, c: b} }", "config": {"EnforcedStyle": "always"}, "ruby": "3.4"}
#--- {"source": "a { |b,| b.c }", "config": {"EnforcedStyle": "always"}, "ruby": "3.4"}
#--- {"source": "a { |b, c| b.c }", "config": {"EnforcedStyle": "always"}, "ruby": "3.4"}
#--- {"source": "a { |*b| b.c }", "config": {"EnforcedStyle": "always"}, "ruby": "3.4"}
#--- {"source": "a { |b = 1| b.c }", "config": {"EnforcedStyle": "always"}, "ruby": "3.4"}
#--- {"source": "a { |(b)| b.c }", "config": {"EnforcedStyle": "always"}, "ruby": "3.4"}
#--- {"source": "a { |b; c| b.c }", "config": {"EnforcedStyle": "always"}, "ruby": "3.4"}
#--- {"source": "->(b) { b.c }", "config": {"EnforcedStyle": "always"}, "ruby": "3.4"}
#--- {"source": "-> b { b.c }", "config": {"EnforcedStyle": "always"}, "ruby": "3.4"}
#--- {"source": "->(b) do b.c end", "config": {"EnforcedStyle": "always"}, "ruby": "3.4"}
#--- {"source": "a do |b|\n  b.c\nend", "config": {"EnforcedStyle": "always"}, "ruby": "3.4"}
#--- {"source": "a { |b| }", "config": {"EnforcedStyle": "always"}, "ruby": "3.4"}
#--- {"source": "a { |it| it.b }", "config": {"EnforcedStyle": "always"}, "ruby": "3.4"}
#--- {"source": "it = 1; a { |b| b.c }", "config": {"EnforcedStyle": "always"}, "ruby": "3.4"}
#--- {"source": "a { |b| it = 1; b.c }", "config": {"EnforcedStyle": "always"}, "ruby": "3.4"}
#--- {"source": "a { |b| /(?<b>a)/ =~ c; b.d }", "config": {"EnforcedStyle": "always"}, "ruby": "3.4"}
#--- {"source": "a { |b| /(?<d>a)/ =~ c; b.d }", "config": {"EnforcedStyle": "always"}, "ruby": "3.4"}
#--- {"source": "a { |b| c(-> { b }) }", "config": {"EnforcedStyle": "always"}, "ruby": "3.4"}
#--- {"source": "a { |é| é.c }", "config": {"EnforcedStyle": "always"}, "ruby": "3.4"}
#--- {"source": "a { _1.b }", "config": {"EnforcedStyle": "always"}, "ruby": "3.4"}
#--- {"source": "a { |b| case c\nin b\n  d(b)\nend }", "config": {"EnforcedStyle": "always"}, "ruby": "3.4"}
#--- {"source": "a { |b| case c\nin ^b\n  d\nend }", "config": {"EnforcedStyle": "always"}, "ruby": "3.4"}
#--- {"source": "a { it.b }", "config": {"EnforcedStyle": "always"}, "ruby": "3.4"}
#--- {"source": "a { |b| b.c &b }", "config": {"EnforcedStyle": "always"}, "ruby": "3.4"}
#--- {"source": "a { |b| \"#{b}\" }", "config": {"EnforcedStyle": "always"}, "ruby": "3.4"}
#--- {"source": "a { it }", "config": {"EnforcedStyle": "disallow"}, "ruby": "3.4"}
#--- {"source": "a { it.b }", "config": {"EnforcedStyle": "disallow"}, "ruby": "3.4"}
#--- {"source": "a { it.b { c }; d(it) }", "config": {"EnforcedStyle": "disallow"}, "ruby": "3.4"}
#--- {"source": "a { b { it.c }; it.d }", "config": {"EnforcedStyle": "disallow"}, "ruby": "3.4"}
#--- {"source": "a { _1.b }", "config": {"EnforcedStyle": "disallow"}, "ruby": "3.4"}
#--- {"source": "a { |b| b.c }", "config": {"EnforcedStyle": "disallow"}, "ruby": "3.4"}
#--- {"source": "it = 1; a { it.b }", "config": {"EnforcedStyle": "disallow"}, "ruby": "3.4"}
#--- {"source": "a {\n  it.b(it)\n}", "config": {"EnforcedStyle": "disallow"}, "ruby": "3.4"}
#--- {"source": "a { it().b }", "config": {"EnforcedStyle": "disallow"}, "ruby": "3.4"}
#--- {"source": "a { it.b }", "config": {"EnforcedStyle": "only_numbered_parameters"}, "ruby": "3.4"}
#--- {"source": "a {\n  it.b\n}", "config": {"EnforcedStyle": "only_numbered_parameters"}, "ruby": "3.4"}
#--- {"source": "a { _1.b }", "config": {"EnforcedStyle": "only_numbered_parameters"}, "ruby": "3.4"}
#--- {"source": "a { |b| b.c }", "config": {"EnforcedStyle": "only_numbered_parameters"}, "ruby": "3.4"}
