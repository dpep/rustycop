#--- {"source": "def a(&b)\n  c(&b)\nend", "ruby": "3.3"}
#--- {"source": "def a(&b); end", "ruby": "3.3"}
#--- {"source": "def a(&b) = b(&b)", "ruby": "3.3"}
#--- {"source": "def a(&b)\n  c { d(&b) }\nend", "ruby": "3.3"}
#--- {"source": "def a(&b)\n  b.call\nend", "ruby": "3.3"}
#--- {"source": "def a(&b)\n  b = 1\n  c(&b)\nend", "ruby": "3.3"}
#--- {"source": "def a(&b)\n  b ||= 1\nend", "ruby": "3.3"}
#--- {"source": "def a(c:, &b)\n  d(&b)\nend", "ruby": "3.3"}
#--- {"source": "def a(c: 1, &b); end", "ruby": "3.3"}
#--- {"source": "def a(*c, **d, &b)\n  e(*c, **d, &b)\nend", "ruby": "3.3"}
#--- {"source": "def a &b\n  c &b\nend", "ruby": "3.3"}
#--- {"source": "def a c, &b\n  d.e c, &b\nend", "ruby": "3.3"}
#--- {"source": "def a(&b)\n  c[&b]\nend", "ruby": "3.3"}
#--- {"source": "def a(&b)\n  c.[](1, &b)\nend", "ruby": "3.3"}
#--- {"source": "def a(&b)\n  super(&b)\nend", "ruby": "3.3"}
#--- {"source": "def a(&b)\n  super &b\nend", "ruby": "3.3"}
#--- {"source": "def a(&b)\n  c&.d &b\nend", "ruby": "3.3"}
#--- {"source": "def a(& b)\n  c(& b)\nend", "ruby": "3.3"}
#--- {"source": "def a(& b)\n  b.call\nend", "ruby": "3.3"}
#--- {"source": "def a(&b)\n  c(&:b)\n  c(&d)\nend", "ruby": "3.3"}
#--- {"source": "def self.a(&b)\n  c(&b)\nend", "ruby": "3.3"}
#--- {"source": "def a(&)\n  b(&)\nend", "ruby": "3.3"}
#--- {"source": "def a; end", "ruby": "3.3"}
#--- {"source": "def a(b); end", "ruby": "3.3"}
#--- {"source": "def a(&b)\n  def c(&b)\n    d(&b)\n  end\nend", "ruby": "3.3"}
#--- {"source": "def a(&b)\n  c(&b.d)\nend", "ruby": "3.3"}
#--- {"source": "def a(&b)\n  c(&b); d(&b)\nend", "ruby": "3.3"}
#--- {"source": "def a(c = d(&b), &b); end", "ruby": "3.3"}
#--- {"source": "def a((c, d), &b); end", "ruby": "3.3"}
#--- {"source": "def a(&b)\n  c.(&b)\nend", "ruby": "3.3"}
#--- {"source": "def a(&b)\n  ->(c) { c }\n  d(&b)\nend", "ruby": "3.3"}
#--- {"source": "def a(&b)\n  c { d(&b) }\nend", "ruby": "3.4"}
#--- {"source": "def a(&b)\n  c(&b)\nend", "ruby": "3.4"}
#--- {"source": "def a(&b)\n  c { b.d }\nend", "ruby": "3.4"}
#--- {"source": "def a(&b) c(&b) end", "ruby": "3.4"}
#--- {"source": "def a(&)\n  b(&)\nend", "config": {"EnforcedStyle": "explicit", "BlockForwardingName": "block"}, "ruby": "3.3"}
#--- {"source": "def a(&)\n  block\nend", "config": {"EnforcedStyle": "explicit", "BlockForwardingName": "block"}, "ruby": "3.3"}
#--- {"source": "def a(&)\n  block = 1\n  b(&)\nend", "config": {"EnforcedStyle": "explicit", "BlockForwardingName": "block"}, "ruby": "3.3"}
#--- {"source": "def a(&)\n  b(&:c)\nend", "config": {"EnforcedStyle": "explicit", "BlockForwardingName": "block"}, "ruby": "3.3"}
#--- {"source": "def a(&b); end", "config": {"EnforcedStyle": "explicit", "BlockForwardingName": "block"}, "ruby": "3.3"}
#--- {"source": "def a(c, &)\n  super(c, &)\nend", "config": {"EnforcedStyle": "explicit", "BlockForwardingName": "block"}, "ruby": "3.3"}
#--- {"source": "def a(&) = c[&]", "config": {"EnforcedStyle": "explicit", "BlockForwardingName": "block"}, "ruby": "3.3"}
#--- {"source": "def a(*); end", "config": {"EnforcedStyle": "explicit", "BlockForwardingName": "block"}, "ruby": "3.3"}
#--- {"source": "def a(&)\n  b { c(&) }\nend", "config": {"EnforcedStyle": "explicit", "BlockForwardingName": "blk"}, "ruby": "3.1"}
#--- {"source": "def a(&)\n  blk = 1\n  c(&)\nend", "config": {"EnforcedStyle": "explicit", "BlockForwardingName": "blk"}, "ruby": "3.1"}
#--- {"source": "def a(&)\n  b(&)\nend", "config": {"EnforcedStyle": "explicit", "BlockForwardingName": "blk"}, "ruby": "3.1"}
